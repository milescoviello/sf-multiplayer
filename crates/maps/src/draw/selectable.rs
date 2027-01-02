use super::Art;
use super::screen::{calls, record, text};
use crate::extract::hierarchy::{Component, Hierarchy, RawNode};
use crate::extract::start_scene::reference;
use crate::managed::{Record, ScriptSettings, Value};
use crate::unity::{Pointer, Result, fail};

#[derive(Clone, Debug)]
pub struct Button {
    pub normal: [f32; 4],
    pub highlighted: [f32; 4],
    pub pressed: [f32; 4],
    pub disabled: [f32; 4],
    pub fade_duration: f32,
    pub is_interactable: bool,
    pub graphic: Option<usize>,
    pub navigation: Navigation,
    pub toggle: Option<Toggle>,
    pub on_click: Vec<Click>,
}

#[derive(Clone, Copy, Debug)]
pub struct Toggle {
    pub is_on: bool,
    pub graphic: Option<usize>,
    pub fades: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Navigation {
    None,
    Automatic { along: bool, upward: bool },
    Explicit(Neighbours),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Neighbours {
    pub up: Option<usize>,
    pub down: Option<usize>,
    pub left: Option<usize>,
    pub right: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Click {
    pub element: Option<usize>,
    pub method: String,
    pub flag: bool,
    pub number: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventTriggerType {
    PointerEnter,
    PointerExit,
    PointerDown,
    PointerUp,
    PointerClick,
    Drag,
    Drop,
    Scroll,
    UpdateSelected,
    Select,
    Deselect,
    Move,
    InitializePotentialDrag,
    BeginDrag,
    EndDrag,
    Submit,
    Cancel,
}

impl EventTriggerType {
    pub const ALL: [Self; 17] = [
        Self::PointerEnter,
        Self::PointerExit,
        Self::PointerDown,
        Self::PointerUp,
        Self::PointerClick,
        Self::Drag,
        Self::Drop,
        Self::Scroll,
        Self::UpdateSelected,
        Self::Select,
        Self::Deselect,
        Self::Move,
        Self::InitializePotentialDrag,
        Self::BeginDrag,
        Self::EndDrag,
        Self::Submit,
        Self::Cancel,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub event: EventTriggerType,
    pub calls: Vec<Click>,
}

fn script<'a>(raw: &'a RawNode, name: &str) -> Option<&'a Component> {
    raw.components.iter().find(|part| part.script.as_deref() == Some(name))
}

fn navigation(own: &Record, element: impl Fn(&Record, &str) -> Result<Option<usize>>) -> Result<Navigation> {
    const ALONG: i64 = 1;
    const UPWARD: i64 = 2;
    const EXPLICIT: i64 = 4;
    Ok(match own.integer("m_Mode")? {
        0 => Navigation::None,
        EXPLICIT => Navigation::Explicit(Neighbours {
            up: element(own, "m_SelectOnUp")?,
            down: element(own, "m_SelectOnDown")?,
            left: element(own, "m_SelectOnLeft")?,
            right: element(own, "m_SelectOnRight")?,
        }),
        mode => Navigation::Automatic { along: mode & ALONG != 0, upward: mode & UPWARD != 0 },
    })
}

fn click(branch: &Hierarchy, art: &Art, (index, at): (usize, &Pointer), call: &Value) -> Result<Click> {
    let Value::Record(call) = call else { return fail("a click that calls nothing") };
    let arguments = record(call, "m_Arguments")?;
    Ok(Click {
        element: branch.owner_beside(index, &art.files, at, reference(call, "m_Target")?)?,
        method: text(call, "m_MethodName")?,
        flag: arguments.flag("m_BoolArgument")?,
        number: arguments.integer("m_IntArgument")? as i32,
    })
}

fn has_no_other_sprites(states: &Record) -> Result<bool> {
    let sprites = ["m_HighlightedSprite", "m_PressedSprite", "m_DisabledSprite"];
    sprites.into_iter().try_fold(true, |none, name| Ok(none && reference(states, name)?.is_null()))
}

impl Art {
    pub(super) fn button(&self, branch: &Hierarchy, raw: &RawNode, index: usize) -> Result<Option<Button>> {
        const NOT_AT_ALL: i64 = 0;
        const BY_A_COLOR: i64 = 1;
        const BY_ANOTHER_SPRITE: i64 = 2;
        const FADE: i64 = 1;
        let (button, toggle) = (script(raw, "Button"), script(raw, "Toggle"));
        let Some(part) = button.or(toggle).or(script(raw, "TMP_InputField")).or(script(raw, "Scrollbar")) else {
            return Ok(None);
        };
        let ScriptSettings { enabled, values: settings, .. } = self.settings.read(&self.files, &part.at)?;
        if !enabled {
            return Ok(None);
        }
        let element = |settings: &Record, name: &str| {
            branch.owner_beside(index, &self.files, &part.at, reference(settings, name)?)
        };
        let graphic = match settings.integer("m_Transition")? {
            NOT_AT_ALL => None,
            BY_A_COLOR => element(&settings, "m_TargetGraphic")?,
            BY_ANOTHER_SPRITE if has_no_other_sprites(record(&settings, "m_SpriteState")?)? => None,
            other => return fail(format!("button {} shows its state in the unknown way {other}", raw.object.name)),
        };
        let colors = record(&settings, "m_Colors")?;
        let color = |name: &str| -> Result<[f32; 4]> {
            let multiplier = colors.number("m_ColorMultiplier")?;
            Ok(colors.vector(name)?.map(|part: f32| part * multiplier))
        };
        let mut on_click = Vec::new();
        let event = button.map(|_| "m_OnClick").or(toggle.map(|_| "onValueChanged"));
        for call in event.map_or(Ok(&[][..]), |event| calls(&settings, event))? {
            let own = click(branch, self, (index, &part.at), call)?;
            on_click.push(if toggle.is_some() { Click { element: Some(index), ..own } } else { own });
        }
        let is_a_toggle = button.is_none() && toggle.is_some();
        let toggle = || -> Result<Toggle> {
            Ok(Toggle {
                is_on: settings.flag("m_IsOn")?,
                graphic: element(&settings, "graphic")?,
                fades: settings.integer("toggleTransition")? == FADE,
            })
        };
        Ok(Some(Button {
            normal: color("m_NormalColor")?,
            highlighted: color("m_HighlightedColor")?,
            pressed: color("m_PressedColor")?,
            disabled: color("m_DisabledColor")?,
            fade_duration: colors.number("m_FadeDuration")?,
            is_interactable: settings.flag("m_Interactable")?,
            graphic,
            navigation: navigation(record(&settings, "m_Navigation")?, element)?,
            toggle: if is_a_toggle { Some(toggle()?) } else { None },
            on_click,
        }))
    }

    pub(super) fn triggers(&self, branch: &Hierarchy, raw: &RawNode, index: usize) -> Result<Option<Vec<Trigger>>> {
        let Some(part) = script(raw, "EventTrigger") else { return Ok(None) };
        let settings = self.settings.read(&self.files, &part.at)?.values;
        let Value::List(entries) = settings.get("m_Delegates")? else {
            return fail("event trigger has no entries");
        };
        let mut triggers = Vec::new();
        for entry in entries {
            let Value::Record(entry) = entry else { return fail("event trigger entry has no parts") };
            let event = usize::try_from(entry.integer("eventID")?).ok();
            let Some(event) = event.and_then(|event| EventTriggerType::ALL.get(event)) else {
                return fail("event trigger waits for an unknown event");
            };
            let calls = calls(entry, "callback")?;
            let calls =
                calls.iter().map(|call| click(branch, self, (index, &part.at), call)).collect::<Result<Vec<_>>>()?;
            triggers.push(Trigger { event: *event, calls });
        }
        Ok(Some(triggers))
    }
}

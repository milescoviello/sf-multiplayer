use super::dont_be_rude::DontBeRude;
use super::selectable::{Button, Trigger};
use super::selection_pages::{MapPage, PreviewCanvas, SelectionPage};
use super::{Art, Drawable, Look, PostProcessingProfile};
use crate::extract::MAIN_SCENE;
use crate::extract::components::{CANVAS, RECT_TRANSFORM};
use crate::extract::hierarchy::{Component, Hierarchy, RawNode};
use crate::extract::start_scene::{self, STATISTICS_SCENE, axes, reference, state_animation};
use crate::managed::{Record, Value, lists_of_a_new};
use crate::model::{AnimationType, CodeAnimation, StateAnimation};
use crate::unity::{Pointer, Reader, Result, fail};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub anchors: [[f32; 2]; 2],
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub pivot: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Along {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upward {
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub font: usize,
    pub size: f32,
    pub units_per_point: f32,
    pub line_spacing: f32,
    pub fits_between: Option<[f32; 2]>,
    pub color: [f32; 4],
    pub has_extra_padding: bool,
    pub is_bold: bool,
    pub is_italic: bool,
    pub along: Along,
    pub upward: Upward,
    pub wraps: bool,
    pub is_cut: bool,
    pub margins: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filling {
    Solid,
    Whole,
    Sliced { has_middle: bool },
    Tiled,
    Partly { method: i64, origin: i64, share: f32, clockwise: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub sprite: Option<usize>,
    pub color: [f32; 4],
    pub filling: Filling,
    pub keeps_its_shape: bool,
}

#[derive(Clone, Debug)]
pub struct Element {
    pub name: String,
    pub parent: Option<usize>,
    pub is_active: bool,
    pub frame: Option<Frame>,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub label: Option<Label>,
    pub picture: Option<Picture>,
    pub code_animation: Option<CodeAnimation>,
    pub state_animation: Option<StateAnimation>,
    pub is_mask: bool,
    pub stays_at_origin: bool,
    pub has_its_own_matrix: bool,
    pub selects_itself: bool,
    pub button: Option<Button>,
    pub triggers: Option<Vec<Trigger>>,
    pub takes_the_pointer: bool,
    pub colors_by_id: Option<[[f32; 4]; 4]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Above {
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub elements: Vec<Element>,
    pub above: Vec<Above>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionButton {
    pub row: String,
    pub parent: usize,
    pub button: usize,
    pub text: usize,
    pub values: Vec<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Panel {
    pub menu: usize,
    pub animation: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrow {
    pub element: usize,
    pub both_arrows: usize,
    pub right: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keybindings {
    pub handler: usize,
    pub keybind_hud: usize,
    pub waiting_hud: usize,
    pub texts: Vec<(usize, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuScript {
    SelectMe(usize),
    ArrowHandler(usize),
    KeybindingButtonHandler,
    InControlInputModule,
    EventSystem,
}

#[derive(Clone, Debug)]
pub struct PauseMenu {
    pub update_order: Vec<MenuScript>,
    pub screen: Screen,
    pub options_buttons: Vec<OptionButton>,
    pub arrows: Vec<Arrow>,
    pub keybinding_handler: Keybindings,
    pub pause: Panel,
    pub options: Panel,
    pub game_settings: Panel,
    pub keybindings: Panel,
    pub weapon_selection: Panel,
    pub map_selection: Panel,
    pub weapon_page: SelectionPage,
    pub map_page: MapPage,
    pub preview_canvas: PreviewCanvas,
    pub hidden_on_unpause: Option<usize>,
}

fn frame(at: &Pointer) -> Result<Frame> {
    let mut data = at.read()?;
    data.pointer()?;
    data.floats::<10>()?;
    data.list(Reader::pointer)?;
    data.pointer()?;
    let [low, high, position, size, pivot] =
        [data.floats()?, data.floats()?, data.floats()?, data.floats()?, data.floats()?];
    data.finish()?;
    Ok(Frame { anchors: [low, high], position, size, pivot })
}

pub(super) fn text(settings: &Record, name: &str) -> Result<String> {
    match settings.get(name)? {
        Value::Text(text) => Ok(text.clone()),
        _ => fail(format!("{name} is no text")),
    }
}

pub fn code_animation(settings: &Record) -> Result<CodeAnimation> {
    let (own, end) = code_animation_with_end(settings)?;
    if end.is_empty() { Ok(own) } else { fail("an animation on the screen that calls something at its end") }
}

pub fn code_animation_with_end(settings: &Record) -> Result<(CodeAnimation, Vec<Value>)> {
    let end = calls(settings, "EndEvent")?.to_vec();
    let own = CodeAnimation {
        animates: if settings.integer("animationType")? == 0 { AnimationType::Scale } else { AnimationType::Position },
        looping: settings.flag("looping")?,
        play_on_awake: settings.flag("playOnAwake")?,
        disables_object: settings.flag("disableObjectAfterAnimation")?,
        in_real_time: settings.flag("ignoreTimeScale")?,
        axes: axes(settings)?,
        curve: settings.curve("curve")?.clone(),
        duration: settings.number("duration")?,
        random_duration: settings.number("aditionalRandomDuration")?,
        multiplier: settings.number("multiplier")?,
        first_delay: settings.number("firstDelay")?,
        loops: settings.integer("loops")? as i32,
        on_end: Vec::new(),
        synced: false,
    };
    Ok((own, end))
}

pub(super) fn record<'a>(settings: &'a Record, name: &str) -> Result<&'a Record> {
    match settings.get(name)? {
        Value::Record(inner) => Ok(inner),
        _ => fail(format!("{name} has no parts")),
    }
}

pub fn calls<'a>(settings: &'a Record, event: &str) -> Result<&'a [Value]> {
    match record(record(settings, event)?, "m_PersistentCalls")?.get("m_Calls")? {
        Value::List(calls) => Ok(calls),
        _ => fail(format!("{event} has no list of calls")),
    }
}

fn alignment(settings: &Record) -> Result<(Along, Upward)> {
    let stored = settings.integer("m_textAlignment")?;
    let along = match stored & 0xff {
        1 => Along::Left,
        2 => Along::Center,
        4 => Along::Right,
        other => return fail(format!("text is aligned in an unknown way along the line: {other}")),
    };
    let upward = match stored >> 8 {
        1 => Upward::Top,
        2 => Upward::Middle,
        4 => Upward::Bottom,
        other => return fail(format!("text is aligned in an unknown way across the lines: {other}")),
    };
    Ok((along, upward))
}

fn lying_down(element: Element, picture: Picture) -> Element {
    const SIDE_OF_A_PLANE: f32 = 10.0;
    const DOWN: [f32; 4] = [std::f32::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2];
    let ([x, y, z, w], [across, _, _, along]) = (element.rotation, DOWN);
    let [width, thickness, length] = element.scale;
    let [right, up, _] = element.position;
    Element {
        frame: Some(Frame {
            anchors: [[0.5; 2]; 2],
            position: [right, up],
            size: [SIDE_OF_A_PLANE; 2],
            pivot: [0.5; 2],
        }),
        rotation: [w * across + x * along, y * along + z * across, z * along - y * across, w * along - x * across],
        scale: [width, length, thickness],
        picture: Some(picture),
        ..element
    }
}

type Rect = ([f32; 2], [f32; 2]);

pub(super) fn rects_of(elements: &[Element]) -> Vec<Rect> {
    let mut rects = vec![([0.0; 2], [0.0; 2]); elements.len()];
    for (index, element) in elements.iter().enumerate() {
        let frame = element.frame.unwrap_or_default();
        let (parent_low, parent_high) = element.parent.map_or(([0.0; 2], [0.0; 2]), |parent| rects[parent]);
        let mut size = frame.size;
        for axis in 0..2 {
            let anchor_span = frame.anchors[1][axis] - frame.anchors[0][axis];
            size[axis] += (parent_high[axis] - parent_low[axis]) * anchor_span;
        }
        let pivot = frame.pivot;
        rects[index] =
            ([-pivot[0] * size[0], -pivot[1] * size[1]], [(1.0 - pivot[0]) * size[0], (1.0 - pivot[1]) * size[1]]);
    }
    rects
}

fn vertical_positions(
    elements: &[Element],
    rects: &[Rect],
    parent: usize,
    children: &[usize],
    spacing: f32,
) -> Result<Vec<(usize, [f32; 2])>> {
    let (parent_low, parent_high) = rects[parent];
    let room = [parent_high[0] - parent_low[0], parent_high[1] - parent_low[1]];
    let children: Vec<_> = children.iter().copied().filter(|child| elements[*child].is_active).collect();
    let center_x = f32::midpoint(parent_low[0], parent_high[0]);
    let mut top = parent_high[1];
    let mut positions = Vec::with_capacity(children.len());
    for child in children {
        let (low, high) = rects[child];
        let size = [high[0] - low[0], high[1] - low[1]];
        let center = [center_x, top - size[1] / 2.0];
        let Some(frame) = elements[child].frame else {
            return fail(format!("vertical layout child {} has no rect transform", elements[child].name));
        };
        let mut position = [0.0; 2];
        for axis in 0..2 {
            let anchor = frame.anchors[0][axis] + (frame.anchors[1][axis] - frame.anchors[0][axis]) * frame.pivot[axis];
            position[axis] = center[axis] - parent_low[axis] - room[axis] * anchor;
        }
        positions.push((child, position));
        top -= size[1] + spacing;
    }
    Ok(positions)
}

fn scripts_in_the_order_of_the_file(main: &Hierarchy, menu: &Hierarchy) -> Result<Vec<MenuScript>> {
    let mut scripts = vec![
        (main.find_script("InControlInputModule")?.1.at.path, MenuScript::InControlInputModule),
        (main.find_script("EventSystem")?.1.at.path, MenuScript::EventSystem),
    ];
    for element in 0..menu.nodes.len() {
        let own = |name: &str| menu.script(element, name).map(|script| script.at.path);
        scripts.extend(own("SelectMe").map(|at| (at, MenuScript::SelectMe(element))));
        scripts.extend(own("ArrowHandler").map(|at| (at, MenuScript::ArrowHandler(element))));
        scripts.extend(own("KeybindingButtonHandler").map(|at| (at, MenuScript::KeybindingButtonHandler)));
    }
    scripts.sort_by_key(|(at, _)| *at);
    Ok(scripts.into_iter().map(|(_, script)| script).collect())
}

fn colors_by_id(settings: &Record) -> Result<[[f32; 4]; 4]> {
    let [first, second, third, fourth] = ["orang", "blu", "rad", "gren"].map(|name| settings.vector(name));
    Ok([first?, second?, third?, fourth?])
}

impl Art {
    fn label(&mut self, at: &Pointer, units_per_point: f32) -> Result<Option<Label>> {
        const TRUNCATES: i64 = 3;
        let settings = self.settings.read(&self.files, at)?.values;
        let font = self.font(at, reference(&settings, "m_fontAsset")?, reference(&settings, "m_sharedMaterial")?)?;
        let Some(font) = font else { return Ok(None) };
        let (along, upward) = alignment(&settings)?;
        let style = settings.integer("m_fontStyle")?;
        let sizes = [settings.number("m_fontSizeMin")?, settings.number("m_fontSizeMax")?];
        Ok(Some(Label {
            text: text(&settings, "m_text")?,
            font,
            size: settings.number("m_fontSize")?,
            units_per_point,
            line_spacing: settings.number("m_lineSpacing")?,
            fits_between: settings.flag("m_enableAutoSizing")?.then_some(sizes),
            color: settings.vector("m_fontColor")?,
            has_extra_padding: settings.flag("m_enableExtraPadding")?,
            is_bold: style & 1 != 0,
            is_italic: style & 2 != 0,
            along,
            upward,
            wraps: settings.flag("m_enableWordWrapping")?,
            is_cut: settings.integer("m_overflowMode")? == TRUNCATES,
            margins: settings.vector("m_margin")?,
        }))
    }

    fn picture(&mut self, at: &Pointer) -> Result<Picture> {
        let settings = self.settings.read(&self.files, at)?.values;
        let filling = match settings.integer("m_Type")? {
            0 => Filling::Whole,
            1 => Filling::Sliced { has_middle: settings.flag("m_FillCenter")? },
            2 => Filling::Tiled,
            _ => Filling::Partly {
                method: settings.integer("m_FillMethod")?,
                origin: settings.integer("m_FillOrigin")?,
                share: settings.number("m_FillAmount")?,
                clockwise: settings.flag("m_FillClockwise")?,
            },
        };
        Ok(Picture {
            sprite: self.sprite(at, reference(&settings, "m_Sprite")?)?,
            color: settings.vector("m_Color")?,
            filling,
            keeps_its_shape: settings.flag("m_PreserveAspect")?,
        })
    }

    fn plane(&mut self, raw: &RawNode) -> Result<Option<Picture>> {
        let Some(Drawable { look: Look::Mesh(Some(mesh)), materials, .. }) = self.drawable(0, raw)? else {
            return Ok(None);
        };
        let material = materials.first().copied().flatten().map(|material| &self.materials()[material]);
        let color = material.and_then(|material| material.color("_Color"));
        let is_plane = self.meshes()[mesh].name == "Plane";
        Ok(color.filter(|_| is_plane).map(|color| Picture {
            sprite: None,
            color,
            filling: Filling::Solid,
            keeps_its_shape: false,
        }))
    }

    fn element(&mut self, raw: &RawNode) -> Result<Element> {
        const POINTS_PER_UNIT_IN_THE_WORLD: f32 = 10.0;
        let script = |name: &str| raw.components.iter().find(|part| part.script.as_deref() == Some(name));
        let settings = |part: &Component| -> Result<Record> { Ok(self.settings.read(&self.files, &part.at)?.values) };
        let code_animation = script("CodeAnimation").map(|part| code_animation(&settings(part)?)).transpose()?;
        let state_animation = script("CodeStateAnimation").map(|part| state_animation(&settings(part)?)).transpose()?;
        let colors_by_id = script("SetImageColorByID").map(|part| colors_by_id(&settings(part)?)).transpose()?;
        let frame = raw.components.iter().find(|part| part.class == RECT_TRANSFORM);
        let graphics = ["Image", "TextMeshProUGUI"].into_iter().filter_map(script);
        let takes_the_pointer =
            graphics.map(|part| settings(part)?.flag("m_RaycastTarget")).collect::<Result<Vec<_>>>()?.contains(&true);
        let mask_shows_graphic =
            script("Mask").map(|part| settings(part)?.flag("m_ShowMaskGraphic")).transpose()?.unwrap_or(true);
        let label = match (script("TextMeshProUGUI"), script("TextMeshPro")) {
            (Some(part), _) => self.label(&part.at, 1.0)?,
            (None, Some(part)) => self.label(&part.at, 1.0 / POINTS_PER_UNIT_IN_THE_WORLD)?,
            (None, None) => None,
        };
        let picture = script("Image").map(|part| self.picture(&part.at)).transpose()?.filter(|_| mask_shows_graphic);
        let element = Element {
            name: raw.object.name.clone(),
            parent: raw.parent,
            is_active: raw.object.active,
            frame: frame.map(|part| self::frame(&part.at)).transpose()?,
            position: raw.transform.position,
            rotation: raw.transform.rotation,
            scale: raw.transform.scale,
            label,
            picture,
            code_animation,
            state_animation,
            is_mask: ["Mask", "RectMask2D"].into_iter().any(|name| script(name).is_some()),
            stays_at_origin: script("OrigoMeBro").map(Component::is_enabled).transpose()?.unwrap_or(false),
            has_its_own_matrix: script("TextMeshPro").is_some()
                || raw.components.iter().any(|part| part.class == CANVAS),
            selects_itself: script("SelectMe").is_some(),
            button: None,
            triggers: None,
            takes_the_pointer,
            colors_by_id,
        };
        Ok(match self.plane(raw)? {
            Some(picture) if element.picture.is_none() && mask_shows_graphic => lying_down(element, picture),
            _ => element,
        })
    }

    fn vertical_layouts(&self, hierarchy: &Hierarchy, elements: &mut [Element]) -> Result<()> {
        let rects = rects_of(elements);
        let mut positions = Vec::new();
        for (index, raw) in hierarchy.nodes.iter().enumerate() {
            let Some(part) = raw.components.iter().find(|part| part.script.as_deref() == Some("VerticalLayoutGroup"))
            else {
                continue;
            };
            let settings = self.settings.read(&self.files, &part.at)?.values;
            let padding = match settings.get("m_Padding")? {
                Value::Integers(padding) => padding.as_slice(),
                _ => return fail("vertical layout padding is not a rectangle"),
            };
            let supported = padding == [0, 0, 0, 0]
                && settings.integer("m_ChildAlignment")? == 1
                && settings.flag("m_ChildForceExpandWidth")?
                && !settings.flag("m_ChildForceExpandHeight")?
                && !settings.flag("m_ChildControlWidth")?
                && !settings.flag("m_ChildControlHeight")?;
            if !supported {
                return fail(format!("unsupported vertical layout on {}", raw.object.name));
            }
            let spacing = settings.number("m_Spacing")?;
            positions.extend(vertical_positions(elements, &rects, index, &raw.children, spacing)?);
        }
        for (index, position) in positions {
            let Some(frame) = elements[index].frame.as_mut() else {
                return fail("vertical layout child has no rect transform");
            };
            frame.position = position;
        }
        Ok(())
    }

    fn option_buttons(&mut self, branch: &Hierarchy) -> Result<Vec<OptionButton>> {
        let mut buttons = Vec::new();
        for (index, raw) in branch.nodes.iter().enumerate() {
            let Some(part) = raw.components.iter().find(|part| part.script.as_deref() == Some("OptionsButton")) else {
                continue;
            };
            let Some(parent) = raw.parent else { continue };
            let Some(text) = raw.children.iter().copied().find(|child| branch.nodes[*child].object.name == "Text")
            else {
                return fail(format!("option button {} has no text", raw.object.name));
            };
            let settings = self.settings.read(&self.files, &part.at)?.values;
            let Value::List(values) = settings.get("values")? else {
                return fail(format!("option button {} has no values", raw.object.name));
            };
            let values = values
                .iter()
                .map(|value| match value {
                    Value::Text(text) => Ok(text.clone()),
                    other => fail(format!("option value is {other:?}, not text")),
                })
                .collect::<Result<Vec<_>>>()?;
            buttons.push(OptionButton {
                row: branch.nodes[parent].object.name.clone(),
                parent,
                button: index,
                text,
                values,
            });
        }
        Ok(buttons)
    }

    pub fn screen(&mut self, name: &str) -> Result<Screen> {
        let branch = Hierarchy::scene(&self.files, MAIN_SCENE)?.branch(&self.files, name)?;
        self.screen_of(&branch)
    }

    pub fn screen_of_the_statistics(&mut self) -> Result<Screen> {
        self.screen_in_a_map(STATISTICS_SCENE, "StatLevel")
    }

    pub fn screen_of_the_bomb(&mut self) -> Result<Screen> {
        const FACTORY_WITH_THE_BOMB: u32 = 17;
        self.screen_in_a_map(FACTORY_WITH_THE_BOMB, "Bomb")
    }

    pub fn screen_of_a_count_down(&mut self, scene: u32) -> Result<Screen> {
        self.screen_in_a_map(scene, "GameCanvas")
    }

    fn screen_in_a_map(&mut self, scene: u32, name: &str) -> Result<Screen> {
        let level = format!("level{scene}");
        let branch = Hierarchy::scene(&self.files, &level)?.branch(&self.files, name)?;
        let screen = self.screen_of(&branch);
        self.files.close(&level);
        screen
    }

    pub(super) fn screen_of(&mut self, branch: &Hierarchy) -> Result<Screen> {
        let mut elements: Vec<_> = branch.nodes.iter().map(|raw| self.element(raw)).collect::<Result<_>>()?;
        self.vertical_layouts(branch, &mut elements)?;
        self.grid_layouts(branch, &mut elements)?;
        for (index, (raw, element)) in branch.nodes.iter().zip(&mut elements).enumerate() {
            element.button = self.button(branch, raw, index)?;
            element.triggers = self.triggers(branch, raw, index)?;
        }
        let above =
            branch.above.iter().map(|own| Above { position: own.position, rotation: own.rotation, scale: own.scale });
        Ok(Screen { elements, above: above.collect() })
    }

    pub fn pause_menu(&mut self) -> Result<PauseMenu> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let at = main.find_script("PauseManager")?.1.at.clone();
        let settings = self.settings.read(&self.files, &at)?.values;
        self.find_the_map_images(&main)?;
        let branch = main.branch_with(&self.files, "Menu", self.cells_of_the_map_page(&main)?)?;
        let element = |name: &str| {
            let owner = branch.owner(&self.files, &at, reference(&settings, name)?)?;
            owner.map_or_else(|| fail(format!("{name} is not in the menu")), Ok)
        };
        let panel = |menu: &str, animation: &str| -> Result<Panel> {
            Ok(Panel { menu: element(menu)?, animation: element(animation)? })
        };
        let pause = panel("pauseMenu", "pauseAnim")?;
        let options = panel("optionsMenu", "optionsAnim")?;
        let game_settings = panel("gameOptionsMenu", "gameSettingsAnim")?;
        let keybindings = panel("keybindingMenu", "keybindingAnim")?;
        let weapon_selection = panel("weaponSelection", "weaponSelection")?;
        let map_selection = panel("mapSelection", "mapSelection")?;
        let hidden_on_unpause = branch.owner(&self.files, &at, reference(&settings, "HideOnUnpause")?)?;
        Ok(PauseMenu {
            update_order: scripts_in_the_order_of_the_file(&main, &branch)?,
            screen: self.screen_of(&branch)?,
            options_buttons: self.option_buttons(&branch)?,
            arrows: self.arrows(&branch)?,
            keybinding_handler: self.keybinding_handler(&branch)?,
            pause,
            options,
            game_settings,
            keybindings,
            weapon_selection,
            map_selection,
            weapon_page: self.weapon_page(&main, &branch)?,
            map_page: self.map_page(&main, &branch)?,
            preview_canvas: self.preview_canvas(&main)?,
            hidden_on_unpause,
        })
    }

    fn arrows(&mut self, branch: &Hierarchy) -> Result<Vec<Arrow>> {
        let mut arrows = Vec::new();
        for element in 0..branch.nodes.len() {
            let Some(script) = branch.script(element, "ArrowHandler") else { continue };
            let Some(both_arrows) = branch.nodes[element].parent else { return fail("an arrow hangs in the air") };
            let right = self.settings.read(&self.files, &script.at)?.values.flag("right")?;
            arrows.push(Arrow { element, both_arrows, right });
        }
        Ok(arrows)
    }

    fn keybinding_handler(&mut self, branch: &Hierarchy) -> Result<Keybindings> {
        let (handler, script) = branch.find_script("KeybindingButtonHandler")?;
        let settings = self.settings.read(&self.files, &script.at)?.values;
        let hud = |name: &str| {
            let owner = branch.owner(&self.files, &script.at, reference(&settings, name)?)?;
            owner.map_or_else(|| fail(format!("{name} is not in the menu")), Ok)
        };
        let (keybind_hud, waiting_hud) = (hud("KeybindHud")?, hud("WaitingHud")?);
        let mut texts = Vec::new();
        for element in 0..branch.nodes.len() {
            let Some(script) = branch.script(element, "KeybindingText") else { continue };
            texts.push((element, text(&self.settings.read(&self.files, &script.at)?.values, "Keybinding")?));
        }
        Ok(Keybindings { handler, keybind_hud, waiting_hud, texts })
    }

    pub fn blurred_profile(&mut self) -> Result<PostProcessingProfile> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let at = main.find_script("PauseManager")?.1.at.clone();
        let settings = self.settings.read(&self.files, &at)?.values;
        match self.files.follow(&at, reference(&settings, "blur")?)? {
            Some(profile) => self.profile_at(&profile),
            None => fail("the pause has no effects"),
        }
    }

    pub fn words_for_winners(&self) -> Result<Vec<String>> {
        start_scene::words_for_winners(&self.files, &self.settings, &Hierarchy::scene(&self.files, MAIN_SCENE)?)
    }

    pub fn dont_be_rude(&self) -> Result<DontBeRude> {
        let mut lists = lists_of_a_new(&self.files, "DontBeRude")?;
        let Some(good_words) = lists.pop().filter(|instead| instead.len() == lists.len()) else {
            return fail("the rules for the chat are not as expected");
        };
        Ok(DontBeRude { bad_words: lists, good_words })
    }

    pub fn colors_of_the_names(&self) -> Result<Vec<[f32; 4]>> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let (_, names) = main.find_script("OnlinePlayerUI")?;
        let settings = self.settings.read(&self.files, &names.at)?.values;
        let Value::List(colors) = settings.get("mPlayerColors")? else { return fail("no colours for the names") };
        let color = |color: &Value| match color {
            Value::Floats(color) => color[..].try_into().or_else(|_| fail("a colour of a name has other parts")),
            _ => fail("a colour of a name is no colour"),
        };
        colors.iter().map(color).collect()
    }

    pub fn crown(&mut self) -> Result<super::Scene> {
        let branch = Hierarchy::scene(&self.files, MAIN_SCENE)?.branch(&self.files, "Crown")?;
        self.read(&branch)
    }
}

#[cfg(test)]
mod tests {
    use super::{Element, Frame, rects_of, vertical_positions};

    fn element(name: &str, parent: Option<usize>, size: [f32; 2]) -> Element {
        Element {
            name: name.into(),
            parent,
            is_active: true,
            frame: Some(Frame { anchors: [[0.0; 2], [0.0; 2]], position: [0.0; 2], size, pivot: [0.5; 2] }),
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            label: None,
            picture: None,
            code_animation: None,
            state_animation: None,
            is_mask: false,
            stays_at_origin: false,
            has_its_own_matrix: false,
            selects_itself: false,
            button: None,
            triggers: None,
            takes_the_pointer: false,
            colors_by_id: None,
        }
    }

    #[test]
    fn vertical_layout_stacks_authored_rects_from_the_top() {
        let elements = vec![
            element("Grid", None, [200.0, 100.0]),
            element("First", Some(0), [50.0, 20.0]),
            element("Second", Some(0), [50.0, 20.0]),
        ];
        let rects = rects_of(&elements);
        let positions = vertical_positions(&elements, &rects, 0, &[1, 2], 5.0).expect("positions");
        assert_eq!(positions, vec![(1, [100.0, 90.0]), (2, [100.0, 65.0])]);
    }
}

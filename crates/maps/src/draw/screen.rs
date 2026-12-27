use super::{Art, Drawable, Look};
use crate::extract::MAIN_SCENE;
use crate::extract::components::RECT_TRANSFORM;
use crate::extract::hierarchy::{Component, Hierarchy, RawNode};
use crate::managed::{Record, Value, lists_of_a_new};
use crate::model::{Animated, Curve, StateCurve};
use crate::unity::{LocalPointer, Pointer, Reader, Result, fail};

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
pub struct Motion {
    pub animates: Animated,
    pub loops: bool,
    pub plays_at_once: bool,
    pub hides_at_the_end: bool,
    pub in_real_time: bool,
    pub axes: [bool; 3],
    pub curve: Curve,
    pub seconds: f32,
    pub multiplier: f32,
    pub delay: f32,
}

#[derive(Clone, Debug)]
pub struct Switch {
    pub animates: Animated,
    pub is_on: bool,
    pub stretches_the_frame: bool,
    pub in_real_time: bool,
    pub axes: [bool; 3],
    pub on: StateCurve,
    pub off: StateCurve,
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
    pub motion: Option<Motion>,
    pub switch: Option<Switch>,
}

#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub elements: Vec<Element>,
}

#[derive(Clone, Debug, Default)]
pub struct ChatRules {
    pub rude: Vec<Vec<String>>,
    pub instead: Vec<String>,
}

impl ChatRules {
    pub fn polite<'a>(&'a self, text: &'a str) -> &'a str {
        let lower = text.to_lowercase();
        let is_rude = |words: &Vec<String>| words.iter().any(|word| lower.contains(&word.to_lowercase()));
        self.rude.iter().position(is_rude).map_or(text, |kind| &self.instead[kind])
    }
}

#[derive(Clone, Debug)]
pub struct Travel {
    pub map: Switch,
    pub starts_at: [f32; 3],
    pub players: Curve,
    pub players_seconds: f32,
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

fn reference(settings: &Record, name: &str) -> Result<LocalPointer> {
    match settings.get(name)? {
        Value::Reference(target) => Ok(*target),
        _ => fail(format!("{name} is no object")),
    }
}

fn text(settings: &Record, name: &str) -> Result<String> {
    match settings.get(name)? {
        Value::Text(text) => Ok(text.clone()),
        _ => fail(format!("{name} is no text")),
    }
}

fn axes(settings: &Record) -> Result<[bool; 3]> {
    Ok([settings.flag("useX")?, settings.flag("useY")?, settings.flag("useZ")?])
}

fn state(settings: &Record, number: &str) -> Result<StateCurve> {
    Ok(StateCurve {
        curve: settings.curve(&format!("curve{number}"))?.clone(),
        duration: settings.number(&format!("duration{number}"))?,
        multiplier: settings.number(&format!("multiplier{number}"))?,
    })
}

fn switch(settings: &Record) -> Result<Switch> {
    Ok(Switch {
        animates: if settings.integer("animationType")? == 0 { Animated::Position } else { Animated::Scale },
        is_on: settings.flag("state1")?,
        stretches_the_frame: settings.flag("rectScale")?,
        in_real_time: !settings.flag("scaleWithTimeScale")?,
        axes: axes(settings)?,
        on: state(settings, "")?,
        off: state(settings, "2")?,
    })
}

fn motion(settings: &Record) -> Result<Motion> {
    Ok(Motion {
        animates: if settings.integer("animationType")? == 0 { Animated::Scale } else { Animated::Position },
        loops: settings.flag("looping")?,
        plays_at_once: settings.flag("playOnAwake")?,
        hides_at_the_end: settings.flag("disableObjectAfterAnimation")?,
        in_real_time: settings.flag("ignoreTimeScale")?,
        axes: axes(settings)?,
        curve: settings.curve("curve")?.clone(),
        seconds: settings.number("duration")?,
        multiplier: settings.number("multiplier")?,
        delay: settings.number("firstDelay")?,
    })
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
        let motion = script("CodeAnimation").map(|part| motion(&settings(part)?)).transpose()?;
        let switch = script("CodeStateAnimation").map(|part| switch(&settings(part)?)).transpose()?;
        let frame = raw.components.iter().find(|part| part.class == RECT_TRANSFORM);
        let label = match (script("TextMeshProUGUI"), script("TextMeshPro")) {
            (Some(part), _) => self.label(&part.at, 1.0)?,
            (None, Some(part)) => self.label(&part.at, 1.0 / POINTS_PER_UNIT_IN_THE_WORLD)?,
            (None, None) => None,
        };
        let element = Element {
            name: raw.object.name.clone(),
            parent: raw.parent,
            is_active: raw.object.active,
            frame: frame.map(|part| self::frame(&part.at)).transpose()?,
            position: raw.transform.position,
            rotation: raw.transform.rotation,
            scale: raw.transform.scale,
            label,
            picture: script("Image").map(|part| self.picture(&part.at)).transpose()?,
            motion,
            switch,
        };
        Ok(match self.plane(raw)? {
            Some(picture) if element.picture.is_none() => lying_down(element, picture),
            _ => element,
        })
    }

    pub fn screen(&mut self, name: &str) -> Result<Screen> {
        let branch = Hierarchy::scene(&self.files, MAIN_SCENE)?.branch(&self.files, name)?;
        let elements: Result<_> = branch.nodes.iter().map(|raw| self.element(raw)).collect();
        Ok(Screen { elements: elements? })
    }

    pub fn travel(&self) -> Result<Travel> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let (_, manager) = main.find_script("GameManager")?;
        let game = self.settings.read(&self.files, &manager.at)?.values;
        let animation = reference(&game, "mapAnimation")?;
        let holder = main.owner(&self.files, &manager.at, animation)?;
        let (Some(holder), Some(animation)) = (holder, self.files.follow(&manager.at, animation)?) else {
            return fail("nothing slides the maps");
        };
        Ok(Travel {
            map: switch(&self.settings.read(&self.files, &animation)?.values)?,
            starts_at: main.nodes[holder].transform.position,
            players: game.curve("movePlayerCurve")?.clone(),
            players_seconds: game.number("movePlayerTime")?,
        })
    }

    pub fn words_for_winners(&self) -> Result<Vec<String>> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let (_, words) = main.find_script("Vicotory")?;
        let settings = self.settings.read(&self.files, &words.at)?.values;
        let Value::List(words) = settings.get("standard")? else { return fail("no words for winners") };
        let word = |word: &Value| match word {
            Value::Text(word) => Ok(word.clone()),
            _ => fail("a word for winners is no text"),
        };
        words.iter().map(word).collect()
    }

    pub fn chat_rules(&self) -> Result<ChatRules> {
        let mut lists = lists_of_a_new(&self.files, "DontBeRude")?;
        let Some(instead) = lists.pop().filter(|instead| instead.len() == lists.len()) else {
            return fail("the rules for the chat are not as expected");
        };
        Ok(ChatRules { rude: lists, instead })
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

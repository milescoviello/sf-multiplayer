use std::collections::BTreeSet;

use sf_maps::Curve;

pub const WHITE: [f32; 4] = [1.0; 4];
pub const NO_COLOR: [f32; 4] = [0.0; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Texture(pub usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    #[default]
    Argb32 = 0,
    ArgbHalf = 2,
    Rgb565 = 4,
    Argb4444 = 5,
    Argb1555 = 6,
    Default = 7,
    Argb2101010 = 8,
    DefaultHdr = 9,
    RgHalf = 13,
    RFloat = 14,
    RHalf = 15,
    R8 = 16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFormat {
    Rgb24 = 3,
    Argb32 = 5,
    RgbaHalf = 17,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadWrite {
    #[default]
    Default = 0,
    Linear = 1,
    Srgb = 2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    Point = 0,
    Bilinear = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wrap {
    #[default]
    Repeat = 0,
    Clamp = 1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surface {
    pub size: [i32; 2],
    pub depth: i32,
    pub format: Format,
    pub filter: Filter,
    pub wrap: Wrap,
    pub is_srgb: bool,
    pub is_there: bool,
    pub is_destroyed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Nothing,
    CameraTarget,
    GBuffer0,
    Named(&'static str),
    Texture(Texture),
}

impl From<Option<Texture>> for Place {
    fn from(texture: Option<Texture>) -> Self {
        texture.map_or(Self::Nothing, Self::Texture)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraEvent {
    AfterFinalPass = 9,
    BeforeImageEffectsOpaque = 12,
    AfterImageEffectsOpaque = 13,
    BeforeImageEffects = 18,
    BeforeReflections = 21,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Float(f32),
    Int(i32),
    Vector([f32; 4]),
    Matrix([f32; 16]),
    Texture(Option<Texture>),
    Buffer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub name: &'static str,
    pub size: [i32; 2],
    pub depth: i32,
    pub filter: Filter,
    pub format: Format,
    pub kind: ReadWrite,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Later {
    IsNamed(&'static str),
    Clears,
    IsGone,
    Takes(Room),
    GivesBack(&'static str),
    SetsFloat(&'static str, f32),
    SetsVector(&'static str, [f32; 4]),
    SetsTexture(&'static str, Place),
    Draws { from: Place, to: Place, material: Option<&'static str>, pass: i32 },
    AimsAt([Place; 2], Place),
    DrawsAShape { material: &'static str, pass: i32 },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Made,
    Points(Vec<[f32; 3]>),
    Places(Vec<[f32; 2]>),
    Triangles(Vec<i32>),
    Lines(Vec<i32>),
    Normals,
    Bounds,
    Uploaded,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Program {
    Finds(&'static str),
    SetsBuffer(i32, &'static str),
    SetsTexture(i32, &'static str, Texture),
    SetsVector(&'static str, [f32; 4]),
    Runs(i32, [i32; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    MakesMaterial(&'static str),
    Sets(&'static str, &'static str, Value),
    Enables(&'static str, &'static str),
    ForgetsKeywords(&'static str),
    UsesPass(&'static str, i32),
    MakesPicture(Texture, PictureFormat),
    MakesTarget(Texture),
    Takes(Texture, ReadWrite),
    GivesBack(Texture),
    Creates(Texture),
    Empties(Texture),
    Filters(Texture, Filter),
    Wraps(Texture, Wrap),
    SetsAnisotropy(Texture, i32),
    Paints(Texture, [i32; 2], Vec<[f32; 4]>),
    PaintsOne(Texture, [i32; 2], [f32; 4]),
    Applies(Texture, bool),
    Copies(Option<Texture>, Option<Texture>),
    Draws { from: Option<Texture>, to: Option<Texture>, material: &'static str, pass: i32 },
    DrawsInto(Option<Texture>),
    AimsAt([Texture; 2], Texture),
    Cleans(bool, [f32; 4]),
    PushesMatrix,
    PopsMatrix,
    LooksFlat,
    BeginsStrip,
    Corner([f32; 2]),
    Ends,
    Shows(Texture, [f32; 4]),
    Later(Later),
    HangsUp(CameraEvent),
    TakesDown(CameraEvent),
    KeepsDepth(i32),
    SeesThrough([f32; 16]),
    WouldSeeThrough([f32; 16]),
    StopsShakingWhatIsTransparent,
    SeesAsBefore,
    Shape(Shape),
    LoadsProgram(&'static str),
    LoadsNoise(Texture, usize),
    Program(Program),
    MakesBuffer(usize),
    FillsBuffer(usize),
    DropsBuffer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FogMode {
    Linear = 1,
    Exponential = 2,
    ExponentialSquared = 3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderSettings {
    pub fog: bool,
    pub fog_mode: FogMode,
    pub fog_density: f32,
    pub fog_start: f32,
    pub fog_end: f32,
    pub fog_color: [f32; 4],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub formats: BTreeSet<Format>,
    pub supports_compute_shaders: bool,
    pub supports_motion_vectors: bool,
    pub is_mobile: bool,
    pub is_open_gl_es_2: bool,
    pub is_linear: bool,
    pub render_targets: i32,
    pub shader_level: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    pub field_of_view: f32,
    pub near: f32,
    pub far: f32,
    pub orthographic_size: f32,
    pub aspect: f32,
    pub is_orthographic: bool,
    pub is_hdr: bool,
    pub is_deferred: bool,
    pub size: [i32; 2],
    pub rect: [f32; 4],
    pub projection: [f32; 16],
    pub world_to_camera: [f32; 16],
}

#[derive(Clone, Copy, Debug)]
pub struct Natives {
    pub evaluate_curve: fn(&Curve, f32) -> f32,
    pub gamma_to_linear: fn(f32) -> f32,
    pub linear_to_gamma: fn(f32) -> f32,
    pub inverse: fn([f32; 16]) -> [f32; 16],
    pub orthographic: fn([f32; 6]) -> [f32; 16],
}

#[derive(Clone, Debug)]
pub struct Drawing {
    pub calls: Vec<Call>,
    pub natives: Natives,
    pub card: Card,
    pub camera: Camera,
    pub settings: RenderSettings,
    pub screen: [i32; 2],
    surfaces: Vec<Surface>,
    taken: Vec<(Texture, ReadWrite)>,
    released: Vec<(Texture, ReadWrite)>,
    doomed: Vec<Texture>,
    active: Option<Texture>,
}

impl Drawing {
    pub fn new(natives: Natives, card: Card, camera: Camera, settings: RenderSettings, screen: [i32; 2]) -> Self {
        Self {
            calls: vec![],
            natives,
            card,
            camera,
            settings,
            screen,
            surfaces: vec![],
            taken: vec![],
            released: vec![],
            doomed: vec![],
            active: None,
        }
    }

    pub fn say(&mut self, call: Call) {
        self.calls.push(call);
    }

    pub fn later(&mut self, later: Later) {
        self.say(Call::Later(later));
    }

    pub fn set(&mut self, material: &'static str, name: &'static str, value: Value) {
        self.say(Call::Sets(material, name, value));
    }

    pub fn set_vector<const N: usize>(&mut self, material: &'static str, name: &'static str, vector: [f32; N]) {
        self.set(material, name, Value::Vector(widened(vector)));
    }

    pub fn enter(&mut self, surface: Surface) -> Texture {
        self.surfaces.push(surface);
        Texture(self.surfaces.len())
    }

    pub fn surface(&self, texture: Texture) -> &Surface {
        &self.surfaces[texture.0 - 1]
    }

    fn surface_mut(&mut self, texture: Texture) -> &mut Surface {
        &mut self.surfaces[texture.0 - 1]
    }

    pub fn size(&self, texture: Texture) -> [i32; 2] {
        self.surface(texture).size
    }

    pub fn resize(&mut self, texture: Texture, size: [i32; 2]) {
        self.surface_mut(texture).size = size;
    }

    pub fn forget_what_was_released(&mut self) -> Vec<Texture> {
        self.released.drain(..).map(|(texture, _)| texture).collect()
    }

    pub fn exists(&self, texture: Option<Texture>) -> Option<Texture> {
        texture.filter(|texture| !self.surface(*texture).is_destroyed)
    }

    pub fn is_created(&self, texture: Option<Texture>) -> bool {
        self.exists(texture).is_some_and(|texture| self.surface(texture).is_there)
    }

    pub fn lose_everything(&mut self) {
        for surface in &mut self.surfaces {
            surface.is_there = false;
        }
    }

    pub fn new_target(&mut self, size: [i32; 2], depth: i32, format: Format) -> Texture {
        let is_srgb = self.card.is_linear;
        let texture = self.enter(Surface { size, depth, format, is_srgb, is_there: true, ..Surface::default() });
        self.say(Call::MakesTarget(texture));
        texture
    }

    pub fn new_picture(&mut self, size: [i32; 2], format: PictureFormat) -> Texture {
        let texture = self.enter(Surface { size, is_there: true, ..Surface::default() });
        self.say(Call::MakesPicture(texture, format));
        texture
    }

    pub fn get_temporary(&mut self, size: [i32; 2], depth: i32, format: Format, kind: ReadWrite) -> Texture {
        let fits = |(texture, own): &(Texture, ReadWrite)| {
            let surface = self.surface(*texture);
            (surface.size, surface.depth, surface.format, *own) == (size, depth, format, kind)
        };
        let texture = match self.released.iter().position(fits) {
            Some(place) => self.released.remove(place).0,
            None => self.enter(Surface { size, depth, format, is_there: true, ..Surface::default() }),
        };
        self.taken.push((texture, kind));
        self.say(Call::Takes(texture, kind));
        texture
    }

    pub fn release_temporary(&mut self, texture: Texture) {
        if let Some(place) = self.taken.iter().position(|(own, _)| *own == texture) {
            self.released.push(self.taken.remove(place));
        }
        self.say(Call::GivesBack(texture));
    }

    pub fn set_filter(&mut self, texture: Texture, filter: Filter) {
        self.surface_mut(texture).filter = filter;
        self.say(Call::Filters(texture, filter));
    }

    pub fn set_wrap(&mut self, texture: Texture, wrap: Wrap) {
        self.surface_mut(texture).wrap = wrap;
        self.say(Call::Wraps(texture, wrap));
    }

    pub fn destroy(&mut self, texture: Option<Texture>) {
        self.doomed.extend(self.exists(texture));
    }

    pub fn end_of_frame(&mut self) -> Vec<Texture> {
        let doomed = std::mem::take(&mut self.doomed);
        for texture in &doomed {
            self.surface_mut(*texture).is_destroyed = true;
        }
        doomed
    }

    pub fn blit(&mut self, from: Option<Texture>, to: Option<Texture>, material: &'static str, pass: i32) {
        self.say(Call::Draws { from, to, material, pass });
    }

    pub fn copy(&mut self, from: Option<Texture>, to: Option<Texture>) {
        self.say(Call::Copies(from, to));
    }

    pub fn draw_into(&mut self, target: Option<Texture>) -> Option<Texture> {
        self.say(Call::DrawsInto(target));
        std::mem::replace(&mut self.active, target)
    }
}

pub fn widened<const N: usize>(vector: [f32; N]) -> [f32; 4] {
    std::array::from_fn(|index| vector.get(index).copied().unwrap_or(0.0))
}

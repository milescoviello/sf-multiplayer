use super::drawing::{Call, Drawing, Later, PictureFormat, Place, Program, Shape, Texture, Value};
use crate::answers::{list, yes};
use crate::dice::fingerprint;

fn bits(numbers: impl IntoIterator<Item = f32>) -> Vec<String> {
    numbers.into_iter().map(|number| format!("{:08x}", number.to_bits())).collect()
}

fn all(numbers: impl IntoIterator<Item = f32>) -> String {
    list(bits(numbers))
}

fn print_of(numbers: impl IntoIterator<Item = f32>) -> u64 {
    fingerprint(&bits(numbers).join(" "))
}

fn own(texture: Texture) -> String {
    format!("#{}", texture.0)
}

fn maybe(texture: Option<Texture>) -> String {
    texture.map_or("nothing".into(), own)
}

fn place(place: Place) -> String {
    match place {
        Place::Nothing => "nothing".into(),
        Place::CameraTarget => "CameraTarget".into(),
        Place::GBuffer0 => "GBuffer0".into(),
        Place::Named(name) => name.into(),
        Place::Texture(texture) => own(texture),
    }
}

fn later(later: &Later) -> String {
    match later {
        Later::IsNamed(name) => (*name).into(),
        Later::Clears => "clears".into(),
        Later::IsGone => "is gone".into(),
        Later::Takes(room) => {
            let [width, height] = room.size;
            let (filter, format, kind) = (room.filter as i32, room.format as i32, room.kind as i32);
            format!("takes {} {width} {height} {} {filter} {format} {kind}", room.name, room.depth)
        }
        Later::GivesBack(name) => format!("gives back {name}"),
        Later::SetsFloat(name, value) => format!("{name} {:08x}", value.to_bits()),
        Later::SetsVector(name, value) => format!("{name} {}", all(*value)),
        Later::SetsTexture(name, value) => format!("{name} {}", place(*value)),
        Later::Draws { from, to, material, pass } => {
            format!("draws {} {} {} {pass}", place(*from), place(*to), material.unwrap_or("nothing"))
        }
        Later::AimsAt(colors, depth) => format!("aims at {} {}", list(colors.map(place)), place(*depth)),
        Later::DrawsAShape { material, pass } => {
            const SUM_OF_THE_MATRIX: f32 = 4.0;
            format!("draws a shape {material} 0 {pass} {:08x}", SUM_OF_THE_MATRIX.to_bits())
        }
    }
}

fn shape(shape: &Shape) -> String {
    const LINES: i32 = 3;
    match shape {
        Shape::Made => "makes a shape".into(),
        Shape::Points(points) => {
            format!("shape: points {} {}", points.len(), print_of(points.iter().flatten().copied()))
        }
        Shape::Places(places) => {
            format!("shape: places 0 {} {}", places.len(), print_of(places.iter().flatten().copied()))
        }
        Shape::Triangles(corners) => format!("shape: triangles {}", list(corners)),
        Shape::Lines(ends) => {
            format!("shape: indices {} {} {LINES} 0", ends.len(), ends.last().copied().unwrap_or_default())
        }
        Shape::Normals => "shape: normals".into(),
        Shape::Bounds => "shape: bounds".into(),
        Shape::Uploaded => "shape: uploads yes".into(),
    }
}

fn program(program: &Program) -> String {
    match program {
        Program::Finds(name) => format!("finds {name}"),
        Program::SetsBuffer(kernel, name) => format!("{kernel} {name} buffer"),
        Program::SetsTexture(kernel, name, texture) => format!("{kernel} {name} {}", own(*texture)),
        Program::SetsVector(name, value) => format!("{name} {}", all(*value)),
        Program::Runs(kernel, [x, y, z]) => format!("runs {kernel} {x} {y} {z}"),
    }
}

fn value(value: &Value) -> String {
    match value {
        Value::Float(number) => format!("{:08x}", number.to_bits()),
        Value::Int(number) => number.to_string(),
        Value::Vector(vector) => all(*vector),
        Value::Matrix(matrix) => all(*matrix),
        Value::Texture(texture) => maybe(*texture),
        Value::Buffer => "buffer".into(),
    }
}

fn made(drawing: &Drawing, texture: Texture) -> String {
    let surface = drawing.surface(texture);
    let [width, height] = surface.size;
    format!("{} {width} {height} {} {}", own(texture), surface.depth, surface.format as i32)
}

pub fn words(drawing: &Drawing, call: &Call) -> String {
    const STRIP: i32 = 5;
    const DEPTH_OF_THE_CORNERS: f32 = 0.1;
    match call {
        Call::MakesMaterial(name) => format!("makes {name}"),
        Call::Sets(material, name, given) => format!("{material} {name} {}", value(given)),
        Call::Enables(material, keyword) => format!("{material} +{keyword}"),
        Call::ForgetsKeywords(material) => format!("{material} clears yes"),
        Call::UsesPass(material, pass) => format!("{material} pass {pass}"),
        Call::MakesPicture(texture, format) => {
            let [width, height] = drawing.size(*texture);
            let is_linear = yes(*format == PictureFormat::RgbaHalf);
            format!("makes {} {width} {height} {} no {is_linear}", own(*texture), *format as i32)
        }
        Call::MakesTarget(texture) => {
            format!("makes {} {}", made(drawing, *texture), yes(drawing.surface(*texture).is_srgb))
        }
        Call::Takes(texture, kind) => format!("takes {} {}", made(drawing, *texture), *kind as i32),
        Call::GivesBack(texture) => format!("gives back {}", own(*texture)),
        Call::Creates(texture) => format!("creates {}", own(*texture)),
        Call::Empties(texture) => format!("empties {}", own(*texture)),
        Call::Filters(texture, filter) => format!("filters {} {}", own(*texture), *filter as i32),
        Call::Wraps(texture, wrap) => format!("wraps {} {}", own(*texture), *wrap as i32),
        Call::SetsAnisotropy(texture, level) => format!("sharpens {} {level}", own(*texture)),
        Call::Paints(texture, [width, height], colors) => {
            format!("paints {} {width} {height} {}", own(*texture), print_of(colors.iter().flatten().copied()))
        }
        Call::PaintsOne(texture, [x, y], color) => format!("paints {} {x} {y} {}", own(*texture), all(*color)),
        Call::Applies(texture, has_levels) => format!("applies {} {} no", own(*texture), yes(*has_levels)),
        Call::Copies(from, to) => format!("copies {} {}", maybe(*from), maybe(*to)),
        Call::Draws { from, to, material, pass } => {
            format!("draws {} {} {material} {pass}", maybe(*from), maybe(*to))
        }
        Call::DrawsInto(texture) => format!("draws into {}", maybe(*texture)),
        Call::AimsAt(colors, depth) => format!("aims at {} -{}", list(colors.map(|own| own.0)), depth.0),
        Call::Cleans(color, background) => {
            format!("cleans no {} {} {:08x}", yes(*color), all(*background), 1_f32.to_bits())
        }
        Call::PushesMatrix => "pushes the matrix".into(),
        Call::PopsMatrix => "pops the matrix".into(),
        Call::LooksFlat => "looks flat".into(),
        Call::BeginsStrip => format!("begins {STRIP}"),
        Call::Corner([x, y]) => {
            let [x, y, z] = [*x, *y, DEPTH_OF_THE_CORNERS].map(f32::to_bits);
            format!("on the picture {x:08x} {y:08x}\npoint {x:08x} {y:08x} {z:08x}")
        }
        Call::Ends => "ends".into(),
        Call::Shows(texture, at) => format!("shows {} {}", own(*texture), bits(*at).join(" ")),
        Call::Later(step) => format!("later: {}", later(step)),
        Call::HangsUp(event) => format!("hangs up {}", *event as i32),
        Call::TakesDown(event) => format!("takes down {}", *event as i32),
        Call::KeepsDepth(flags) => format!("keeps {flags}"),
        Call::SeesThrough(matrix) => format!("sees through {}", all(*matrix)),
        Call::WouldSeeThrough(matrix) => format!("would see through {}", all(*matrix)),
        Call::StopsShakingWhatIsTransparent => "shakes what can be seen through no".into(),
        Call::SeesAsBefore => "sees as before".into(),
        Call::Shape(own) => shape(own),
        Call::LoadsProgram(path) => format!("loads {path}"),
        Call::LoadsNoise(_, index) => format!("loads Bluenoise64/LDR_LLL1_{index}"),
        Call::Program(step) => format!("program: {}", program(step)),
        Call::MakesBuffer(count) => format!("makes a buffer {count} 4 0"),
        Call::FillsBuffer(count) => format!("fills the buffer {count} 4"),
        Call::DropsBuffer => "drops the buffer".into(),
    }
}

use std::collections::HashSet;

use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_unused_scripts::text_examples::engine::{Engine, Wait};
use sf_unused_scripts::text_examples::floating_text::Text;
use sf_unused_scripts::text_examples::label::{Alignment, Bounds, Font, Label, Layout};
use sf_unused_scripts::text_examples::legacy_text::{Anchor, LegacyText};
use sf_unused_scripts::text_examples::text_info::{CharacterInfo, LineInfo, LinkInfo, MeshInfo, TextInfo, WordInfo};

use crate::answers::{Answers, list, yes};
use crate::dice::Dice;

pub struct Stage {
    pub random: UnityRandom,
    pub time: f32,
    pub step: f32,
    pub real_time: f32,
    pub missing: HashSet<String>,
}

impl Stage {
    pub fn begin(dice: &mut Dice) -> Self {
        let random = UnityRandom::new(dice.roll(1_000_000) as i32);
        Self { random, time: 0.0, step: 0.0, real_time: 0.0, missing: HashSet::new() }
    }

    pub fn begin_a_frame(&mut self, seconds: f32, real: f32) {
        self.step = seconds;
        self.time += seconds;
        self.real_time += real;
    }
}

pub fn a_font(name: &str) -> Font {
    Font { name: name.to_owned(), material: format!("{name}'s material") }
}

pub fn a_label() -> Label {
    let mut own = Label::default();
    own.set_font(a_font("rolled font"));
    own
}

impl Engine for Stage {
    fn random(&mut self) -> &mut UnityRandom {
        &mut self.random
    }

    fn time(&self) -> f32 {
        self.time
    }

    fn delta_time(&self) -> f32 {
        self.step
    }

    fn fixed_delta_time(&self) -> f32 {
        0.02
    }

    fn default_font(&self) -> Option<Font> {
        Some(a_font("rolled font"))
    }

    fn font(&self, path: &str) -> Option<Font> {
        (!self.missing.contains(path)).then(|| a_font(path))
    }

    fn material(&self, path: &str) -> Option<String> {
        (!self.missing.contains(path)).then(|| path.to_owned())
    }

    fn looking_along(&self, direction: Vec3) -> Quat {
        Quat { x: direction.x, y: direction.y, z: direction.z, w: 2.0 }
    }

    fn turned(&self, _: Quat, direction: Vec3) -> Vec3 {
        direction
    }
}

pub struct Library<'a>(pub &'a mut Dice);

impl Layout for Library<'_> {
    fn force_mesh_update(&mut self, label: &mut Label) {
        lay_out(self.0, label);
    }

    fn preferred_size(&mut self, label: &Label) -> [f32; 2] {
        [label.text.encode_utf16().count() as f32 * 7.3, label.font_size * 1.1]
    }
}

fn any(dice: &mut Dice) -> f32 {
    (dice.roll(4001) as i32 - 2000) as f32 / 7.0
}

pub fn spot(dice: &mut Dice) -> Vec3 {
    let [x, y, z] = [(); 3].map(|()| any(dice));
    vec3(x, y, z)
}

fn cut(dice: &mut Dice, letters: usize, most: u32) -> Vec<[usize; 2]> {
    let parts = if letters == 0 { 0 } else { 1 + dice.roll(most.min(letters as u32)) as usize };
    (0..parts).map(|i| [i * letters / parts, (i + 1) * letters / parts - 1]).collect()
}

pub fn lay_out(dice: &mut Dice, label: &mut Label) {
    let materials = 1 + dice.roll(2) as usize;
    let letters = if dice.one_in(6) { 0 } else { 1 + dice.roll(9) as usize };
    let mut quads = vec![0; materials];
    let character = |_| {
        let material = dice.roll(materials as u32) as usize;
        let character = char::from(b'a' + dice.roll(26) as u8);
        let is_visible = !dice.one_in(4);
        let vertex_index = 4 * quads[material];
        quads[material] += 1;
        CharacterInfo {
            character,
            is_visible,
            material_reference_index: material,
            vertex_index,
            base_line: any(dice),
            bottom_left: spot(dice),
            bottom_right: spot(dice),
            top_right: spot(dice),
        }
    };
    let characters: Vec<_> = (0..letters + 2).map(character).collect();
    let lines = cut(dice, letters, 3);
    let words = cut(dice, letters, 4);
    let word = |[first, last]: [usize; 2]| WordInfo {
        first_character_index: first,
        last_character_index: last,
        character_count: last - first + 1,
    };
    let line = |[first, last]: [usize; 2]| LineInfo {
        first_character_index: first,
        last_character_index: last,
        character_count: last - first + 1,
    };
    let a_link = |dice: &mut Dice, _| {
        let id = dice.of(&["id_01", "id_02", "other"]).to_owned();
        let first_character_index = dice.roll(letters as u32) as usize;
        let length = 1 + dice.roll((letters - first_character_index) as u32) as usize;
        LinkInfo { id, first_character_index, length }
    };
    let all_links = if letters == 0 { vec![] } else { dice.some(0, 3, a_link) };
    let mut before = std::mem::take(&mut label.info);
    before.meshes.resize_with(materials.max(before.meshes.len()), MeshInfo::default);
    let meshes =
        before.meshes.into_iter().zip(quads).map(|(old, quads)| MeshInfo { mesh: old.mesh, ..mesh_info(dice, quads) });
    label.info = TextInfo {
        character_count: letters,
        word_count: words.len(),
        line_count: lines.len(),
        material_count: materials,
        characters,
        words: words.into_iter().map(word).collect(),
        lines: lines.into_iter().map(line).collect(),
        links: all_links,
        meshes: meshes.collect(),
        cached: before.cached,
    };
    label.bounds = Bounds { center: spot(dice), extents: spot(dice) };
    label.have_properties_changed = false;
}

fn mesh_info(dice: &mut Dice, quads: usize) -> MeshInfo {
    let mut own = MeshInfo { vertex_count: 4 * quads, ..MeshInfo::default() };
    for _ in 0..4 * (quads + 1 + dice.roll(2) as usize) {
        own.vertices.push(spot(dice));
        own.uvs0.push([(); 2].map(|()| any(dice)));
        own.uvs2.push([(); 2].map(|()| any(dice)));
        own.colors32.push([(); 4].map(|()| dice.roll(256) as u8));
    }
    own
}

pub fn numbers(all: impl IntoIterator<Item = f32>) -> String {
    list(all.into_iter().map(|own| format!("{:08x}", own.to_bits())))
}

pub fn number(own: f32) -> String {
    format!("{:08x}", own.to_bits())
}

pub fn at(own: Vec3) -> String {
    numbers(own.to_array())
}

pub fn turn(own: Quat) -> String {
    numbers([own.x, own.y, own.z, own.w])
}

fn points(all: &[Vec3]) -> String {
    numbers(all.iter().flat_map(|own| own.to_array()))
}

fn places(all: &[[f32; 2]]) -> String {
    numbers(all.iter().flatten().copied())
}

fn bytes(all: &[[u8; 4]]) -> String {
    use std::fmt::Write;
    all.iter().flatten().fold("x".to_owned(), |mut text, own| {
        write!(text, "{own:02x}").expect("a string takes all");
        text
    })
}

pub fn tell_the_shapes(answers: &mut Answers, label: &Label) {
    for own in &label.info.meshes {
        let first = [points(&own.vertices), places(&own.uvs0), places(&own.uvs2), bytes(&own.colors32)];
        answers.say(first.join(" "));
        let shown = &own.mesh;
        let bounds = shown.bounds.map_or("nothing".to_owned(), |bounds| points(&bounds));
        let second = [points(&shown.vertices), places(&shown.uv), places(&shown.uv2), bytes(&shown.colors32), bounds];
        answers.say(second.join(" "));
    }
}

pub fn or_nothing<T: ToString>(own: Option<T>) -> String {
    own.map_or("nothing".to_owned(), |own| own.to_string())
}

pub fn tell_the_wait(answers: &mut Answers, wait: Option<Wait>) {
    match wait {
        None => answers.say("ends"),
        Some(Wait::Frame) => answers.say("waits for a frame"),
        Some(Wait::EndOfFrame) => answers.say("waits for the end"),
        Some(Wait::Seconds(seconds)) => answers.say(format_args!("waits {}", number(seconds))),
    }
}

fn name_of(alignment: Alignment) -> String {
    format!("{alignment:?}")
}

pub fn tell_the_text(answers: &mut Answers, own: &Label) {
    let font = own.font.as_ref().map(|font| &font.name);
    let material = own.font_shared_material.as_ref();
    let (size, alignment) = (number(own.font_size), name_of(own.alignment));
    let color = numbers(own.color);
    answers.say(format_args!(
        "{} {} {} {size} {alignment} {color}",
        own.shown(),
        or_nothing(font),
        or_nothing(material)
    ));
    let flags = [
        own.enable_word_wrapping,
        own.extra_padding,
        own.is_overlay,
        own.is_orthographic,
        own.auto_size_text_container,
    ];
    answers.say(format_args!("{} {}", flags.map(yes).join(" "), own.max_visible_characters));
    answers.say(format_args!("{} {} {}", numbers(own.margin), numbers(own.pivot), numbers(own.size_delta)));
}

pub fn tell_the_old_text(answers: &mut Answers, own: &LegacyText) {
    let font = or_nothing(own.font.as_ref().map(|font| &font.name));
    let material = or_nothing(own.material.as_ref());
    let anchor = name_of_the_anchor(own.anchor);
    answers.say(format_args!("{} {font} {material} {} {anchor} {}", own.text, own.font_size, numbers(own.color)));
}

pub fn name_of_the_anchor(own: Anchor) -> String {
    format!("{own:?}")
}

pub fn tell_any(answers: &mut Answers, text: Option<&Text>) {
    match text {
        Some(Text::Pro(label)) => tell_the_text(answers, label),
        Some(Text::Mesh(text)) => tell_the_old_text(answers, text),
        None => {}
    }
}

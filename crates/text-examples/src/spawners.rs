use sf_physics::math::{Vec3, vec3};

use crate::color::{YELLOW, tone_of};
use crate::engine::Engine;
use crate::floating_text::{Text, TextMeshProFloatingText};
use crate::label::{Alignment, Font, Label};
use crate::legacy_text::{Anchor, LegacyText};

#[derive(Clone, Debug)]
pub struct Spawned {
    pub name: String,
    pub position: Vec3,
    pub scale: Vec3,
    pub has_a_canvas: bool,
    pub text: Option<Text>,
    pub floating_text: Option<TextMeshProFloatingText>,
}

const NEW: &str = "New Game Object";

impl Spawned {
    fn at(position: Vec3, text: Option<Text>) -> Self {
        Self {
            name: NEW.to_owned(),
            position,
            scale: vec3(1.0, 1.0, 1.0),
            has_a_canvas: false,
            text,
            floating_text: None,
        }
    }

    fn float(&mut self, spawn_type: i32) {
        let floating = self.floating_text.insert(TextMeshProFloatingText::awake(&self.name));
        floating.spawn_type = spawn_type;
    }
}

fn anywhere(engine: &mut impl Engine, y: f32) -> Vec3 {
    let x = engine.random().between(-95.0, 95.0);
    vec3(x, y, engine.random().between(-95.0, 95.0))
}

fn big_label(engine: &impl Engine, alignment: Alignment, text: &str) -> Label {
    let mut label = Label { alignment, font_size: 96.0, color: tone_of(YELLOW), ..engine.new_label() };
    label.set_text(text);
    label
}

fn write_big(text: &mut LegacyText, anchor: Anchor, what: &str) {
    text.anchor = anchor;
    text.font_size = 96;
    text.color = tone_of(YELLOW);
    what.clone_into(&mut text.text);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Benchmark02 {
    pub spawn_type: i32,
    pub number_of_npc: i32,
}

impl Default for Benchmark02 {
    fn default() -> Self {
        Self { spawn_type: 0, number_of_npc: 12 }
    }
}

impl Benchmark02 {
    pub fn start(&self, engine: &mut impl Engine) -> Vec<Spawned> {
        let mut spawned = vec![];
        for _ in 0..self.number_of_npc {
            match self.spawn_type {
                0 => {
                    let mut label = big_label(engine, Alignment::Bottom, "!");
                    label.auto_size_text_container = true;
                    label.pivot = [0.5, 0.0];
                    let mut own = Spawned::at(anywhere(engine, 0.25), Some(Text::Pro(Box::new(label))));
                    own.float(0);
                    spawned.push(own);
                }
                1 => {
                    let mut own = Spawned::at(anywhere(engine, 0.25), None);
                    let mut text = LegacyText::default();
                    let is_loaded = text.take_arial(engine).is_some();
                    if is_loaded {
                        write_big(&mut text, Anchor::LowerCenter, "!");
                        own.float(1);
                    }
                    own.text = Some(Text::Mesh(text));
                    spawned.push(own);
                    if !is_loaded {
                        break;
                    }
                }
                2 => {
                    let label = big_label(engine, Alignment::Bottom, "!");
                    let mut own = Spawned::at(anywhere(engine, 5.0), Some(Text::Pro(Box::new(label))));
                    own.has_a_canvas = true;
                    own.scale = vec3(0.1, 0.1, 0.1);
                    own.float(0);
                    spawned.push(own);
                }
                _ => {}
            }
        }
        spawned
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Benchmark03 {
    pub spawn_type: i32,
    pub number_of_npc: i32,
    pub the_font: Option<Font>,
}

impl Default for Benchmark03 {
    fn default() -> Self {
        Self { spawn_type: 0, number_of_npc: 12, the_font: None }
    }
}

impl Benchmark03 {
    pub fn start(&self, engine: &impl Engine) -> Vec<Spawned> {
        let mut spawned = vec![];
        for _ in 0..self.number_of_npc {
            if self.spawn_type == 0 {
                spawned.push(Spawned::at(
                    Vec3::ZERO,
                    Some(Text::Pro(Box::new(big_label(engine, Alignment::Center, "@")))),
                ));
                continue;
            }
            let mut text = LegacyText::default();
            let font = self.the_font.clone();
            let is_loaded = font.is_some();
            if let Some(font) = font {
                text.take_the_font(font);
                write_big(&mut text, Anchor::MiddleCenter, "@");
            }
            spawned.push(Spawned::at(Vec3::ZERO, Some(Text::Mesh(text))));
            if !is_loaded {
                break;
            }
        }
        spawned
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Benchmark04 {
    pub spawn_type: i32,
    pub min_point_size: i32,
    pub max_point_size: i32,
    pub steps: i32,
}

impl Default for Benchmark04 {
    fn default() -> Self {
        Self { spawn_type: 0, min_point_size: 12, max_point_size: 64, steps: 4 }
    }
}

#[derive(Clone, Debug)]
pub struct Sizes {
    pub orthographic_size: f32,
    pub spawned: Vec<Spawned>,
}

impl Benchmark04 {
    pub fn start(&self, own: Vec3, screen: [i32; 2], engine: &impl Engine) -> Sizes {
        let [width, height] = screen;
        let half = f64::from((height / 2) as f32);
        let aspect = f64::from(width as f32 / height as f32);
        let mut used = 0.0_f32;
        let mut spawned = vec![];
        let mut size = self.min_point_size;
        while size <= self.max_point_size {
            if self.spawn_type == 0 {
                let mut object = Spawned::at(Vec3::ZERO, None);
                object.name = format!("Text - {size} Pts");
                if f64::from(used) > half * 2.0 {
                    spawned.push(object);
                    break;
                }
                let share = f64::from(0.975_f32);
                object.position =
                    own + vec3((aspect * -half * share) as f32, (half * share - f64::from(used)) as f32, 0.0);
                let mut label = Label {
                    pivot: [0.0, 0.5],
                    extra_padding: true,
                    is_orthographic: true,
                    font_size: size as f32,
                    ..engine.new_label()
                };
                label.set_text(&format!("{size} pts - Lorem ipsum dolor sit..."));
                object.text = Some(Text::Pro(Box::new(label)));
                spawned.push(object);
                used += size as f32;
            }
            size += self.steps;
        }
        Sizes { orthographic_size: half as f32, spawned }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextMeshSpawner {
    pub spawn_type: i32,
    pub number_of_npc: i32,
    pub the_font: Option<Font>,
}

impl Default for TextMeshSpawner {
    fn default() -> Self {
        Self { spawn_type: 0, number_of_npc: 12, the_font: None }
    }
}

impl TextMeshSpawner {
    pub fn start(&self, engine: &mut impl Engine) -> Vec<Spawned> {
        let mut spawned = vec![];
        for _ in 0..self.number_of_npc {
            let mut own = Spawned::at(anywhere(engine, 0.5), None);
            if self.spawn_type == 0 {
                own.text = Some(Text::Pro(Box::new(big_label(engine, Alignment::default(), "!"))));
                own.float(0);
                spawned.push(own);
                continue;
            }
            let mut text = LegacyText::default();
            if let Some(font) = self.the_font.clone() {
                text.take_the_font(font);
                write_big(&mut text, Anchor::LowerCenter, "!");
                own.float(1);
            }
            own.text = Some(Text::Mesh(text));
            spawned.push(own);
            if self.the_font.is_none() {
                break;
            }
        }
        spawned
    }
}

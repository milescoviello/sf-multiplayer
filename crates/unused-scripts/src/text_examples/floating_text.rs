use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::clamp;

use super::color::{color_of, tone_of};
use super::engine::{Engine, Wait};
use super::label::{Alignment, Label};
use super::legacy_text::{Anchor, LegacyText};
use super::place::Place;
use super::text_info::Color;
use super::vertex_color_cycler::any_color;

const COUNT_DURATION: f64 = 2.0;
const ACCURACY: f64 = 1000.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Text {
    Pro(Box<Label>),
    Mesh(LegacyText),
}

#[derive(Clone, Copy, Debug, Default)]
struct Count {
    starting: f32,
    current: f32,
    start_position: Vec3,
    start_color: Color,
    alpha: f32,
    fade_duration: f32,
    is_over: bool,
}

#[derive(Clone, Debug)]
pub struct TextMeshProFloatingText {
    pub spawn_type: i32,
    pub name: String,
    pub text: Option<Text>,
    pub floating: Place,
    last_position: Vec3,
    last_rotation: Quat,
    count: Count,
}

impl TextMeshProFloatingText {
    pub fn awake(name: &str) -> Self {
        Self {
            spawn_type: 0,
            name: format!("{name} floating text"),
            text: None,
            floating: Place::default(),
            last_position: Vec3::ZERO,
            last_rotation: Quat::IDENTITY,
            count: Count::default(),
        }
    }

    pub fn start(&mut self, own: &mut Place, camera: &Place, engine: &mut impl Engine) -> Option<Wait> {
        match self.spawn_type {
            0 => {
                self.floating.position = own.position + vec3(0.0, 15.0, 0.0);
                self.text = Some(Text::Pro(Box::new(Label {
                    size_delta: [3.0, 3.0],
                    alignment: Alignment::Center,
                    color: tone_of(any_color(engine)),
                    font_size: 24.0,
                    ..engine.new_label()
                })));
            }
            1 => {
                self.floating.position = own.position + vec3(0.0, 15.0, 0.0);
                let mut text = LegacyText::default();
                let is_loaded = text.take_arial(engine).is_some();
                if is_loaded {
                    text.color = tone_of(any_color(engine));
                    text.anchor = Anchor::LowerCenter;
                    text.font_size = 24;
                }
                self.text = Some(Text::Mesh(text));
                if !is_loaded {
                    return None;
                }
            }
            _ => return None,
        }
        Some(self.begin_to_count(own, camera, engine))
    }

    fn begin_to_count(&mut self, own: &mut Place, camera: &Place, engine: &mut impl Engine) -> Wait {
        let starting = engine.random().between(5.0, 20.0);
        let color = match &self.text {
            Some(Text::Pro(label)) => label.color,
            Some(Text::Mesh(text)) => text.color,
            None => [0.0; 4],
        };
        self.count = Count {
            starting,
            current: starting,
            start_position: self.floating.position,
            start_color: color_of(color),
            alpha: 255.0,
            fade_duration: (3.0 / f64::from(starting) * COUNT_DURATION) as f32,
            is_over: false,
        };
        self.display(own, camera, engine)
    }

    pub fn display(&mut self, own: &mut Place, camera: &Place, engine: &mut impl Engine) -> Wait {
        if self.count.is_over {
            self.floating.position = self.count.start_position;
            return self.begin_to_count(own, camera, engine);
        }
        if self.count.current <= 0.0 {
            self.count.is_over = true;
            return Wait::Seconds(engine.random().between(0.1, 1.0));
        }
        let seconds = f64::from(engine.delta_time());
        self.count_down(seconds);
        self.write();
        let up = (f64::from(self.count.starting) * seconds) as f32;
        self.floating.position += vec3(0.0, up, 0.0);
        self.look_at_the_camera(own, camera, engine);
        Wait::EndOfFrame
    }

    fn count_down(&mut self, seconds: f64) {
        let Count { starting, current, alpha, fade_duration, .. } = &mut self.count;
        *current = (f64::from(*current) - seconds / COUNT_DURATION * f64::from(*starting)) as f32;
        if *current <= 3.0 {
            let faded = f64::from(*alpha) - seconds / f64::from(*fade_duration) * 255.0;
            *alpha = clamp(faded as f32, 0.0, 255.0);
        }
    }

    fn write(&mut self) {
        let [r, g, b, _] = self.count.start_color;
        let color = tone_of([r, g, b, self.count.alpha as u8]);
        let number = self.count.current as i32;
        match &mut self.text {
            Some(Text::Pro(label)) => {
                label.set_text_with("{0}", [number as f32, 0.0, 0.0]);
                label.color = color;
            }
            Some(Text::Mesh(text)) => {
                text.text = number.to_string();
                text.color = color;
            }
            None => {}
        }
    }

    fn look_at_the_camera(&mut self, own: &mut Place, camera: &Place, engine: &impl Engine) {
        if is_nearly(&self.last_position.to_array(), &camera.position.to_array())
            && is_nearly(&parts(self.last_rotation), &parts(camera.rotation))
        {
            return;
        }
        self.last_position = camera.position;
        self.last_rotation = camera.rotation;
        self.floating.turn_to(self.last_rotation);
        let away = own.position - self.last_position;
        own.turn_to(engine.looking_along(vec3(away.x, 0.0, away.z)));
    }
}

fn parts(q: Quat) -> [f32; 4] {
    [q.x, q.y, q.z, q.w]
}

fn is_nearly(one: &[f32], other: &[f32]) -> bool {
    let whole = |part: f32| (f64::from(part) * ACCURACY) as i32;
    one.iter().zip(other).all(|(one, other)| whole(*one) == whole(*other))
}

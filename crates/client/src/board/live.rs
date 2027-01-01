use fastrand::Rng;
use glam::{Quat, Vec2, Vec3};
use sf_maps::Call;
use sf_maps::draw::Element;
use sf_physics::math;
use sf_physics::unity::Local;
use sf_stage::{AnimationTarget, CodeAnimation, CodeStateAnimation, Frame, Property};

use super::selectable::Selectable;

#[derive(Clone, Debug, PartialEq)]
pub struct Rect {
    pub is_active: bool,
    pub has_frame: bool,
    pub anchored: Vec2,
    pub size: Vec2,
    pub position: Vec3,
    pub scale: Vec3,
}

#[derive(Clone)]
pub struct Live {
    pub selectable: Option<Selectable>,
    pub rect: Rect,
    pub tint: [f32; 4],
    pub held_at: Option<Vec3>,
    pub placed: Option<Local>,
    pub turned_to: Option<Quat>,
    was_seen: bool,
    code_animation: Option<CodeAnimation>,
    state_animation: Option<CodeStateAnimation>,
}

impl AnimationTarget for Rect {
    fn has_rect_transform(&self) -> bool {
        self.has_frame
    }

    fn get(&self, property: Property) -> math::Vec3 {
        let flat = |value: Vec2| math::vec3(value.x, value.y, 0.0);
        match property {
            Property::LocalPosition if self.has_frame => math::vec3(self.anchored.x, self.anchored.y, self.position.z),
            Property::LocalPosition => math::Vec3::from_array(self.position.to_array()),
            Property::LocalScale => math::Vec3::from_array(self.scale.to_array()),
            Property::AnchoredPosition => flat(self.anchored),
            Property::SizeDelta => flat(self.size),
        }
    }

    fn set(&mut self, property: Property, to: math::Vec3) {
        let (to, flat) = (Vec3::from_array(to.to_array()), Vec2::new(to.x, to.y));
        match property {
            Property::LocalPosition if self.has_frame => (self.anchored, self.position.z) = (flat, to.z),
            Property::LocalPosition => self.position = to,
            Property::LocalScale => self.scale = to,
            Property::AnchoredPosition => self.anchored = flat,
            Property::SizeDelta => self.size = flat,
        }
    }

    fn set_active(&mut self, on: bool) {
        self.is_active = on;
    }

    fn invoke(&mut self, _: &[Call]) {}
}

impl Live {
    pub fn of(element: &Element) -> Self {
        let frame = element.frame.unwrap_or_default();
        let rect = Rect {
            is_active: element.is_active,
            has_frame: element.frame.is_some(),
            anchored: frame.position.into(),
            size: frame.size.into(),
            position: element.position.into(),
            scale: element.scale.into(),
        };
        Self {
            selectable: element.button.as_ref().map(Selectable::of),
            rect,
            tint: [1.0; 4],
            held_at: None,
            placed: None,
            turned_to: None,
            was_seen: false,
            code_animation: None,
            state_animation: None,
        }
    }

    fn animation<'a>(&'a mut self, element: &Element) -> Option<(&'a mut CodeAnimation, &'a mut Rect)> {
        let own = element.code_animation.as_ref()?;
        let rect = &mut self.rect;
        Some((
            self.code_animation
                .get_or_insert_with(|| CodeAnimation::awake(own, [1.0, Rng::new().f32() * own.random_duration], rect)),
            rect,
        ))
    }

    pub fn wake(&mut self, element: &Element, is_seen: bool, frame: Frame) {
        if is_seen == self.was_seen {
            return;
        }
        self.was_seen = is_seen;
        if !is_seen {
            if let Some(animation) = &mut self.code_animation {
                animation.on_disable(&mut self.rect);
            }
            if let Some(animation) = &mut self.state_animation {
                animation.stop_all_coroutines();
            }
            return;
        }
        if let Some((animation, rect)) = self.animation(element) {
            animation.on_enable(frame, rect);
        }
        if let (None, Some(own)) = (&self.state_animation, &element.state_animation) {
            self.state_animation = Some(CodeStateAnimation::start(own, &mut self.rect));
        }
    }

    pub fn play(&mut self, element: &Element, is_seen: bool, frame: Frame) {
        if let Some((animation, rect)) = self.animation(element) {
            animation.play(frame, rect, is_seen);
        }
    }

    pub fn is_playing(&self) -> bool {
        self.code_animation.as_ref().is_some_and(CodeAnimation::is_playing)
    }

    pub fn state1(&mut self) -> Option<&mut bool> {
        self.state_animation.as_mut().map(|animation| &mut animation.state1)
    }

    pub fn is_in_state1(&self) -> Option<bool> {
        self.state_animation.as_ref().map(|animation| animation.state1)
    }

    pub fn step(&mut self, frame: Frame) {
        if let Some(animation) = &mut self.state_animation {
            animation.update(frame, &mut self.rect);
        }
        if let Some(animation) = &mut self.code_animation {
            animation.begin_a_frame(frame.seconds);
            animation.after_the_updates(frame, &mut self.rect);
        }
    }

    pub fn end_of_frame(&mut self, frame: Frame) {
        if let Some(animation) = &mut self.code_animation {
            animation.end_of_frame(frame, &mut self.rect);
        }
        if let Some(animation) = &mut self.state_animation {
            animation.end_of_frame(frame, &mut self.rect);
        }
    }
}

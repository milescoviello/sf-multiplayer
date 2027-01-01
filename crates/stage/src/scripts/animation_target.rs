use sf_maps::{AnimationType, Call};
use sf_physics::math::Vec3;

use crate::moment::Moment;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    LocalPosition,
    LocalScale,
    AnchoredPosition,
    SizeDelta,
}

pub trait AnimationTarget {
    fn has_rect_transform(&self) -> bool;
    fn get(&self, property: Property) -> Vec3;
    fn set(&mut self, property: Property, to: Vec3);
    fn set_active(&mut self, on: bool);
    fn invoke(&mut self, event: &[Call]);
}

impl AnimationTarget for Moment<'_> {
    fn has_rect_transform(&self) -> bool {
        false
    }

    fn get(&self, property: Property) -> Vec3 {
        let own = self.local();
        match property {
            Property::LocalPosition | Property::AnchoredPosition => own.position,
            Property::LocalScale | Property::SizeDelta => own.scale,
        }
    }

    fn set(&mut self, property: Property, to: Vec3) {
        let mut own = self.local();
        match property {
            Property::LocalPosition | Property::AnchoredPosition => own.position = to,
            Property::LocalScale | Property::SizeDelta => own.scale = to,
        }
        self.write(own);
    }

    fn set_active(&mut self, on: bool) {
        self.set_active(self.node, on);
    }

    fn invoke(&mut self, event: &[Call]) {
        self.asked.extend(event.iter().cloned());
    }
}

pub fn set_axes(target: &mut impl AnimationTarget, property: Property, uses: [bool; 3], to: impl Fn(usize) -> f32) {
    let now = target.get(property);
    let has_two = matches!(property, Property::AnchoredPosition | Property::SizeDelta);
    let axis = |at: usize, now: f32| if uses[at] && !(has_two && at == 2) { to(at) } else { now };
    target.set(property, Vec3 { x: axis(0, now.x), y: axis(1, now.y), z: axis(2, now.z) });
}

pub fn animated_by(value: f32, base: Vec3, animation_type: AnimationType) -> impl Fn(usize) -> f32 {
    let base = base.to_array();
    move |axis| match animation_type {
        AnimationType::Position => value + base[axis],
        AnimationType::Scale => value * base[axis],
    }
}

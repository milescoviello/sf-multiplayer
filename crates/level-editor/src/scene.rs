use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3};
use sf_runtime::single_with_decimals;

use crate::spike_rotate_from_normal::SpikeRotateFromNormal;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Thing(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Component(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Script,
    Joint,
    ConstantForce,
    Rigidbody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marked {
    WeaponPickUp,
    RemoveOnLevelChange,
    MapInfo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxCollider {
    pub center: Vec3,
    pub size: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropSpecialBehaviour {
    Spike(SpikeRotateFromNormal),
    EditorCollider,
}

impl PropSpecialBehaviour {
    pub fn begin(&mut self) {
        if let Self::Spike(own) = self {
            own.begin();
        }
    }

    pub fn exit(self, thing: Thing, scene: &mut impl Scene) {
        if let Self::Spike(_) = self {
            SpikeRotateFromNormal::exit(thing, scene);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub distance: f32,
    pub root_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

pub trait Scene {
    fn create(&mut self, name: &str) -> Thing;
    fn create_cube(&mut self) -> Thing;
    fn copy(&mut self, of: Thing) -> Thing;
    fn copy_at(&mut self, of: Thing, position: Vec3, rotation: Quat) -> Thing;
    fn copy_under(&mut self, of: Thing, parent: Thing) -> Thing;
    fn destroy(&mut self, thing: Thing);

    fn name(&self, thing: Thing) -> String;
    fn set_name(&mut self, thing: Thing, name: &str);
    fn position(&self, thing: Thing) -> Vec3;
    fn set_position(&mut self, thing: Thing, position: Vec3);
    fn set_local_position(&mut self, thing: Thing, position: Vec3);
    fn rotation(&self, thing: Thing) -> Quat;
    fn set_rotation(&mut self, thing: Thing, rotation: Quat);
    fn local_scale(&self, thing: Thing) -> Vec3;
    fn set_local_scale(&mut self, thing: Thing, scale: Vec3);
    fn lossy_scale(&self, thing: Thing) -> Vec3;
    fn set_parent(&mut self, thing: Thing, parent: Thing);
    fn set_active(&mut self, thing: Thing, on: bool);
    fn is_active_in_hierarchy(&self, thing: Thing) -> bool;
    fn has_a_renderer(&self, thing: Thing) -> bool;
    fn set_material(&mut self, thing: Thing, material: Option<&str>);

    fn collider(&self, thing: Thing) -> Option<BoxCollider>;
    fn set_collider(&mut self, thing: Thing, collider: Option<BoxCollider>);
    fn is_a_network_object(&self, thing: Thing) -> bool;
    fn enabled_after_a_frame(&self, thing: Thing) -> Option<Thing>;
    fn special_behaviour(&mut self, thing: Thing) -> Option<&mut PropSpecialBehaviour>;
    fn destroy_the_special_behaviour(&mut self, thing: Thing);
    fn active_components_below(&self, thing: Thing, kind: Kind) -> Vec<Component>;
    fn is_a_special_behaviour(&self, component: Component) -> bool;
    fn destroy_a_component(&mut self, component: Component);
    fn all_marked(&self, mark: Marked) -> Vec<Thing>;

    fn weapon(&self, index: i32) -> Option<Thing>;
    fn ray_hits(&self, from: Vec3, along: Vec3) -> Option<Hit>;
    fn screen_to_viewport_point(&self, at: Vec3) -> Vec3;
    fn backgrounds(&self) -> Vec<(Thing, Vec3)>;
    fn set_time_scale(&mut self, scale: f32);
    fn random(&mut self) -> &mut UnityRandom;
    fn ticks_now(&self) -> i64;
    fn log(&mut self, level: Level, text: String);

    fn info(&mut self, text: impl Into<String>)
    where
        Self: Sized,
    {
        self.log(Level::Info, text.into());
    }

    fn degrees(&self, thing: Thing) -> Vec3 {
        sf_physics::unity::euler_degrees(self.rotation(thing))
    }
}

pub fn yes_or_no(own: bool) -> &'static str {
    if own { "True" } else { "False" }
}

pub fn in_words(own: Vec3) -> String {
    let [x, y, z] = own.to_array().map(|part| single_with_decimals(part, 1));
    format!("({x}, {y}, {z})")
}

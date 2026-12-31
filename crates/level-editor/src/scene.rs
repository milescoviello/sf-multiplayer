use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::turn_turn;
use sf_physics::unity::{euler_degrees, from_euler_degrees};
use sf_runtime::single_with_decimals;

use crate::editor_system_ui::BackToTheGame;
use crate::spike_rotate_from_normal::SpikeRotateFromNormal;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Thing(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Component(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Script,
    Collider,
    Renderer,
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
    FlipAroundYInsteadOfX,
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConfigurableJoint {
    pub component: Component,
    pub thing: Thing,
    pub anchor: Vec3,
    pub axis: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub id: u32,
    pub size: [i32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub thing: Thing,
    pub point: Vec3,
    pub distance: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub center: Vec3,
    pub extents: Vec3,
}

impl Bounds {
    pub const NOTHING: Self = Self { center: Vec3::ZERO, extents: Vec3::ZERO };

    pub fn size(&self) -> Vec3 {
        self.extents * 2.0
    }

    pub fn encapsulate(&mut self, other: &Self) {
        for point in [other.center - other.extents, other.center + other.extents] {
            let both = |pick: fn(f32, f32) -> f32, own: Vec3| {
                vec3(pick(own.x, point.x), pick(own.y, point.y), pick(own.z, point.z))
            };
            let low = both(f32::min, self.center - self.extents);
            let high = both(f32::max, self.center + self.extents);
            self.extents = (high - low) * 0.5;
            self.center = low + self.extents;
        }
    }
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
    fn copy_at_under(&mut self, of: Thing, position: Vec3, rotation: Quat, parent: Thing) -> Thing;
    fn destroy(&mut self, thing: Thing);

    fn exists(&self, thing: Thing) -> bool;
    fn root(&self, thing: Thing) -> Thing;
    fn children(&self, thing: Thing) -> Vec<Thing>;
    fn find_below(&self, thing: Thing, name: &str) -> Option<Thing>;
    fn name(&self, thing: Thing) -> String;
    fn set_name(&mut self, thing: Thing, name: &str);
    fn position(&self, thing: Thing) -> Vec3;
    fn set_position(&mut self, thing: Thing, position: Vec3);
    fn set_local_position(&mut self, thing: Thing, position: Vec3);
    fn rotation(&self, thing: Thing) -> Quat;
    fn set_rotation(&mut self, thing: Thing, rotation: Quat);
    fn local_rotation(&self, thing: Thing) -> Quat;
    fn set_local_rotation(&mut self, thing: Thing, rotation: Quat);
    fn local_scale(&self, thing: Thing) -> Vec3;
    fn set_local_scale(&mut self, thing: Thing, scale: Vec3);
    fn lossy_scale(&self, thing: Thing) -> Vec3;
    fn transform_direction(&self, thing: Thing, direction: Vec3) -> Vec3;
    fn set_parent(&mut self, thing: Thing, parent: Thing);
    fn set_parent_in_place(&mut self, thing: Thing, parent: Thing);
    fn set_active(&mut self, thing: Thing, on: bool);
    fn is_active_in_hierarchy(&self, thing: Thing) -> bool;
    fn has_a_renderer(&self, thing: Thing) -> bool;
    fn set_material(&mut self, thing: Thing, material: Option<&str>);

    fn collider(&self, thing: Thing) -> Option<BoxCollider>;
    fn set_collider(&mut self, thing: Thing, collider: Option<BoxCollider>);
    fn bounds(&self, thing: Thing) -> Option<Bounds>;
    fn bounds_of(&self, component: Component) -> Bounds;
    fn add_a_box_collider(&mut self, thing: Thing);
    fn is_a_network_object(&self, thing: Thing) -> bool;
    fn enabled_after_a_frame(&self, thing: Thing) -> Option<Thing>;
    fn special_behaviour(&mut self, thing: Thing) -> Option<&mut PropSpecialBehaviour>;
    fn destroy_the_special_behaviour(&mut self, thing: Thing);
    fn active_things_below(&self, thing: Thing) -> Vec<Thing>;
    fn active_components_below(&self, thing: Thing, kind: Kind) -> Vec<Component>;
    fn is_a_special_behaviour(&self, component: Component) -> bool;
    fn destroy_a_component(&mut self, component: Component);
    fn all_marked(&self, mark: Marked) -> Vec<Thing>;

    fn configurable_joints_below(&self, thing: Thing) -> Vec<ConfigurableJoint>;
    fn set_configurable_joint(&mut self, joint: Component, connected_anchor: Vec3, axis: Vec3);
    fn network_syncable_objects_below(&self, thing: Thing) -> Vec<Component>;
    fn fetch_network_syncable_object(&mut self, thing: Thing) -> Component;
    fn init_network_index(&mut self, component: Component, index: u16);
    fn init_ground_weapon_that_stays(&mut self, thing: Thing);
    fn add_map_info(&mut self, thing: Thing);
    fn add_spawn_point_to_the_map_info(&mut self, thing: Thing, point: Thing);
    fn take_local_control(&mut self, thing: Thing);

    fn weapon(&self, index: i32) -> Option<Thing>;
    fn is_animation_playing(&self, thing: Thing) -> bool;
    fn play_the_animation(&mut self, thing: Thing);
    fn set_looping(&mut self, thing: Thing, on: bool);

    fn raycast(&self, ray: Ray) -> Option<Hit>;
    fn raycast_all(&self, ray: Ray) -> Vec<Thing>;
    fn box_cast_all(&self, center: Vec3, half: Vec3, direction: Vec3) -> Vec<Thing>;
    fn screen_to_viewport_point(&self, at: Vec3) -> Vec3;
    fn screen_point_to_ray(&self, at: Vec3) -> Ray;
    fn world_to_screen_point(&self, at: Vec3) -> Vec3;
    fn screen_size(&self) -> [i32; 2];
    fn aspect_of(&self, camera: Thing) -> f32;
    fn set_orthographic_size(&mut self, camera: Thing, size: f32);
    fn view_of(&self, camera: Thing) -> [f32; 4];
    fn set_view_of(&mut self, camera: Thing, view: [f32; 4]);
    fn photograph(&mut self, camera: Thing) -> Picture;
    fn get_pixel_bilinear(&self, picture: Picture, u: f32, v: f32) -> [f32; 4];
    fn encode_to_png(&mut self, size: [i32; 2], pixels: &[[f32; 4]]) -> Vec<u8>;
    fn viewport_to_world_point(&self, at: Vec3) -> Vec3;
    fn backgrounds(&self) -> Vec<(Thing, Vec3)>;
    fn play_one_shot(&mut self, clip: Option<&str>);
    fn set_preference(&mut self, key: &str, value: i32);
    fn unscaled_time(&self) -> f32;
    fn pause_sounds(&mut self, paused: bool);
    fn go_back_to_the_game(&mut self, state: BackToTheGame);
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

    fn rotate(&mut self, thing: Thing, degrees: Vec3) {
        let turned = turn_turn(self.local_rotation(thing), from_euler_degrees(degrees.to_array()));
        self.set_local_rotation(thing, turned);
    }

    fn degrees(&self, thing: Thing) -> Vec3 {
        euler_degrees(self.rotation(thing))
    }
}

pub fn yes_or_no(own: bool) -> &'static str {
    if own { "True" } else { "False" }
}

pub fn in_words(own: Vec3) -> String {
    let [x, y, z] = own.to_array().map(|part| single_with_decimals(part, 1));
    format!("({x}, {y}, {z})")
}

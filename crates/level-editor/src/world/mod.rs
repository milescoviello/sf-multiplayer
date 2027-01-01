mod box_cast;
mod scene;
mod sight;

use std::collections::HashMap;
use std::rc::Rc;

use sf_maps::Joint;
use sf_maps::assets::{Asset, AssetPart, Assets, Placed};
use sf_physics::Form;
use sf_physics::casts::{self, Hit};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::{Local, Object, Outline, form, place_in_world};

use crate::editor_system_ui::BackToTheGame;
use crate::scene::{Bounds, BoxCollider, Component, Level, Picture, PropSpecialBehaviour, Thing};
use crate::spike_rotate_from_normal::SpikeRotateFromNormal;

pub use sight::Camera;

const ONE: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };
const ANY_DISTANCE: f32 = f32::MAX;

pub trait Outside {
    fn take_local_control(&mut self, thing: Thing);
    fn init_ground_weapon_that_stays(&mut self, thing: Thing);
    fn init_network_index(&mut self, thing: Thing, index: u16);
    fn photograph(&mut self, camera: Thing) -> Picture;
    fn get_pixel_bilinear(&self, picture: Picture, u: f32, v: f32) -> [f32; 4];
    fn encode_to_png(&mut self, size: [i32; 2], pixels: &[[f32; 4]]) -> Vec<u8>;
    fn play_one_shot(&mut self, clip: Option<&str>);
    fn set_preference(&mut self, key: &str, value: i32);
    fn unscaled_time(&self) -> f32;
    fn pause_sounds(&mut self, paused: bool);
    fn go_back_to_the_game(&mut self, state: BackToTheGame);
    fn set_time_scale(&mut self, scale: f32);
    fn ticks_now(&self) -> i64;
    fn log(&mut self, level: Level, text: String);
}

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Box(BoxCollider),
    Other { center: Vec3, outline: Outline },
    Mesh,
}

#[derive(Clone, Debug)]
enum PartKind {
    Script(Rc<str>),
    Collider { shape: Shape, is_enabled: bool },
    MeshRenderer(Bounds),
    OtherRenderer,
    ConfigurableJoint(Box<Joint>),
    OtherJoint,
    ConstantForce,
    Rigidbody,
    MapInfo(Vec<Thing>),
    NetworkSyncableObject,
}

#[derive(Clone, Debug)]
struct Part {
    of: Thing,
    kind: PartKind,
    is_gone: bool,
}

#[derive(Clone, Debug)]
struct Own {
    name: String,
    made_from: Option<usize>,
    above: Option<Thing>,
    below: Vec<Thing>,
    is_on: bool,
    is_gone: bool,
    is_an_asset: bool,
    local: Local,
    parts: Vec<Component>,
    enables_after_a_frame: Option<Thing>,
    behaviour: Option<PropSpecialBehaviour>,
    material: Option<String>,
    start_scale: Option<Vec3>,
    animation: Animation,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Animation {
    pub is_playing: bool,
    pub is_looping: bool,
}

pub struct World<O> {
    things: Vec<Own>,
    parts: Vec<Part>,
    doomed: Vec<Thing>,
    doomed_parts: Vec<Component>,
    weapons: HashMap<i32, Thing>,
    cube: Thing,
    cameras: HashMap<Thing, Camera>,
    main_camera: Option<Thing>,
    pub screen: [i32; 2],
    pub random: sf_maps::UnityRandom,
    pub outside: O,
}

pub fn ticks_of_the_clock() -> i64 {
    const TICKS_BEFORE_1970: i64 = 621_355_968_000_000_000;
    const NANOSECONDS_A_TICK: u128 = 100;
    let since_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    TICKS_BEFORE_1970 + (since_1970.as_nanos() / NANOSECONDS_A_TICK) as i64
}

fn local(position: [f32; 3], [x, y, z, w]: [f32; 4], scale: [f32; 3]) -> Local {
    Local { position: Vec3::from_array(position), rotation: Quat { x, y, z, w }, scale: Vec3::from_array(scale) }
}

fn shape(collider: &sf_maps::Shape) -> Shape {
    let vector = Vec3::from_array;
    match collider {
        sf_maps::Shape::Box { center, size } => {
            Shape::Box(BoxCollider { center: vector(*center), size: vector(*size) })
        }
        sf_maps::Shape::Sphere { center, radius } => {
            Shape::Other { center: vector(*center), outline: Outline::Sphere { radius: *radius } }
        }
        sf_maps::Shape::Capsule { center, radius, height, axis } => {
            let outline = Outline::Capsule { radius: *radius, height: *height, direction: usize::from(*axis) };
            Shape::Other { center: vector(*center), outline }
        }
        sf_maps::Shape::Mesh { .. } => Shape::Mesh,
    }
}

fn part_of_an_asset(part: &AssetPart) -> PartKind {
    match part {
        AssetPart::Script { name, .. } if &**name == "NetworkSyncableObject" => PartKind::NetworkSyncableObject,
        AssetPart::Script { name, .. } => PartKind::Script(name.clone()),
        AssetPart::Collider(own) => PartKind::Collider { shape: shape(&own.shape), is_enabled: own.enabled },
        AssetPart::MeshRenderer { middle, half } => {
            PartKind::MeshRenderer(Bounds { center: Vec3::from_array(*middle), extents: Vec3::from_array(*half) })
        }
        AssetPart::OtherRenderer => PartKind::OtherRenderer,
        AssetPart::ConfigurableJoint(joint) => PartKind::ConfigurableJoint(joint.clone()),
        AssetPart::OtherJoint => PartKind::OtherJoint,
        AssetPart::ConstantForce => PartKind::ConstantForce,
        AssetPart::Body => PartKind::Rigidbody,
    }
}

fn special_behaviour(script: &str) -> Option<PropSpecialBehaviour> {
    match script {
        "SpikeRotateFromNormal" => Some(PropSpecialBehaviour::Spike(SpikeRotateFromNormal::default())),
        "EditorCollider" => Some(PropSpecialBehaviour::EditorCollider),
        "ProprFlipAroundYIndeadOfX" => Some(PropSpecialBehaviour::FlipAroundYInsteadOfX),
        _ => None,
    }
}

impl Own {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            made_from: None,
            above: None,
            below: vec![],
            is_on: true,
            is_gone: false,
            is_an_asset: false,
            local: Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: ONE },
            parts: vec![],
            enables_after_a_frame: None,
            behaviour: None,
            material: None,
            start_scale: None,
            animation: Animation::default(),
        }
    }

    fn of_an_asset(index: usize, asset: &Asset) -> Self {
        let thing = |index: &usize| Thing(*index as u32);
        let scripts = || {
            asset.parts.iter().filter_map(|part| match part {
                AssetPart::Script { name, enables } => Some((&**name, enables)),
                _ => None,
            })
        };
        Self {
            made_from: Some(index),
            below: asset.children.iter().map(thing).collect(),
            is_on: asset.is_active,
            is_an_asset: true,
            local: local(asset.position, asset.rotation, asset.scale),
            enables_after_a_frame: scripts().find_map(|(_, enables)| enables.as_ref().map(thing)),
            behaviour: scripts().find_map(|(name, _)| special_behaviour(name)),
            ..Self::new(&asset.name)
        }
    }
}

impl<O: Outside> World<O> {
    pub fn new(assets: &Assets, outside: O) -> Self {
        let things = assets.things.iter().enumerate().map(|(index, asset)| Own::of_an_asset(index, asset)).collect();
        let mut world = Self {
            things,
            parts: vec![],
            doomed: vec![],
            doomed_parts: vec![],
            weapons: assets.weapons.iter().map(|own| (own.index, Thing(own.thing as u32))).collect(),
            cube: Thing(assets.cube as u32),
            cameras: HashMap::new(),
            main_camera: None,
            screen: [0; 2],
            random: sf_maps::UnityRandom::new(0),
            outside,
        };
        for (index, asset) in assets.things.iter().enumerate() {
            let own = Thing(index as u32);
            asset.children.iter().for_each(|child| world.things[*child].above = Some(own));
            asset.parts.iter().for_each(|part| world.add(own, part_of_an_asset(part)));
        }
        world
    }

    fn own(&self, thing: Thing) -> &Own {
        &self.things[thing.0 as usize]
    }

    fn own_mut(&mut self, thing: Thing) -> &mut Own {
        &mut self.things[thing.0 as usize]
    }

    fn part(&self, part: Component) -> &Part {
        &self.parts[part.0 as usize]
    }

    fn add(&mut self, of: Thing, kind: PartKind) {
        let part = Component(self.parts.len() as u32);
        self.parts.push(Part { of, kind, is_gone: false });
        self.own_mut(of).parts.push(part);
    }

    fn put(&mut self, own: Own) -> Thing {
        self.things.push(own);
        Thing(self.things.len() as u32 - 1)
    }

    fn parts_of(&self, thing: Thing) -> impl Iterator<Item = (Component, &Part)> {
        let parts = self.own(thing).parts.iter().map(|part| (*part, self.part(*part)));
        parts.filter(|(_, part)| !part.is_gone)
    }

    fn find_part(&self, thing: Thing, is_it: impl Fn(&PartKind) -> bool) -> Option<Component> {
        self.parts_of(thing).find(|(_, part)| is_it(&part.kind)).map(|(own, _)| own)
    }

    fn box_of(&self, thing: Thing) -> Option<(Component, BoxCollider)> {
        self.parts_of(thing).find_map(|(own, part)| match &part.kind {
            PartKind::Collider { shape: Shape::Box(own_box), .. } => Some((own, *own_box)),
            _ => None,
        })
    }

    pub fn object(&self, thing: Thing) -> Object {
        let chain = std::iter::successors(Some(thing), |own| self.own(*own).above);
        let mut steps = chain.map(|own| self.own(own).local);
        let own = steps.next().unwrap_or_else(|| unreachable!("a chain starts with its own thing"));
        Object::new(own, steps)
    }

    fn object_above(&self, thing: Thing) -> Object {
        self.own(thing).above.map_or_else(Object::world, |above| self.object(above))
    }

    fn all_below(&self, thing: Thing) -> Vec<Thing> {
        let mut found = vec![thing];
        for below in &self.own(thing).below {
            found.extend(self.all_below(*below));
        }
        found
    }

    fn twin(&mut self, of: Thing, above: Option<Thing>, twins: &mut HashMap<Thing, Thing>) -> Thing {
        let source = self.own(of).clone();
        let kinds: Vec<_> = self.parts_of(of).map(|(_, part)| part.kind.clone()).collect();
        let made = self.put(Own { above, below: vec![], parts: vec![], is_an_asset: false, ..source.clone() });
        for kind in kinds {
            self.add(made, kind);
        }
        twins.insert(of, made);
        for below in source.below {
            let twin = self.twin(below, Some(made), twins);
            self.own_mut(made).below.push(twin);
        }
        made
    }

    fn copy_with_its_place(&mut self, of: Thing) -> Thing {
        let mut twins = HashMap::new();
        let made = self.twin(of, None, &mut twins);
        for twin in twins.values() {
            let own = self.own_mut(*twin);
            own.enables_after_a_frame = own.enables_after_a_frame.map(|own| twins.get(&own).copied().unwrap_or(own));
        }
        self.own_mut(made).name += "(Clone)";
        made
    }

    fn leave_the_parent(&mut self, thing: Thing) {
        if let Some(above) = self.own_mut(thing).above.take() {
            self.own_mut(above).below.retain(|below| *below != thing);
        }
    }

    fn hang(&mut self, thing: Thing, parent: Thing) {
        self.leave_the_parent(thing);
        self.own_mut(thing).above = Some(parent);
        self.own_mut(parent).below.push(thing);
    }

    fn is_in_the_scene(&self, thing: Thing) -> bool {
        let chain = std::iter::successors(Some(thing), |own| self.own(*own).above);
        chain.into_iter().all(|own| {
            let own = self.own(own);
            own.is_on && !own.is_gone && !own.is_an_asset
        })
    }

    fn colliders(&self) -> impl Iterator<Item = (Thing, Form, sf_physics::math::Transform)> {
        let there = self.parts.iter().filter(|part| !part.is_gone && self.is_in_the_scene(part.of));
        there.filter_map(|part| {
            let PartKind::Collider { shape, is_enabled: true } = &part.kind else { return None };
            let (center, outline) = match shape {
                Shape::Box(BoxCollider { center, size }) => (*center, Outline::Box { size: *size }),
                Shape::Other { center, outline } => (*center, *outline),
                Shape::Mesh => return None,
            };
            let object = self.object(part.of);
            Some((part.of, form(&object, outline), place_in_world(&object, center, outline)))
        })
    }

    fn met_by_a_ray(&self, from: Vec3, toward: Vec3) -> Vec<(Thing, Hit)> {
        let along = casts::direction(toward);
        let met = self.colliders().filter_map(|(thing, form, place)| {
            casts::ray(&form, &place, from, along, ANY_DISTANCE).map(|hit| (thing, hit))
        });
        met.collect()
    }

    fn box_in_the_world(&self, of: Thing, BoxCollider { center, size }: BoxCollider) -> Bounds {
        self.bounds_in_the_world(of, Bounds { center, extents: size.map(f32::abs) * 0.5 })
    }

    fn bounds_in_the_world(&self, of: Thing, Bounds { center, extents }: Bounds) -> Bounds {
        let object = self.object(of);
        let (sides, _) = object.matrix_of_looks();
        let [x, y, z] = sides.columns;
        let reach =
            |pick: fn(Vec3) -> f32| pick(x).abs() * extents.x + pick(y).abs() * extents.y + pick(z).abs() * extents.z;
        Bounds {
            center: object.middle_of_looks(center),
            extents: vec3(reach(|side| side.x), reach(|side| side.y), reach(|side| side.z)),
        }
    }

    pub fn animation(&self, thing: Thing) -> Animation {
        self.own(thing).animation
    }

    pub fn end_the_frame(&mut self) {
        for thing in std::mem::take(&mut self.doomed) {
            self.leave_the_parent(thing);
            self.all_below(thing).into_iter().for_each(|below| self.own_mut(below).is_gone = true);
        }
        for part in std::mem::take(&mut self.doomed_parts) {
            self.parts[part.0 as usize].is_gone = true;
            let Part { of, kind, .. } = self.part(part).clone();
            if matches!(&kind, PartKind::Script(name) if special_behaviour(name).is_some()) {
                self.own_mut(of).behaviour = None;
            }
        }
    }

    pub fn spawn_points(&self, map: Thing) -> Vec<[f32; 3]> {
        let points = self.parts_of(map).find_map(|(_, part)| match &part.kind {
            PartKind::MapInfo(points) => Some(points),
            _ => None,
        });
        points.into_iter().flatten().map(|point| self.object(*point).place().position.to_array()).collect()
    }

    pub fn placed_below(&self, root: Thing) -> Vec<Placed> {
        let things = self.all_below(root);
        let numbers: HashMap<Thing, usize> = things.iter().enumerate().map(|(own, thing)| (*thing, own)).collect();
        let placed = things.iter().map(|thing| {
            let own = self.own(*thing);
            let Quat { x, y, z, w } = own.local.rotation;
            Placed {
                of: own.made_from,
                name: own.name.clone(),
                parent: own.above.and_then(|above| numbers.get(&above).copied()),
                is_active: own.is_on,
                position: own.local.position.to_array(),
                rotation: [x, y, z, w],
                scale: own.local.scale.to_array(),
                material: own.material.clone(),
            }
        });
        placed.collect()
    }
}

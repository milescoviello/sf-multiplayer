use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::{fs, io};

use sf_incontrol::KeyCode;
use sf_level_editor::editor_system_ui::BackToTheGame;
use sf_level_editor::input::Input;
use sf_level_editor::scene::{
    Bounds, BoxCollider, Component, ConfigurableJoint, Hit, Kind, Level, Marked, Picture, PropSpecialBehaviour, Ray,
    Scene, Thing,
};
use sf_level_editor::screenshot_handler::scale_texture;
use sf_level_editor::spike_rotate_from_normal::SpikeRotateFromNormal;
use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::turn_turn;
use sf_physics::unity::{from_euler_degrees, stored_rotation, turned_back};

use crate::answers::{Answers, yes};
use crate::dice::Dice;

const ONE: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

pub fn share(dice: &mut Dice, most: f32) -> f32 {
    (f64::from(dice.roll(1000)) * f64::from(most) / 1000.0) as f32
}

pub fn less(from: f32, by: f64) -> f32 {
    (f64::from(from) - by) as f32
}

pub fn somewhere(dice: &mut Dice) -> Vec3 {
    let x = less(share(dice, 3.0), 1.0);
    let y = less(share(dice, 30.0), 15.0);
    vec3(x, y, less(share(dice, 40.0), 20.0))
}

pub fn turned(across: f32, around: f32) -> Quat {
    from_euler_degrees([across, around, 0.0])
}

pub fn bits(numbers: impl IntoIterator<Item = f32>) -> String {
    let words =
        numbers.into_iter().map(|own| if own.is_nan() { "NaN".into() } else { format!("{:08x}", own.to_bits()) });
    words.collect::<Vec<_>>().join(",")
}

struct Part {
    kind: &'static str,
    name: String,
    of: Thing,
    collider: BoxCollider,
    paint: Option<String>,
    is_gone: bool,
    joint: Option<Joint>,
    network_index: Option<u16>,
    spawn_points: Vec<Thing>,
}

struct Own {
    name: String,
    above: Option<Thing>,
    below: Vec<Thing>,
    is_on: bool,
    is_gone: bool,
    is_shelved: bool,
    local: Vec3,
    turned: Quat,
    scale: Vec3,
    parts: Vec<Component>,
    waits: Option<Thing>,
    behaviour: Option<PropSpecialBehaviour>,
    animation: Animation,
}

#[derive(Clone, Copy, Default)]
pub struct Animation {
    pub is_playing: bool,
    pub is_looping: bool,
}

#[derive(Clone, Default)]
pub struct Said(Rc<RefCell<Vec<String>>>);

impl Said {
    pub fn push(&self, words: String) {
        self.0.borrow_mut().push(words);
    }

    pub fn tell(&self, answers: &mut Answers) {
        self.0.borrow_mut().drain(..).for_each(|words| answers.say(words));
    }
}

#[derive(Clone, Copy)]
struct Joint {
    anchor: Vec3,
    axis: Vec3,
    connected_anchor: Vec3,
}

pub struct Stage {
    things: Vec<Own>,
    parts: Vec<Part>,
    doomed: Vec<Thing>,
    doomed_parts: Vec<Component>,
    random: UnityRandom,
    pub said: Said,
    pub weapons: Vec<Thing>,
    pub time_scale: f32,
    pub start_scales: Vec<(Thing, Vec3)>,
    pub rays: RefCell<Option<VecDeque<Option<Hit>>>>,
    pub looked: RefCell<Vec<String>>,
    pub tall: f32,
    pub view: [f32; 4],
    pub unscaled_time: f32,
    pub preferences: Vec<(String, i32)>,
    pub folder: String,
    pub other_words: Vec<[String; 2]>,
    pub photo: Photo,
    pub has_left: bool,
}

#[derive(Default)]
pub struct Photo {
    pub size: [i32; 2],
    pub looks_at: RefCell<Vec<[f32; 2]>>,
    pub encoded: Option<([i32; 2], Vec<[f32; 4]>)>,
}

impl Stage {
    pub fn new(seed: i32) -> Self {
        Self {
            things: vec![],
            parts: vec![],
            doomed: vec![],
            doomed_parts: vec![],
            random: UnityRandom::new(seed),
            said: Said::default(),
            weapons: vec![],
            time_scale: 0.5,
            start_scales: vec![],
            rays: RefCell::default(),
            looked: RefCell::default(),
            tall: 0.0,
            view: [0.0, 0.0, 1.0, 1.0],
            unscaled_time: 0.0,
            preferences: vec![],
            folder: String::new(),
            other_words: vec![],
            photo: Photo::default(),
            has_left: false,
        }
    }

    pub fn start(dice: &mut Dice) -> Self {
        Self::new(dice.roll(1_000_000) as i32)
    }

    pub fn tell(&mut self, answers: &mut Answers) {
        self.said.tell(answers);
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

    pub fn with(&mut self, name: &str, kinds: &[&'static str]) -> Thing {
        let thing = self.create(name);
        for kind in kinds {
            self.add(thing, kind);
        }
        thing
    }

    pub fn inside(&mut self, parent: Thing, name: &str, kinds: &[&'static str]) -> Thing {
        let thing = self.with(name, kinds);
        self.set_parent(thing, parent);
        thing
    }

    fn add(&mut self, thing: Thing, kind: &'static str) {
        let part = Component(self.parts.len() as u32);
        let name = self.own(thing).name.clone();
        let collider = BoxCollider { center: Vec3::ZERO, size: ONE };
        self.parts.push(Part {
            kind,
            name,
            of: thing,
            collider,
            paint: None,
            is_gone: false,
            joint: None,
            network_index: None,
            spawn_points: vec![],
        });
        self.own_mut(thing).parts.push(part);
        match kind {
            "ConfigurableJoint" => {
                let joint =
                    Joint { anchor: vec3(0.5, 0.25, -1.0), axis: vec3(1.0, 0.0, 0.0), connected_anchor: Vec3::ZERO };
                self.parts[part.0 as usize].joint = Some(joint);
            }
            "SpikeRotateFromNormal" => {
                self.own_mut(thing).behaviour = Some(PropSpecialBehaviour::Spike(SpikeRotateFromNormal::default()));
            }
            "EditorCollider" => self.own_mut(thing).behaviour = Some(PropSpecialBehaviour::EditorCollider),
            "ProprFlipAroundYIndeadOfX" => {
                self.own_mut(thing).behaviour = Some(PropSpecialBehaviour::FlipAroundYInsteadOfX);
            }
            _ => {}
        }
    }

    pub fn shelve(&mut self, thing: Thing) {
        self.own_mut(thing).is_shelved = true;
    }

    pub fn wait_for(&mut self, thing: Thing, waits: Thing) {
        self.own_mut(thing).waits = Some(waits);
    }

    pub fn is_on(&self, thing: Thing) -> bool {
        self.own(thing).is_on
    }

    pub fn animation(&mut self, thing: Thing) -> &mut Animation {
        &mut self.own_mut(thing).animation
    }

    fn box_of(&self, part: &Part) -> Bounds {
        let (scale, at) = (self.lossy_scale(part.of), self.position(part.of));
        let scaled = |own: Vec3| vec3(own.x * scale.x, own.y * scale.y, own.z * scale.z);
        Bounds { center: scaled(part.collider.center) + at, extents: scaled(part.collider.size).map(f32::abs) * 0.5 }
    }

    fn met(&self, middle: Vec3, half: Vec3) -> Vec<&Part> {
        let meets = |a: f32, reach_of_a: f32, b: f32, reach_of_b: f32| (a - b).abs() <= reach_of_a + reach_of_b;
        let is_there = |part: &&Part| {
            let own = self.own(part.of);
            let is_a_box = part.kind == "BoxCollider" && !part.is_gone;
            is_a_box && !own.is_gone && !own.is_shelved && self.is_active_in_hierarchy(part.of)
        };
        let boxes = self.parts.iter().rev().filter(is_there);
        let is_met = |part: &&Part| {
            let Bounds { center, extents } = self.box_of(part);
            meets(middle.y, half.y, center.y, extents.y) && meets(middle.z, half.z, center.z, extents.z)
        };
        boxes.filter(is_met).collect()
    }

    pub fn on_the_other_disk(&self, text: &str) -> String {
        let text = self.other_words.iter().fold(text.to_owned(), |text, [ours, theirs]| text.replace(ours, theirs));
        if self.folder.is_empty() { text } else { text.replace(&self.folder, "C:/sf-workshop") }
    }

    pub fn roots(&self) -> Vec<Thing> {
        let all = (0..self.things.len() as u32).map(Thing);
        all.filter(|thing| matches!(self.own(*thing), Own { above: None, is_gone: false, is_shelved: false, .. }))
            .collect()
    }

    fn all_below(&self, thing: Thing) -> Vec<Thing> {
        let below = self.own(thing).below.iter().flat_map(|below| self.all_below(*below));
        [thing].into_iter().chain(below).collect()
    }

    fn twin(&mut self, of: Thing, above: Option<Thing>, twins: &mut Vec<(Thing, Thing)>) -> Thing {
        let own = self.own(of);
        let (local, turned, scale, is_on) = (own.local, own.turned, own.scale, own.is_on);
        let (name, below) = (own.name.clone(), own.below.clone());
        let kinds: Vec<_> = own.parts.iter().map(|part| self.part(*part).kind).collect();
        let made = self.with(&name, &kinds);
        let local = if above.is_none() { self.position(of) } else { local };
        let own = self.own_mut(made);
        (own.local, own.turned, own.scale, own.is_on, own.above) = (local, turned, scale, is_on, above);
        if let Some(above) = above {
            self.own_mut(above).below.push(made);
        }
        twins.push((of, made));
        for below in below {
            self.twin(below, Some(made), twins);
        }
        made
    }

    pub fn end_the_frame(&mut self) {
        for thing in std::mem::take(&mut self.doomed) {
            if self.own(thing).is_gone {
                continue;
            }
            if let Some(above) = self.own(thing).above {
                self.own_mut(above).below.retain(|below| *below != thing);
            }
            for below in self.all_below(thing) {
                self.own_mut(below).is_gone = true;
            }
        }
        for part in std::mem::take(&mut self.doomed_parts) {
            self.parts[part.0 as usize].is_gone = true;
            if self.is_a_special_behaviour(part) {
                let of = self.part(part).of;
                self.own_mut(of).behaviour = None;
            }
        }
    }

    pub fn tell_the_scene(&mut self, answers: &mut Answers) {
        self.tell(answers);
        for root in self.roots() {
            self.tell_one(root, "", answers);
        }
    }

    fn tell_one(&self, thing: Thing, before: &str, answers: &mut Answers) {
        let own = self.own(thing);
        let parts =
            own.parts.iter().map(|part| self.part(*part)).filter(|part| !part.is_gone).map(|part| self.named(part));
        let [local, scale] = [own.local, own.scale].map(|own| bits(own.to_array()));
        let Quat { x, y, z, w } = own.turned;
        let parts = parts.collect::<Vec<_>>().join(" ");
        let on = yes(own.is_on);
        let name = self.other_words.iter().fold(own.name.clone(), |name, [ours, theirs]| name.replace(ours, theirs));
        answers.say(format_args!("{before}{name} {on} {local} {} {scale} {parts}", bits([x, y, z, w])));
        for below in &own.below {
            self.tell_one(*below, &format!("{before}> "), answers);
        }
    }

    fn named(&self, part: &Part) -> String {
        let vectors = |own: [Vec3; 2]| format!(" {}", own.map(|own| bits(own.to_array())).join(" "));
        let words = match (part.kind, &part.paint, &part.joint) {
            ("BoxCollider", ..) => vectors([part.collider.center, part.collider.size]),
            (_, Some(paint), _) => format!(" {paint}"),
            (_, _, Some(joint)) => vectors([joint.axis, joint.connected_anchor]),
            _ if !part.spawn_points.is_empty() => {
                let names = part.spawn_points.iter().map(|point| self.own(*point).name.clone());
                format!(
                    " {}",
                    names.chain((part.spawn_points.len()..4).map(|_| "nothing".into())).collect::<Vec<_>>().join(" ")
                )
            }
            _ => String::new(),
        };
        format!("{}{words}", part.kind)
    }

    fn part_of(&self, thing: Thing, kind: &str) -> Option<Component> {
        let has = |part: &Component| self.part(*part).kind == kind && !self.part(*part).is_gone;
        self.own(thing).parts.iter().copied().find(has)
    }
}

impl Scene for Stage {
    fn create(&mut self, name: &str) -> Thing {
        self.things.push(Own {
            name: name.to_owned(),
            above: None,
            below: vec![],
            is_on: true,
            is_gone: false,
            is_shelved: false,
            local: Vec3::ZERO,
            turned: Quat::IDENTITY,
            scale: ONE,
            parts: vec![],
            waits: None,
            behaviour: None,
            animation: Animation::default(),
        });
        Thing(self.things.len() as u32 - 1)
    }

    fn create_cube(&mut self) -> Thing {
        self.with("Cube", &["MeshFilter", "BoxCollider", "MeshRenderer"])
    }

    fn copy(&mut self, of: Thing) -> Thing {
        let mut twins = vec![];
        let made = self.twin(of, None, &mut twins);
        for (from, to) in &twins {
            let waits = self.own(*from).waits;
            self.own_mut(*to).waits =
                waits.map(|waits| twins.iter().find(|twin| twin.0 == waits).map_or(waits, |twin| twin.1));
        }
        self.own_mut(made).name += "(Clone)";
        made
    }

    fn copy_at(&mut self, of: Thing, position: Vec3, rotation: Quat) -> Thing {
        let made = self.copy(of);
        self.own_mut(made).local = position;
        self.own_mut(made).turned = rotation;
        made
    }

    fn copy_under(&mut self, of: Thing, parent: Thing) -> Thing {
        let made = self.copy(of);
        self.own_mut(made).above = Some(parent);
        self.own_mut(parent).below.push(made);
        made
    }

    fn copy_at_under(&mut self, of: Thing, position: Vec3, rotation: Quat, parent: Thing) -> Thing {
        let made = self.copy_at(of, position, rotation);
        self.set_parent(made, parent);
        made
    }

    fn children(&self, thing: Thing) -> Vec<Thing> {
        self.own(thing).below.clone()
    }

    fn destroy(&mut self, thing: Thing) {
        self.said.push(format!("destroys {}", self.own(thing).name));
        self.doomed.push(thing);
    }

    fn exists(&self, thing: Thing) -> bool {
        !self.own(thing).is_gone
    }

    fn root(&self, thing: Thing) -> Thing {
        self.own(thing).above.map_or(thing, |above| self.root(above))
    }

    fn find_below(&self, thing: Thing, name: &str) -> Option<Thing> {
        self.own(thing).below.iter().copied().find(|below| self.own(*below).name == name)
    }

    fn name(&self, thing: Thing) -> String {
        self.own(thing).name.clone()
    }

    fn set_name(&mut self, thing: Thing, name: &str) {
        name.clone_into(&mut self.own_mut(thing).name);
    }

    fn position(&self, thing: Thing) -> Vec3 {
        let own = self.own(thing);
        own.above.map_or(own.local, |above| self.position(above) + own.local)
    }

    fn set_position(&mut self, thing: Thing, position: Vec3) {
        let above = self.own(thing).above.map(|above| self.position(above));
        self.own_mut(thing).local = above.map_or(position, |above| position - above);
    }

    fn set_local_position(&mut self, thing: Thing, position: Vec3) {
        self.own_mut(thing).local = position;
    }

    fn rotation(&self, thing: Thing) -> Quat {
        let own = self.own(thing);
        own.above.map_or(own.turned, |above| turn_turn(self.rotation(above), own.turned))
    }

    fn set_rotation(&mut self, thing: Thing, rotation: Quat) {
        self.own_mut(thing).turned = stored_rotation(rotation);
    }

    fn local_rotation(&self, thing: Thing) -> Quat {
        self.own(thing).turned
    }

    fn set_local_rotation(&mut self, thing: Thing, rotation: Quat) {
        self.own_mut(thing).turned = stored_rotation(rotation);
    }

    fn local_scale(&self, thing: Thing) -> Vec3 {
        self.own(thing).scale
    }

    fn set_local_scale(&mut self, thing: Thing, scale: Vec3) {
        self.own_mut(thing).scale = scale;
    }

    fn lossy_scale(&self, thing: Thing) -> Vec3 {
        let own = self.own(thing);
        let above = own.above.map_or(ONE, |above| self.lossy_scale(above));
        vec3(above.x * own.scale.x, above.y * own.scale.y, above.z * own.scale.z)
    }

    fn set_parent(&mut self, thing: Thing, parent: Thing) {
        let position = self.position(thing);
        self.own_mut(thing).above = Some(parent);
        self.own_mut(parent).below.push(thing);
        self.set_position(thing, position);
    }

    fn set_parent_in_place(&mut self, thing: Thing, parent: Thing) {
        self.own_mut(thing).above = Some(parent);
        self.own_mut(parent).below.push(thing);
    }

    fn transform_direction(&self, thing: Thing, direction: Vec3) -> Vec3 {
        let own = self.own(thing);
        let turned = turned_back(own.turned.conjugate(), direction);
        own.above.map_or(turned, |above| self.transform_direction(above, turned))
    }

    fn set_active(&mut self, thing: Thing, on: bool) {
        let below = self.all_below(thing);
        let before: Vec<_> = below.into_iter().filter(|below| self.is_active_in_hierarchy(*below)).collect();
        self.own_mut(thing).is_on = on;
        for below in before {
            if !self.is_active_in_hierarchy(below) {
                self.animation(below).is_playing = false;
            }
        }
    }

    fn is_active_in_hierarchy(&self, thing: Thing) -> bool {
        let own = self.own(thing);
        own.is_on && own.above.is_none_or(|above| self.is_active_in_hierarchy(above))
    }

    fn has_a_renderer(&self, thing: Thing) -> bool {
        self.part_of(thing, "MeshRenderer").is_some()
    }

    fn set_material(&mut self, thing: Thing, material: Option<&str>) {
        let part = self.part_of(thing, "MeshRenderer").expect("it has a renderer");
        self.parts[part.0 as usize].paint = Some(material.unwrap_or("unpainted").to_owned());
    }

    fn collider(&self, thing: Thing) -> Option<BoxCollider> {
        self.part_of(thing, "BoxCollider").map(|part| self.part(part).collider)
    }

    fn set_collider(&mut self, thing: Thing, collider: Option<BoxCollider>) {
        let part = self.part_of(thing, "BoxCollider").expect("it has a collider");
        match collider {
            Some(collider) => self.parts[part.0 as usize].collider = collider,
            None => self.destroy_a_component(part),
        }
    }

    fn bounds(&self, thing: Thing) -> Option<Bounds> {
        self.part_of(thing, "BoxCollider").map(|part| self.bounds_of(part))
    }

    fn bounds_of(&self, component: Component) -> Bounds {
        let part = self.part(component);
        if part.kind == "BoxCollider" {
            return self.box_of(part);
        }
        Bounds { center: self.position(part.of), extents: self.lossy_scale(part.of).map(f32::abs) * 0.5 }
    }

    fn add_a_box_collider(&mut self, thing: Thing) {
        self.add(thing, "BoxCollider");
    }

    fn is_a_network_object(&self, thing: Thing) -> bool {
        self.part_of(thing, "NetworkComponentTAG").is_some()
    }

    fn enabled_after_a_frame(&self, thing: Thing) -> Option<Thing> {
        self.part_of(thing, "EnableAfterFrame").and(self.own(thing).waits)
    }

    fn special_behaviour(&mut self, thing: Thing) -> Option<&mut PropSpecialBehaviour> {
        self.own_mut(thing).behaviour.as_mut()
    }

    fn destroy_the_special_behaviour(&mut self, thing: Thing) {
        let part = self.part_of(thing, "SpikeRotateFromNormal").expect("it is a spike");
        self.destroy_a_component(part);
    }

    fn active_things_below(&self, thing: Thing) -> Vec<Thing> {
        self.all_below(thing).into_iter().filter(|below| self.is_active_in_hierarchy(*below)).collect()
    }

    fn active_components_below(&self, thing: Thing, kind: Kind) -> Vec<Component> {
        let of_that_kind = |part: &Component| {
            let kinds: &[&str] = match kind {
                Kind::Script => &[
                    "SpikeRotateFromNormal",
                    "NetworkComponentTAG",
                    "EnableAfterFrame",
                    "EditorCollider",
                    "ProprFlipAroundYIndeadOfX",
                    "RemoveOnLevelChange",
                    "WeaponPickUp",
                ],
                Kind::Collider => &["BoxCollider"],
                Kind::Renderer => &["MeshRenderer"],
                Kind::Joint => &["HingeJoint"],
                Kind::ConstantForce => &["ConstantForce"],
                Kind::Rigidbody => &["Rigidbody"],
            };
            kinds.contains(&self.part(*part).kind)
        };
        let active = self.active_things_below(thing).into_iter();
        active.flat_map(|below| self.own(below).parts.clone()).filter(of_that_kind).collect()
    }

    fn is_a_special_behaviour(&self, component: Component) -> bool {
        ["SpikeRotateFromNormal", "EditorCollider", "ProprFlipAroundYIndeadOfX"].contains(&self.part(component).kind)
    }

    fn destroy_a_component(&mut self, component: Component) {
        let part = self.part(component);
        self.said.push(format!("destroys {}.{}", part.name, part.kind));
        self.doomed_parts.push(component);
    }

    fn all_marked(&self, mark: Marked) -> Vec<Thing> {
        let kind = format!("{mark:?}");
        let all = self.parts.iter().rev().filter(|part| part.kind == kind && !part.is_gone).map(|part| part.of);
        all.filter(|thing| !self.own(*thing).is_gone && !self.own(*thing).is_shelved).collect()
    }

    fn configurable_joints_below(&self, thing: Thing) -> Vec<ConfigurableJoint> {
        let parts = self.active_things_below(thing).into_iter().flat_map(|below| self.own(below).parts.clone());
        let joints = parts.filter_map(|component| {
            let part = self.part(component);
            let Joint { anchor, axis, .. } = part.joint?;
            Some(ConfigurableJoint { component, thing: part.of, anchor, axis })
        });
        joints.collect()
    }

    fn set_configurable_joint(&mut self, joint: Component, connected_anchor: Vec3, axis: Vec3) {
        let own = self.parts[joint.0 as usize].joint.as_mut().expect("it is a joint");
        (own.connected_anchor, own.axis) = (connected_anchor, axis);
    }

    fn network_syncable_objects_below(&self, thing: Thing) -> Vec<Component> {
        let parts = self.active_things_below(thing).into_iter().flat_map(|below| self.own(below).parts.clone());
        parts.filter(|part| self.part(*part).kind == "NetworkSyncableObject").collect()
    }

    fn fetch_network_syncable_object(&mut self, thing: Thing) -> Component {
        if self.part_of(thing, "NetworkSyncableObject").is_none() {
            self.add(thing, "NetworkSyncableObject");
        }
        self.part_of(thing, "NetworkSyncableObject").expect("it was added")
    }

    fn init_network_index(&mut self, component: Component, index: u16) {
        self.parts[component.0 as usize].network_index = Some(index);
        let name = self.own(self.part(component).of).name.clone();
        self.info(format!("Inited A Runtime Spawned Syncableobject with index: {index} Name: {name}"));
    }

    fn init_ground_weapon_that_stays(&mut self, thing: Thing) {
        self.said.push(format!("lays {}", self.own(thing).name));
    }

    fn add_map_info(&mut self, thing: Thing) {
        self.add(thing, "MapInfo");
    }

    fn add_spawn_point_to_the_map_info(&mut self, thing: Thing, point: Thing) {
        let info = self.part_of(thing, "MapInfo").expect("the map has it");
        self.parts[info.0 as usize].spawn_points.push(point);
    }

    fn take_local_control(&mut self, thing: Thing) {
        self.said.push(format!("takes control of {}", self.own(thing).name));
    }

    fn weapon(&self, index: i32) -> Option<Thing> {
        self.weapons.get(index as usize).copied()
    }

    fn is_animation_playing(&self, thing: Thing) -> bool {
        self.own(thing).animation.is_playing
    }

    fn play_the_animation(&mut self, thing: Thing) {
        self.said.push(format!("plays {}", self.own(thing).name));
        self.animation(thing).is_playing = true;
    }

    fn set_looping(&mut self, thing: Thing, on: bool) {
        self.animation(thing).is_looping = on;
    }

    fn raycast(&self, Ray { origin, direction }: Ray) -> Option<Hit> {
        if let Some(prepared) = self.rays.borrow_mut().as_mut() {
            let [from, along] = [origin, direction].map(|own| bits(own.to_array()));
            self.looked.borrow_mut().push(format!("looks {from} {along}"));
            return prepared.pop_front().expect("a ray is prepared");
        }
        let hit = *self.met(origin, Vec3::ZERO).first()?;
        let Bounds { center, extents } = self.box_of(hit);
        let front = center.x - extents.x;
        Some(Hit { thing: hit.of, point: vec3(front, origin.y, origin.z), distance: front - origin.x })
    }

    fn raycast_all(&self, ray: Ray) -> Vec<Thing> {
        self.met(ray.origin, Vec3::ZERO).into_iter().map(|part| part.of).collect()
    }

    fn box_cast_all(&self, center: Vec3, half: Vec3, _: Vec3) -> Vec<Thing> {
        self.met(center, half).into_iter().map(|part| part.of).collect()
    }

    fn screen_point_to_ray(&self, at: Vec3) -> Ray {
        let share = |part: f32, whole: f64, wide: f64| ((f64::from(part) / whole - 0.5) * wide) as f32;
        Ray { origin: vec3(-30.0, share(at.y, 720.0, 20.0), share(at.x, 1280.0, 36.0)), direction: vec3(1.0, 0.0, 0.0) }
    }

    fn world_to_screen_point(&self, at: Vec3) -> Vec3 {
        let share = |part: f32, wide: f64, whole: f64| ((f64::from(part) / wide + 0.5) * whole) as f32;
        vec3(share(at.z, 36.0, 1280.0), share(at.y, 20.0, 720.0), at.x + 30.0)
    }

    fn screen_size(&self) -> [i32; 2] {
        [1280, 720]
    }

    fn aspect_of(&self, _: Thing) -> f32 {
        1.5
    }

    fn set_orthographic_size(&mut self, _: Thing, size: f32) {
        self.tall = size;
    }

    fn view_of(&self, _: Thing) -> [f32; 4] {
        self.view
    }

    fn set_view_of(&mut self, _: Thing, view: [f32; 4]) {
        self.view = view;
    }

    fn photograph(&mut self, camera: Thing) -> Picture {
        if self.photo.encoded.is_some() {
            self.said.push(format!("renders {}", yes(self.is_active_in_hierarchy(camera))));
        }
        Picture { id: 0, size: self.photo.size }
    }

    fn write_scaled(&mut self, path: &str, picture: Picture, size: [i32; 2]) -> io::Result<()> {
        let pixels = scale_texture(picture.size, size, |u, v| {
            if self.photo.encoded.is_some() {
                self.photo.looks_at.borrow_mut().push([u, v]);
            }
            [u, v, 0.0, 1.0]
        });
        if let Some(encoded) = &mut self.photo.encoded {
            *encoded = (size, pixels);
        }
        fs::write(path, [1, 2, 3])
    }

    fn viewport_to_world_point(&self, at: Vec3) -> Vec3 {
        let share = |part: f32, wide: f64| ((f64::from(part) - 0.5) * wide) as f32;
        vec3(at.z - 30.0, share(at.y, 20.0), share(at.x, 36.0))
    }

    fn screen_to_viewport_point(&self, at: Vec3) -> Vec3 {
        vec3(at.x / 1280.0, at.y / 720.0, at.z)
    }

    fn backgrounds(&self) -> Vec<(Thing, Vec3)> {
        self.start_scales.clone()
    }

    fn play_one_shot(&mut self, clip: Option<&str>) {
        self.said.push(format!("sounds {}", clip.unwrap_or("nothing")));
    }

    fn set_preference(&mut self, key: &str, value: i32) {
        self.preferences.push((key.to_owned(), value));
    }

    fn unscaled_time(&self) -> f32 {
        self.unscaled_time
    }

    fn pause_sounds(&mut self, paused: bool) {
        self.said.push(format!("pauses {}", yes(paused)));
    }

    fn go_back_to_the_game(&mut self, state: BackToTheGame) {
        let [is_paused, has_played] = [state.is_paused, state.has_played].map(yes);
        let times = [state.manager_time, state.pause_time].map(|time| bits([time])).join(" ");
        self.said.push(format!("goes to {} {is_paused} {times} {has_played}", state.scene));
        self.has_left = true;
    }

    fn set_time_scale(&mut self, scale: f32) {
        self.time_scale = scale;
    }

    fn random(&mut self) -> &mut UnityRandom {
        &mut self.random
    }

    fn ticks_now(&self) -> i64 {
        637_135_310_450_000_000
    }

    fn log(&mut self, _: Level, text: String) {
        let text = text.split("workshop maps: ").next().unwrap_or_default();
        self.said.push(format!("logs {}", self.on_the_other_disk(text)));
    }
}

#[derive(Default)]
pub struct Desk {
    pub held: Vec<KeyCode>,
    pub pressed: Vec<KeyCode>,
    pub buttons: [[bool; 2]; 3],
    pub mouse: Vec3,
    pub wheel: f32,
}

impl Input for Desk {
    fn key(&self, key: KeyCode) -> bool {
        self.held.contains(&key)
    }

    fn key_down(&self, key: KeyCode) -> bool {
        self.pressed.contains(&key)
    }

    fn mouse_button(&self, button: i32) -> bool {
        self.buttons[0][button as usize]
    }

    fn mouse_button_down(&self, button: i32) -> bool {
        self.buttons[1][button as usize]
    }

    fn mouse_button_up(&self, button: i32) -> bool {
        self.buttons[2][button as usize]
    }

    fn mouse_position(&self) -> Vec3 {
        self.mouse
    }

    fn axis(&self, _: &str) -> f32 {
        self.wheel
    }
}

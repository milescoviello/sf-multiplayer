use sf_maps::{Node, Part, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, look_along, pose_rotation, stored_rotation};
use sf_physics::{Body, BodyId, Scene, Shown, script};
use sf_stage::{Added, Coroutines, Hand, ShrinkOverTime, Spin, Stage};

use super::Fighter;
use super::rig::{FORWARD, accelerate_spin, change_velocity, direction};
use crate::anatomy::{Anatomy, Limb};
use crate::armory::{Armament, Leftover};
use crate::body_part::BodyPart;
use crate::loose::{Toss, lay};
use crate::punch_force::PunchForce;
use crate::saw::SawState;
use crate::weapon::ShotBy;
use crate::weapon_events::WeaponPart;
use crate::zones::{Reach, Trigger};

const SINCE_SHOT_AT_FIRST: f32 = 5.0;
const UNIT: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

#[derive(Clone, Debug)]
pub struct Held {
    pub weapon: usize,
    pub bodies: Vec<BodyId>,
    pub(crate) before: Vec<Option<Body>>,
    pub is_active: bool,
    pub(crate) body_part: Option<BodyPart>,
    pub grip: Local,
    pub tree: Tree,
    pub(crate) added: Added,
    pub(crate) spin: Option<Spin>,
    pub(crate) bullets_left: i64,
    pub(crate) current_shots: i64,
    pub(crate) is_spamming: bool,
    pub(crate) seconds_of_use_left: f32,
    pub lose_weapon_current_time: f32,
    pub(crate) shoots_after: Coroutines<ShotBy>,
    pub(crate) shots_of_the_step: Vec<ShotBy>,
    pub reach: Option<Reach>,
    pub shots_fired: u32,
    pub parts: Vec<WeaponPart>,
    pub(crate) can_shoot: bool,
    pub(crate) since_shot: f32,
    pub(crate) leftover: Option<Leftover>,
    pub saw: Option<SawState>,
    pub(crate) punch_forces: Vec<(usize, PunchForce)>,
    pub(crate) drop_sound: i32,
    pub(crate) is_awake: bool,
    pub(crate) has_just_come_on: bool,
    pub(crate) turn: u64,
    pub(crate) shrinks: Vec<(usize, ShrinkOverTime)>,
}

pub(crate) fn kept_in_dimension(parent: &Object, local_position: Vec3) -> Vec3 {
    let Vec3 { y, z, .. } = parent.point(local_position);
    parent.inverse_point(vec3(0.0, y, z))
}

impl Held {
    pub fn place_of(&self, node: usize) -> Local {
        let node = &self.tree.nodes[node];
        let [x, y, z, w] = node.rotation;
        Local {
            position: Vec3::from_array(node.position),
            rotation: Quat { x, y, z, w },
            scale: Vec3::from_array(node.scale),
        }
    }

    pub fn body(&self) -> BodyId {
        self.bodies[0]
    }

    pub fn bullets_left(&self) -> i64 {
        self.bullets_left
    }

    pub(crate) fn new(weapon: usize, armament: &Armament, holder: &Object) -> Self {
        Self {
            weapon,
            bodies: vec![],
            before: vec![],
            is_active: false,
            body_part: armament.body_part,
            grip: armament.grip,
            tree: armament.tree.clone(),
            added: Added::default(),
            spin: armament.spin.map(|(_, spin)| Spin::of_a_weapon(spin.degrees_per_second, spin.only_when_shooting)),
            bullets_left: 0,
            current_shots: 0,
            is_spamming: false,
            seconds_of_use_left: 0.0,
            lose_weapon_current_time: 0.0,
            shoots_after: Coroutines::default(),
            shots_of_the_step: vec![],
            reach: None,
            shots_fired: 0,
            parts: armament.events.parts(),
            can_shoot: true,
            since_shot: SINCE_SHOT_AT_FIRST,
            leftover: armament.leftover,
            saw: armament.saw.as_ref().map(|saw| SawState::new(saw, holder)),
            punch_forces: armament.punch_forces.clone(),
            drop_sound: armament.settings.drop_sound,
            is_awake: false,
            has_just_come_on: false,
            turn: 0,
            shrinks: vec![],
        }
    }

    pub(crate) fn punch_force_of(&mut self, body: BodyId) -> Option<&mut PunchForce> {
        let node = self.added.bodies.iter().position(|own| *own == Some(body))?;
        self.punch_forces.iter_mut().find(|(own, _)| *own == node).map(|(_, punch_force)| punch_force)
    }

    pub(crate) fn object(&self, holder: &Object, node: usize) -> Object {
        match self.tree.nodes[node].parent {
            Some(parent) => self.object(holder, parent as usize).holding(self.place_of(node)),
            None => holder.clone(),
        }
    }

    pub(crate) fn hold_still(&mut self, on: bool) {
        for part in self.tree.nodes.iter_mut().flat_map(|node| &mut node.parts) {
            if let Part::Body(own) = part {
                own.kinematic = on;
            }
        }
    }

    fn is_shown(&self, node: usize) -> bool {
        let Node { active, parent, .. } = &self.tree.nodes[node];
        *active && parent.is_none_or(|parent| self.is_shown(parent as usize))
    }

    fn is_part_of(&self, node: usize, top: usize) -> bool {
        node == top || self.tree.nodes[node].parent.is_some_and(|parent| self.is_part_of(parent as usize, top))
    }

    fn put(&mut self, node: usize, Local { position, rotation: Quat { x, y, z, w }, .. }: Local) {
        let own = &mut self.tree.nodes[node];
        (own.position, own.rotation) = (position.to_array(), [x, y, z, w]);
    }
}

impl Fighter {
    pub fn take(&mut self, weapon: usize) {
        self.takes = Some(weapon);
    }

    pub fn holds_body(&self, body: BodyId) -> bool {
        self.held.as_ref().is_some_and(|held| held.bodies.contains(&body))
            || self.put_away.values().any(|held| held.bodies.contains(&body))
    }

    pub(crate) fn toss(
        &mut self,
        anatomy: &Anatomy,
        stage: &mut Stage,
        weapon: usize,
        place: &Transform,
        toss: (Toss, f32),
    ) {
        if !stage.side.is_online() {
            self.tossed = lay(anatomy, stage, weapon, place, toss);
        }
    }

    pub(super) fn switch_the_zone(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(held) = &mut self.held else { return };
        let armament = &anatomy.armory[held.weapon];
        if armament.zone.is_none_or(|zone| zone.is_always_on) {
            return;
        }
        let Some(node) = armament.node_of_the_zone() else { return };
        if held.tree.nodes[node].active != held.is_active {
            held.tree.nodes[node].active = held.is_active;
            stage.switch_triggers(&held.tree, self.holder.pose(), &mut held.added, node, held.is_active);
        }
    }

    pub(crate) fn weapon_object(&self, anatomy: &Anatomy) -> Option<Object> {
        let held = self.held.as_ref()?;
        Some(held.object(&self.holder, anatomy.armory[held.weapon].node))
    }

    pub(crate) fn weapon_and_zone(&self, anatomy: &Anatomy, trigger: &Trigger) -> Option<[Object; 2]> {
        let held = self.held.as_ref()?;
        let armament = &anatomy.armory[held.weapon];
        let zone = held.object(&self.holder, armament.node_of_the_zone()?);
        let zone = trigger.within.map_or(zone.clone(), |within| zone.holding(within));
        Some([held.object(&self.holder, armament.node), zone])
    }

    pub(crate) fn aim_the_sight(&mut self, anatomy: &Anatomy, stage: &mut Stage) -> Option<Transform> {
        let held = self.held.as_ref()?;
        let armament = &anatomy.armory[held.weapon];
        let node = armament.node_of_the_zone()?;
        let weapon = held.object(&self.holder, armament.node);
        let forward = script::turn_vector(weapon.place().rotation, FORWARD);
        let rotation = look_along(vec3(0.0, forward.y, forward.z));
        let position = kept_in_dimension(&weapon, armament.zone?.at.position);
        let rotation = weapon.local(&Transform { position, rotation }, UNIT).rotation;
        let turned = Local { rotation, ..held.place_of(node) };
        self.put_the_sight(stage, node, turned);
        self.put_the_sight(stage, node, Local { position, ..turned });
        Some(self.held.as_ref()?.object(&self.holder, node).place())
    }

    pub(crate) fn stretch_the_sight(&mut self, anatomy: &Anatomy, stage: &mut Stage, length: f32) -> Option<Local> {
        let held = self.held.as_ref()?;
        let node = anatomy.armory[held.weapon].node_of_the_zone()?;
        let own = held.place_of(node);
        let stretched = Local { scale: vec3(own.scale.x, own.scale.y, length), ..own };
        self.put_the_sight(stage, node, stretched);
        Some(stretched)
    }

    fn put_the_sight(&mut self, stage: &mut Stage, node: usize, there: Local) {
        let Some(held) = self.held.as_mut() else { return };
        let before = held.place_of(node);
        if before == there {
            return;
        }
        held.put(node, there);
        held.tree.nodes[node].scale = there.scale.to_array();
        if before.scale == there.scale {
            stage.move_colliders(&held.tree, self.holder.pose(), &held.added, node);
        } else {
            stage.resize_colliders(&held.tree, self.holder.pose(), &held.added, node);
        }
    }

    pub(super) fn spin_the_barrel(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let Some(held) = &mut self.held else { return };
        let (Some((node, _)), Some(spin)) = (anatomy.armory[held.weapon].spin, &mut held.spin) else { return };
        let hand = Hand { since_attack: self.fighting.counter, weapon_is_active: held.is_active };
        let own = &mut held.tree.nodes[node];
        let [x, y, z, w] = own.rotation;
        let turned = spin.turn(Quat { x, y, z, w }, seconds, Some(hand));
        own.rotation = [turned.x, turned.y, turned.z, turned.w];
        stage.move_colliders(&held.tree, self.holder.pose(), &held.added, node);
    }

    pub(super) fn hold_the_bow(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(held) = &mut self.held else { return };
        let Some(bow) = &anatomy.armory[held.weapon].bow else { return };
        for (node, degrees) in bow.degrees_of_the_limbs() {
            let rotation = stored_rotation(from_euler_degrees([degrees, 0.0, 0.0]));
            let own = held.place_of(node);
            if own.rotation != rotation {
                held.put(node, Local { rotation, ..own });
                stage.move_colliders(&held.tree, self.holder.pose(), &held.added, node);
            }
        }
        held.tree.nodes[bow.string].position = bow.place_of_the_string();
    }

    pub(crate) fn armament<'a>(&self, anatomy: &'a Anatomy) -> Option<&'a Armament> {
        self.held.as_ref().map(|held| &anatomy.armory[held.weapon])
    }

    pub(super) fn let_the_weapon_follow(&mut self, scene: &Scene) {
        let bodies = self.bodies_of_the_weapon();
        self.put_the_objects_of_the_weapon(bodies, |body| {
            scene.takes_its_object_along(body).then(|| scene.bodies[body].pose())
        });
    }

    /// Slow motion smooths only the bodies that are there when it begins, not a gun that is taken later. What hangs from
    /// another takes its place first, and then the other carries it along.
    pub(super) fn show_the_smoothed_weapon(&mut self, scene: &Scene, shown: Shown) {
        let bodies = self.bodies_of_the_weapon().into_iter().rev().collect();
        self.put_the_objects_of_the_weapon(bodies, |body| scene.place_shown(body, shown));
    }

    fn bodies_of_the_weapon(&self) -> Vec<(usize, BodyId)> {
        let bodies = self.held.iter().flat_map(|held| held.added.bodies.iter().enumerate());
        bodies.filter_map(|(node, body)| Some((node, (*body)?))).collect()
    }

    fn put_the_objects_of_the_weapon(
        &mut self,
        bodies: Vec<(usize, BodyId)>,
        place: impl Fn(BodyId) -> Option<Transform>,
    ) {
        let Some(held) = &mut self.held else { return };
        for (node, body) in bodies {
            let Some(parent) = held.tree.nodes[node].parent else { continue };
            let Some(there) = place(body) else { continue };
            let above = held.object(&self.holder, parent as usize);
            held.put(node, above.local(&there, UNIT));
        }
    }

    /// A part that goes with the level shrinks also in the hand, only while the weapon is out, and is never there again.
    pub(crate) fn shrink_what_goes_with_the_level(&mut self) {
        let Some(held) = &mut self.held else { return };
        let goes = |node: &usize| {
            let parts = &held.tree.nodes[*node].parts;
            held.is_shown(*node) && parts.iter().any(|part| matches!(part, Part::RemovedOnLevelChange))
        };
        let nodes: Vec<usize> = (0..held.tree.nodes.len()).filter(goes).collect();
        held.shrinks.extend(nodes.into_iter().map(|node| (node, ShrinkOverTime::default())));
    }

    pub(crate) fn has_something_that_shrinks(&self) -> bool {
        self.held.as_ref().is_some_and(|held| !held.shrinks.is_empty())
    }

    pub(crate) fn go_on_shrinking(&mut self, stage: &mut Stage, seconds: f32) -> bool {
        let Some(Held { shrinks, tree, added, .. }) = &mut self.held else { return false };
        for (node, shrinks) in &mut *shrinks {
            let scale = shrinks.shrink(Vec3::from_array(tree.nodes[*node].scale), seconds);
            stage.stretch(tree, Some(self.holder.pose()), added, (*node, scale));
        }
        shrinks.iter().any(|(_, shrinks)| shrinks.is_gone())
    }

    pub(crate) fn lose_what_is_gone(&mut self, stage: &mut Stage) {
        let Some(held) = &mut self.held else { return };
        for (top, _) in held.shrinks.extract_if(.., |(_, shrinks)| shrinks.is_gone()).collect::<Vec<_>>() {
            stage.set_active(&mut held.tree, Some(self.holder.pose()), &mut held.added, (top, false));
            for node in (0..held.tree.nodes.len()).filter(|node| held.is_part_of(*node, top)).collect::<Vec<_>>() {
                held.tree.nodes[node].parts.clear();
            }
        }
        held.bodies.retain(|body| stage.scene.is_here(*body));
    }

    pub(super) fn keep_the_weapon_upright(&self, anatomy: &Anatomy, scene: &mut Scene) {
        let Some((armament, held)) = self.armament(anatomy).zip(self.held.as_ref()) else { return };
        if let Some(upright) = &armament.upright {
            let rotation = held.object(&self.holder, armament.node).place().rotation;
            accelerate_spin(scene, held.body(), upright.torque(rotation));
        }
    }

    pub(super) fn turn_the_grip(&mut self, anatomy: &Anatomy) {
        let rotation = self.aim.rotation();
        let Some(held) = &mut self.held else { return };
        let armament = &anatomy.armory[held.weapon];
        if armament.grip_follows_the_aim.is_some() {
            let weapon = held.object(&self.holder, armament.node);
            held.grip.rotation = weapon.local(&Transform { rotation, ..Transform::IDENTITY }, UNIT).rotation;
        }
    }

    pub(crate) fn put_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage, place: &Transform) {
        let there = self.holder.local(place, UNIT);
        let Some(node) = self.armament(anatomy).map(|armament| armament.node) else { return };
        self.put_a_part_of_the_weapon(stage, node, there);
    }

    pub(super) fn put_a_part_of_the_weapon(&mut self, stage: &mut Stage, node: usize, there: Local) {
        let Some(held) = &mut self.held else { return };
        stage.put(&mut held.tree, self.holder.pose(), &held.added, (node, there));
    }

    pub(crate) fn put(
        &self,
        stage: &mut Stage,
        (body, node): (BodyId, &Node),
        place: &Transform,
        scale: Vec3,
    ) -> Object {
        let object = self.holder.holding_at(place, scale);
        let there = object.place();
        let turned = pose_rotation(stage.scene.bodies[body].pose().rotation);
        stage.scene.place(body, &Transform { position: there.position, rotation: turned });
        let position = stage.scene.bodies[body].pose().position;
        stage.scene.place(body, &Transform { position, rotation: pose_rotation(there.rotation) });
        if stage.scene.bodies[body].is_kinematic {
            stage.scene.lead(body, there.position);
            stage.scene.lead_the_turn(body, there.rotation);
        }
        stage.place_colliders(body, node, &object);
        object
    }

    pub(crate) fn blink(&self, scene: &mut Scene, by: Vec3) {
        let held = self.held.iter().flat_map(|held| &held.bodies);
        for body in self.bodies.iter().chain(held) {
            let (pose, object) = (scene.bodies[*body].pose(), scene.local_of_the_object(*body));
            let there = Transform { position: pose.position + by, rotation: pose_rotation(pose.rotation) };
            scene.place(*body, &there);
            scene.stored_places.insert(*body, object);
        }
    }

    pub fn recoil(&mut self, anatomy: &Anatomy, scene: &mut Scene, toward: Vec3) {
        if let Some(weapon) = self.held.as_ref().map(|held| held.weapon) {
            self.recoil_of(anatomy, scene, weapon, toward);
        }
    }

    pub(crate) fn recoil_of(&mut self, anatomy: &Anatomy, scene: &mut Scene, weapon: usize, toward: Vec3) {
        const LIFTS: f32 = 0.003;
        let settings = &anatomy.armory[weapon].settings;
        self.shakes.push(direction(toward) * settings.shake);
        if let Some(held) = self.held.as_mut().filter(|held| held.weapon == weapon) {
            held.shots_fired += 1;
            change_velocity(scene, held.body(), -toward * settings.recoil);
        }
        change_velocity(scene, self.body(Limb::Torso), -toward * settings.torso_recoil);
        let lift = (-toward.y * LIFTS * settings.torso_recoil).clamp(0.0, 100.0);
        self.standing.gravity = (self.standing.gravity - lift).clamp(0.0, 1000.0);
    }
}

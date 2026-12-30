use sf_maps::{Node, Part, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, look_along, pose_rotation, stored_rotation};
use sf_physics::{Body, BodyId, Scene, Shown, script};
use sf_stage::{Added, Stage};

use super::Fighter;
use super::rig::{FORWARD, accelerate_spin, change_velocity, direction};
use crate::anatomy::{Anatomy, Limb};
use crate::armory::{Armament, Leftover};
use crate::body_part::BodyPart;
use crate::bow_handler::{BowHandler, STRING_BEHIND_THE_BOW};
use crate::loose::{Toss, lay};
use crate::punch_force::PunchForce;
use crate::saw::SawState;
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
    pub(crate) tree: Tree,
    pub(crate) added: Added,
    pub(crate) spins_at: f32,
    pub(crate) bullets_left: i64,
    pub(crate) current_shots: i64,
    pub(crate) is_spamming: bool,
    pub(crate) seconds_of_use_left: f32,
    pub lose_weapon_current_time: f32,
    pub(crate) shoots_after: Vec<f32>,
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
    pub(crate) turn: Option<u64>,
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
            spins_at: 1.0,
            bullets_left: 0,
            current_shots: 0,
            is_spamming: false,
            seconds_of_use_left: 0.0,
            lose_weapon_current_time: 0.0,
            shoots_after: vec![],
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
            turn: None,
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
        if !self.is_network_match {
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
        let position = weapon.point(armament.zone?.at.position);
        let rotation = weapon.local(&Transform { position, rotation }, UNIT).rotation;
        let turned = Local { rotation, ..held.place_of(node) };
        self.put_the_sight(stage, node, turned);
        let position = weapon.inverse_point(vec3(0.0, position.y, position.z));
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
        const JUST_SHOT: f32 = 0.2;
        const CHANGES_PER_SECOND: f32 = 5.0;
        const LONGEST: f32 = 0.02;
        let Some(held) = &mut self.held else { return };
        let Some((node, spin)) = anatomy.armory[held.weapon].spin else { return };
        let seconds = seconds.clamp(0.0, LONGEST);
        let wanted = if self.fighting.counter < JUST_SHOT || held.is_active { 1.0 } else { 0.0 };
        let share = f64::from(seconds * CHANGES_PER_SECOND);
        let before = f64::from(held.spins_at);
        held.spins_at = if spin.only_when_shooting { (before + (wanted - before) * share) as f32 } else { 0.0 };
        if held.spins_at == 0.0 {
            return;
        }
        let own = &mut held.tree.nodes[node];
        let [x, y, z, w] = own.rotation;
        let by = spin.degrees_per_second.map(|degrees| degrees * seconds * held.spins_at);
        let turned = stored_rotation(script::turn_turn(Quat { x, y, z, w }, from_euler_degrees(by)));
        own.rotation = [turned.x, turned.y, turned.z, turned.w];
        stage.move_colliders(&held.tree, self.holder.pose(), &held.added, node);
    }

    pub(super) fn hold_the_bow(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(held) = &mut self.held else { return };
        let Some(BowHandler { limbs, string }) = anatomy.armory[held.weapon].bow else { return };
        for (node, degrees) in limbs {
            let rotation = stored_rotation(from_euler_degrees([degrees, 0.0, 0.0]));
            let own = held.place_of(node);
            if own.rotation != rotation {
                held.put(node, Local { rotation, ..own });
                stage.move_colliders(&held.tree, self.holder.pose(), &held.added, node);
            }
        }
        held.tree.nodes[string].position = STRING_BEHIND_THE_BOW;
    }

    pub(crate) fn armament<'a>(&self, anatomy: &'a Anatomy) -> Option<&'a Armament> {
        self.held.as_ref().map(|held| &anatomy.armory[held.weapon])
    }

    pub(super) fn let_the_weapon_follow(&mut self, scene: &Scene) {
        self.put_the_objects_of_the_weapon(|body| Some(scene.bodies[body].pose()));
    }

    /// Slow motion smooths only the bodies that are there when it begins, not a gun that is taken later.
    pub(super) fn show_the_smoothed_weapon(&mut self, scene: &Scene, shown: Shown) {
        self.put_the_objects_of_the_weapon(|body| scene.place_shown(body, shown));
    }

    fn put_the_objects_of_the_weapon(&mut self, place: impl Fn(BodyId) -> Option<Transform>) {
        let Some(held) = &mut self.held else { return };
        let bodies: Vec<_> = held.added.bodies.iter().copied().enumerate().collect();
        for (node, body) in bodies {
            let Some(parent) = held.tree.nodes[node].parent else { continue };
            let Some(there) = body.and_then(&place) else { continue };
            let above = held.object(&self.holder, parent as usize);
            held.put(node, above.local(&there, UNIT));
        }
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
        let before = held.place_of(node);
        stage.put(&mut held.tree, self.holder.pose(), &held.added, (node, there));
        let place = held.object(&self.holder, node).place();
        let body = held.added.bodies[node].filter(|body| stage.scene.bodies[*body].is_kinematic);
        if let Some(body) = body.filter(|_| before.position != there.position) {
            stage.scene.lead(body, place.position);
        }
        if let Some(body) = body.filter(|_| before.rotation != there.rotation) {
            stage.scene.lead_the_turn(body, place.rotation);
        }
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
            scene.place(*body, &Transform { position: pose.position + by, ..pose });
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

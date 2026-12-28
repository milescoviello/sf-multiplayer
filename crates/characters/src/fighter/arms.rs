use sf_maps::{Drive, Give, Joint, Motion, Tree};
use sf_physics::math::{Mat33, Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, euler_degrees, from_euler_degrees, look_along, pose_rotation, stored_rotation};
use sf_physics::{BodyId, JointId, Scene, script};
use sf_stage::{Added, Stage};

use super::brawl::FIRST_LAYER;
use super::punch::Piece;
use super::rig::{FORWARD, accelerate, accelerate_spin, axes, change_velocity, direction, length, position};
use super::{Event, Fighter};
use crate::anatomy::{Anatomy, Limb};
use crate::armory::Armament;
use crate::keep_up_using_dot::{KeepUpUsingDot, TorqueDirection};
use crate::loose::Toss;
use crate::zones::Reach;

const SHAKE_OF_A_THROW: f32 = 0.3;
const UNIT: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

#[derive(Clone, Debug)]
pub struct Held {
    pub weapon: usize,
    pub bodies: Vec<BodyId>,
    pub is_active: bool,
    pub endures: f32,
    grasp: Option<JointId>,
    just_put: Option<Quat>,
    tree: Tree,
    added: Added,
    spins_at: f32,
    pub(super) bullets_left: i64,
    shots: i64,
    empties_itself: bool,
    seconds_left: f32,
    since_shot: f32,
    pub(super) shoots_in: Option<f32>,
    pub reach: Option<Reach>,
    pub shots_fired: u32,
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
}

pub(crate) fn in_a_ball(random: &mut fastrand::Rng) -> Vec3 {
    let mut side = || random.f32() * 2.0 - 1.0;
    loop {
        let found = vec3(side(), side(), side());
        if found.magnitude_squared() <= 1.0 {
            return found;
        }
    }
}

fn grasp(anchor: Vec3) -> Joint {
    const GIVES_WAY_BY_DEGREES: f32 = 30.0;
    const PROJECTED_FROM: f32 = 0.1;
    let still = Drive { spring: 0.0, damper: 0.0, max_force: f32::MAX };
    Joint {
        file_order: 0,
        connected: None,
        anchor: anchor.to_array(),
        connected_anchor: [0.0; 3],
        axis: [1.0, 0.0, 0.0],
        secondary_axis: [0.0, 1.0, 0.0],
        linear: [Motion::Locked; 3],
        angular: [Motion::Limited; 3],
        linear_limit: 0.0,
        twist_limits: [-GIVES_WAY_BY_DEGREES, GIVES_WAY_BY_DEGREES],
        swing_limits: [GIVES_WAY_BY_DEGREES; 2],
        linear_give: Give::default(),
        twist_give: Give::default(),
        swing_give: Give::default(),
        linear_drives: [still; 3],
        twist_drive: still,
        swing_drive: still,
        target_position: [0.0; 3],
        collide_connected: false,
        projection_distance: Some(PROJECTED_FROM),
        break_force: None,
    }
}

fn upright_torque(rotation: Quat, upright: &KeepUpUsingDot) -> Vec3 {
    let index = |direction: TorqueDirection| match direction {
        TorqueDirection::Right => 0,
        TorqueDirection::Up => 1,
        TorqueDirection::Forward => 2,
    };
    let own = Mat33::from_quat(rotation).columns;
    let mut world = [0.0; 3];
    world[index(upright.world_direction)] = 1.0;
    let [x, y, z] = world;
    let around = index(upright.local_torque_direction);
    if own[index(upright.local_direction)].dot(-vec3(x, y, z)) <= upright.dot_threshold {
        return Vec3::ZERO;
    }
    let degrees = euler_degrees(rotation).to_array()[around];
    if degrees > 0.0 && degrees < 180.0 {
        own[around] * -upright.force * degrees.min(upright.cap)
    } else {
        own[around] * upright.force * (degrees - 360.0).abs().min(upright.cap)
    }
}

fn muzzle(armament: &Armament, scene: &Scene, weapon: BodyId) -> Vec3 {
    let Transform { position, rotation } = scene.bodies[weapon].pose();
    let mut chain = armament.muzzle.iter().copied();
    let weapon = Local { position, rotation, scale: UNIT };
    match chain.next() {
        Some(muzzle) => Object::new(muzzle, chain.chain([weapon])).place().position,
        None => position,
    }
}

impl Fighter {
    pub fn take(&mut self, weapon: usize) {
        self.takes = Some(weapon);
    }

    pub(super) fn take_what_it_wants(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(weapon) = self.takes.take() else { return };
        self.drop_the_weapon(stage);
        self.draw(anatomy, stage, weapon);
    }

    pub(super) fn drop_the_weapon(&mut self, stage: &mut Stage) {
        const BEHIND_THE_AIM: f32 = 0.3;
        const LEAPS: f32 = 10.0;
        self.is_disarmed = false;
        if let Some(held) = self.held.as_ref().filter(|_| !self.is_moved_elsewhere()) {
            let at = self.aim.at() - self.aim.forward * BEHIND_THE_AIM;
            let at = vec3(0.0, at.y, at.z);
            self.events.push(Event::Dropped { weapon: held.weapon, at });
            let toss = Toss::Drops { by: Some(usize::from(self.layer - FIRST_LAYER)), leaps: LEAPS, spins: true };
            self.tossed = Some((held.weapon, Transform { position: at, rotation: Quat::IDENTITY }, toss));
        }
        self.let_go(stage);
    }

    pub(crate) fn hurt_the_weapon(&mut self, damage: f32) {
        if let Some(held) = &mut self.held {
            held.endures -= damage;
            self.is_disarmed |= held.endures < 0.0;
        }
    }

    pub(super) fn spin_the_barrel(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        const JUST_SHOT: f32 = 0.2;
        const CHANGES_PER_SECOND: f32 = 5.0;
        const LONGEST: f32 = 0.02;
        let Some(held) = &mut self.held else { return };
        let Some((node, spin)) = anatomy.armory[held.weapon].spin else { return };
        let seconds = seconds.clamp(0.0, LONGEST);
        let wanted = if self.fists.since_attack < JUST_SHOT || held.is_active { 1.0 } else { 0.0 };
        held.spins_at = if spin.only_when_shooting {
            held.spins_at + (wanted - held.spins_at) * seconds * CHANGES_PER_SECOND
        } else {
            0.0
        };
        if held.spins_at == 0.0 {
            return;
        }
        let own = &mut held.tree.nodes[node];
        let [x, y, z, w] = own.rotation;
        let by = spin.degrees_per_second.map(|degrees| degrees * seconds * held.spins_at);
        let turned = stored_rotation(Quat { x, y, z, w } * from_euler_degrees(by));
        own.rotation = [turned.x, turned.y, turned.z, turned.w];
        stage.move_colliders(&held.tree, Some(self.holder.pose()), &held.added, node);
    }

    pub(super) fn throw_the_empty_weapon_away(&mut self, stage: &mut Stage) {
        const BEHIND_THE_AIM: f32 = 0.3;
        let Some(held) = &self.held else { return };
        let at = self.aim.at() - self.aim.forward * BEHIND_THE_AIM;
        let turn = euler_degrees(stage.scene.bodies[held.body()].pose().rotation);
        self.events.push(Event::ThrewAway {
            weapon: held.weapon,
            at: vec3(0.0, at.y, at.z),
            degrees: [turn.y, turn.z],
        });
        self.shakes.push(self.aim.forward * SHAKE_OF_A_THROW);
        self.let_go(stage);
    }

    pub(super) fn throw(&mut self, stage: &mut Stage) {
        const BEHIND_THE_AIM: f32 = 0.5;
        let Some(held) = &self.held else { return };
        let at = self.aim.at() - self.aim.forward * BEHIND_THE_AIM;
        let (weapon, at, aim) = (held.weapon, vec3(0.0, at.y, at.z), self.aim.forward);
        self.events.push(Event::Threw { weapon, at, toward: aim });
        let toss = Toss::Flies { by: usize::from(self.layer - FIRST_LAYER), aim };
        self.tossed = Some((weapon, Transform { position: at, rotation: look_along(aim) }, toss));
        if !self.asks_before_throwing {
            self.throw_as_told(stage);
        }
    }

    pub fn throw_as_told(&mut self, stage: &mut Stage) {
        self.let_go(stage);
        self.start_a_swing(Piece::Limb(Limb::RightHand), None, 1.0);
        self.fists.since_attack = 0.0;
        self.shakes.push(self.aim.forward * SHAKE_OF_A_THROW);
    }

    pub(super) fn pass_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let Some((settings, held)) = self.held.as_mut().map(|held| (&anatomy.armory[held.weapon].settings, held))
        else {
            return;
        };
        held.since_shot += seconds;
        if held.is_active {
            held.seconds_left -= seconds;
            let forward = axes(&stage.scene, held.body())[2];
            self.shakes.push((forward + in_a_ball(&mut self.random)) * (seconds * settings.shake));
        }
        let is_used_up = held.seconds_left < 0.0;
        let goes_on = held.empties_itself && self.fists.since_attack > settings.cooldown;
        if goes_on {
            self.fists.since_attack = 0.0;
        }
        if goes_on {
            self.shoot(anatomy, &mut stage.scene);
        }
        if is_used_up {
            self.let_go(stage);
        }
    }

    pub(super) fn shoot_after_the_delay(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        let Some(left) = self.held.as_mut().and_then(|held| held.shoots_in.as_mut()) else { return };
        *left -= seconds;
        if *left > 0.0 {
            return;
        }
        if let Some(held) = &mut self.held {
            held.shoots_in = None;
        }
        self.shoot(anatomy, scene);
    }

    pub(super) fn armament<'a>(&self, anatomy: &'a Anatomy) -> Option<&'a Armament> {
        self.held.as_ref().map(|held| &anatomy.armory[held.weapon])
    }

    /// A weapon that was just put somewhere still has the very rotation it was given, before the engine rounds it.
    pub(super) fn keep_the_weapon_upright(&mut self, anatomy: &Anatomy, scene: &mut Scene) {
        let upright = self.armament(anatomy).and_then(|armament| armament.upright);
        let Some(held) = &mut self.held else { return };
        let rotation = held.just_put.take().unwrap_or(scene.bodies[held.body()].pose().rotation);
        if let Some(upright) = upright {
            accelerate_spin(scene, held.body(), upright_torque(rotation, &upright));
        }
    }

    pub(super) fn hold_the_weapon(&self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const AHEAD_OF_THE_AIM: f32 = 0.05;
        let Some((armament, held)) = self.armament(anatomy).zip(self.held.as_ref()) else { return };
        let (body, settings) = (held.body(), &armament.settings);
        let place = self.aim.at() + self.aim.forward * AHEAD_OF_THE_AIM;
        let away = place - scene.bodies[body].center_to_world.position;
        accelerate(scene, body, away * settings.position_force * seconds);
        let forward = self.turned(scene, body, FORWARD);
        let turn = script::cross(forward, self.aim.forward) * script::angle_degrees(forward, self.aim.forward);
        accelerate_spin(scene, body, turn * settings.rotation_force * seconds);
    }

    pub fn let_go(&mut self, stage: &mut Stage) {
        let Some(held) = self.held.take() else { return };
        for body in held.bodies {
            stage.remove(body);
        }
    }

    pub(super) fn draw(&mut self, anatomy: &Anatomy, stage: &mut Stage, weapon: usize) {
        let armament = &anatomy.armory[weapon];
        let added = stage.add_with_shapes(&armament.tree, Some(self.holder.pose()));
        let bodies: Vec<BodyId> = added.bodies[armament.node..].iter().copied().flatten().collect();
        for shape in stage.scene.shapes.iter_mut().filter(|shape| shape.body.is_some_and(|body| bodies.contains(&body)))
        {
            shape.layer = self.layer;
        }
        self.held = Some(Held {
            weapon,
            bodies,
            is_active: false,
            endures: armament.endures_damage,
            grasp: None,
            just_put: None,
            tree: armament.tree.clone(),
            added,
            spins_at: 1.0,
            bullets_left: armament.settings.start_bullets,
            shots: 0,
            empties_itself: false,
            seconds_left: armament.settings.seconds_of_use,
            since_shot: 0.0,
            shoots_in: None,
            reach: None,
            shots_fired: 0,
        });
    }

    pub(super) fn grasp_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        const WITHIN_REACH: f32 = 0.3;
        const HAND_FORCE: f32 = 50_000.0;
        let Some(held) = self.held.as_ref().filter(|held| held.grasp.is_none()) else { return };
        let (hand, weapon, kind) = (self.body(Limb::RightHand), held.body(), held.weapon);
        let parts = held.bodies[1..].to_vec();
        if length(position(&stage.scene, hand) - position(&stage.scene, weapon)) > WITHIN_REACH {
            let before = stage.scene.bodies[weapon].pose().inverse();
            let rotation = self.aim.rotation();
            self.put_the_weapon(anatomy, stage, &Transform { position: self.aim.at(), rotation });
            let after = stage.scene.bodies[weapon].pose();
            for part in parts {
                let within = before.child(&stage.scene.bodies[part].pose());
                stage.scene.place(part, &after.child(&within));
            }
            let from = self.holder.kept(&stage.scene.bodies[hand].pose()).position;
            let toward = position(&stage.scene, weapon) - from;
            accelerate(&mut stage.scene, hand, toward * HAND_FORCE * seconds);
            if let Some(held) = &mut self.held {
                held.just_put = Some(rotation);
            }
            return;
        }
        let weapon_place = self.holder.holding_at(&stage.scene.bodies[weapon].pose(), UNIT);
        let grip = weapon_place.holding(anatomy.armory[kind].grip).place();
        let hand_place = self.put(&mut stage.scene, hand, &grip, anatomy.hand_scale);
        let joint = grasp(hand_place.inverse_point(weapon_place.place().position));
        let tied = stage.tie((hand, &hand_place), Some((weapon, &weapon_place)), &joint, None);
        if let Some(held) = &mut self.held {
            held.grasp = Some(tied);
        }
    }

    /// Each write moves the collider below the weapon too, and the engine weighs the weapon again.
    fn put_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage, place: &Transform) {
        let Some(held) = &mut self.held else { return };
        let (body, node, root) = (held.body(), anatomy.armory[held.weapon].node, Some(self.holder.pose()));
        let now = self.holder.local(&stage.scene.bodies[body].pose(), UNIT);
        let there = self.holder.local(place, UNIT);
        let turned = stage.scene.bodies[body].pose().rotation.normalized();
        for local in [Local { rotation: now.rotation, ..there }, there] {
            let object = self.holder.holding(local);
            let is_turned = local.rotation == there.rotation;
            let pose = Transform {
                position: if is_turned { stage.scene.bodies[body].pose().position } else { object.place().position },
                rotation: if is_turned { pose_rotation(object.place().rotation) } else { turned },
            };
            stage.scene.place(body, &pose);
            let own = &mut held.tree.nodes[node];
            own.position = local.position.to_array();
            own.rotation = [local.rotation.x, local.rotation.y, local.rotation.z, local.rotation.w];
            stage.move_colliders(&held.tree, root, &held.added, node);
        }
    }

    /// The game writes the position first and then the rotation, and the engine takes what it isn't given from the body.
    fn put(&self, scene: &mut Scene, body: BodyId, place: &Transform, scale: Vec3) -> Object {
        let object = self.holder.holding_at(place, scale);
        let there = object.place();
        let turned = scene.bodies[body].pose().rotation.normalized();
        scene.place(body, &Transform { position: there.position, rotation: turned });
        let position = scene.bodies[body].pose().position;
        scene.place(body, &Transform { position, rotation: pose_rotation(there.rotation) });
        object
    }

    /// The engine moves the bodies at once, but until its next step the game's objects stand where they were.
    pub(super) fn blink(&mut self, scene: &mut Scene, by: Vec3) {
        let held = self.held.iter().flat_map(|held| &held.bodies);
        for body in self.bodies.iter().chain(held) {
            let pose = scene.bodies[*body].pose();
            scene.place(*body, &Transform { position: pose.position + by, ..pose });
        }
        self.just_blinked_by = by;
    }

    pub(super) fn shoot(&mut self, anatomy: &Anatomy, scene: &mut Scene) {
        let Some(armament) = self.armament(anatomy) else { return };
        let settings = &armament.settings;
        let Some(held) = &mut self.held else { return };
        held.since_shot = 0.0;
        held.empties_itself = settings.shoots_all_bullets;
        if settings.shots_before_reload != 0 {
            held.shots += 1;
            if held.shots >= settings.shots_before_reload {
                (self.fists.since_attack, held.since_shot) = (-settings.reload_time, -settings.reload_time);
                (held.shots, held.empties_itself) = (0, false);
            }
        }
        let (weapon, body) = (held.weapon, held.body());
        let mut off = || (self.random.f32() * 2.0 - 1.0) * settings.spread;
        let forward = axes(scene, body)[2];
        let toward = if settings.shoots_where_aimed {
            self.aim.forward
        } else {
            vec3(0.0, forward.y + off(), forward.z + off())
        };
        let from = muzzle(armament, scene, body);
        self.recoil(anatomy, scene, toward);
        let from = vec3(0.0, from.y, from.z);
        self.fired.push((weapon, [from, toward]));
        self.events.push(Event::Shot { weapon, from, toward });
    }

    pub fn recoil(&mut self, anatomy: &Anatomy, scene: &mut Scene, toward: Vec3) {
        const LIFTS: f32 = 0.003;
        let Some((armament, held)) = self.armament(anatomy).zip(self.held.as_mut()) else { return };
        held.shots_fired += 1;
        let settings = &armament.settings;
        self.shakes.push(direction(toward) * settings.shake);
        change_velocity(scene, held.body(), -toward * settings.recoil);
        change_velocity(scene, self.body(Limb::Torso), -toward * settings.torso_recoil);
        let lift = (-toward.y * LIFTS * settings.torso_recoil).clamp(0.0, 100.0);
        self.gravity = (self.gravity - lift).clamp(0.0, 1000.0);
    }
}

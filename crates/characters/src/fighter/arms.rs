use sf_maps::{Drive, Give, Joint, Motion, Node, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, euler_degrees, from_euler_degrees, look_along, pose_rotation, stored_rotation};
use sf_physics::{Body, BodyId, JointId, Scene, Shape, Shown, script};
use sf_stage::{Added, Stage};

use super::brawl::FIRST_LAYER;
use super::rig::{FORWARD, accelerate, accelerate_spin, change_velocity, direction, length, position};
use super::{Event, Fighter};
use crate::anatomy::{Anatomy, Limb};
use crate::armory::{Armament, Leftover};
use crate::bow_handler::{BowHandler, STRING_BEHIND_THE_BOW};
use crate::fighting::{Fighting, Rig};
use crate::loose::{HOLLOW_LAYER, LAYER_OF_LYING_WEAPONS, Toss, lay, lay_empty};
use crate::punch_force::PunchForce;
use crate::saw::SawState;
use crate::zones::{Reach, Trigger};

const SHAKE_OF_A_THROW: f32 = 0.3;
const UNIT: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

#[derive(Clone, Debug)]
pub struct Held {
    pub weapon: usize,
    pub bodies: Vec<BodyId>,
    before: Vec<Option<Body>>,
    pub is_active: bool,
    has_its_zone_on: bool,
    pub endures: f32,
    grasp: Option<JointId>,
    waits_for_the_next_frame: bool,
    grip: Local,
    tree: Tree,
    added: Added,
    spins_at: f32,
    bullets_left: i64,
    shots: i64,
    empties_itself: bool,
    seconds_left: f32,
    pub lasted: f32,
    shoots_in: Option<f32>,
    pub reach: Option<Reach>,
    pub shots_fired: u32,
    leftover: Option<Leftover>,
    pub saw: Option<SawState>,
    pub(crate) punch_forces: Vec<(usize, PunchForce)>,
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

    fn new(weapon: usize, armament: &Armament) -> Self {
        Self {
            weapon,
            bodies: vec![],
            before: vec![],
            is_active: false,
            has_its_zone_on: true,
            endures: 0.0,
            grasp: None,
            waits_for_the_next_frame: false,
            grip: armament.grip,
            tree: armament.tree.clone(),
            added: Added::default(),
            spins_at: 1.0,
            bullets_left: 0,
            shots: 0,
            empties_itself: false,
            seconds_left: 0.0,
            lasted: 0.0,
            shoots_in: None,
            reach: None,
            shots_fired: 0,
            leftover: armament.leftover,
            saw: armament.saw.as_ref().map(SawState::new),
            punch_forces: armament.punch_forces.clone(),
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

    fn put(&mut self, node: usize, Local { position, rotation: Quat { x, y, z, w }, .. }: Local) {
        let own = &mut self.tree.nodes[node];
        (own.position, own.rotation) = (position.to_array(), [x, y, z, w]);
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
        finds_connected_anchor: true,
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

impl Fighter {
    pub fn take(&mut self, weapon: usize) {
        self.takes = Some(weapon);
    }

    /// The hand is pulled to the weapon in the step that touched it. Unity goes on with that only in the next frame.
    pub(crate) fn pick_up(&mut self, anatomy: &Anatomy, stage: &mut Stage, weapon: usize) {
        self.draw(anatomy, stage, weapon);
        self.grasp_the_weapon(anatomy, stage, stage.scene.settings.step_seconds);
        if let Some(held) = &mut self.held {
            held.waits_for_the_next_frame = true;
        }
    }

    pub(super) fn take_what_it_wants(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(weapon) = self.takes.take() else { return };
        self.drop_the_weapon(anatomy, stage);
        self.draw(anatomy, stage, weapon);
    }

    fn toss(&mut self, anatomy: &Anatomy, stage: &mut Stage, weapon: usize, place: &Transform, toss: Toss) {
        if self.lays_weapons_down {
            self.tossed = lay(anatomy, stage, weapon, place, toss);
        }
    }

    pub(super) fn drop_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        const BEHIND_THE_AIM: f32 = 0.3;
        const LEAPS: f32 = 10.0;
        self.is_disarmed = false;
        if let Some(held) = self.held.as_ref().filter(|_| !self.is_moved_elsewhere()) {
            let at = self.aim.at() - self.aim.forward * BEHIND_THE_AIM;
            let at = vec3(0.0, at.y, at.z);
            self.events.push(Event::Dropped { weapon: held.weapon, at });
            let toss = Toss::Drops { by: Some(usize::from(self.layer - FIRST_LAYER)), leaps: LEAPS, spins: true };
            self.toss(anatomy, stage, held.weapon, &Transform { position: at, rotation: Quat::IDENTITY }, toss);
        }
        self.let_go(stage);
    }

    pub(super) fn hurt_the_weapon(&mut self, damage: f32) -> bool {
        self.held.as_mut().is_some_and(|held| {
            held.endures -= damage;
            held.endures < 0.0
        })
    }

    pub(super) fn switch_the_zone(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(held) = &mut self.held else { return };
        let armament = &anatomy.armory[held.weapon];
        if armament.zone.is_none_or(|zone| zone.is_always_on) {
            return;
        }
        let Some(node) = armament.node_of_the_zone() else { return };
        if held.has_its_zone_on != held.is_active {
            held.has_its_zone_on = held.is_active;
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
        let Some(held) = self.held.as_mut().filter(|held| held.place_of(node) != there) else { return };
        held.put(node, there);
        held.tree.nodes[node].scale = there.scale.to_array();
        stage.move_colliders(&held.tree, self.holder.pose(), &held.added, node);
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

    pub(crate) fn throw_the_empty_weapon_away(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        const BEHIND_THE_AIM: f32 = 0.3;
        let Some(held) = &self.held else { return };
        let at = self.aim.at() - self.aim.forward * BEHIND_THE_AIM;
        let turn = euler_degrees(held.object(&self.holder, anatomy.armory[held.weapon].node).place().rotation);
        let (weapon, at, degrees) = (held.weapon, vec3(0.0, at.y, at.z), [turn.y, turn.z]);
        self.events.push(Event::ThrewAway { weapon, at, degrees });
        if self.lays_weapons_down {
            let own = (weapon, &held.tree, held.leftover);
            self.emptied = lay_empty(stage, &anatomy.armory[weapon], own, at, degrees);
        }
        self.let_go(stage);
    }

    pub(crate) fn throw(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        const BEHIND_THE_AIM: f32 = 0.5;
        let Some(held) = &self.held else { return };
        let at = self.aim.at() - self.aim.forward * BEHIND_THE_AIM;
        let (weapon, at, toward) = (held.weapon, vec3(0.0, at.y, at.z), self.aim.forward);
        let aim = self.fighting.aiming_vector;
        self.events.push(Event::Threw { weapon, at, toward, aim });
        let toss = Toss::Flies { by: usize::from(self.layer - FIRST_LAYER), aim };
        self.toss(anatomy, stage, weapon, &Transform { position: at, rotation: look_along(toward) }, toss);
        if !self.asks_before_throwing {
            self.throw_as_told(stage);
        }
    }

    pub fn throw_as_told(&mut self, stage: &mut Stage) {
        self.let_go(stage);
        Fighting::start_do_punch(self, Rig::Limb(Limb::RightHand), None, 1.0);
        self.fighting.counter = 0.0;
        self.shakes.push(self.aim.forward * SHAKE_OF_A_THROW);
    }

    pub(super) fn pass_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let Some((settings, held)) = self.held.as_mut().map(|held| (&anatomy.armory[held.weapon].settings, held))
        else {
            return;
        };
        Leftover::pass(&mut held.leftover, &mut held.tree, &mut held.added, stage, seconds);
        held.bodies.retain(|body| held.added.bodies.contains(&Some(*body)));
        if settings.lasts_seconds != 0.0 && self.fighting.counter > 0.0 {
            held.lasted += seconds;
        }
        let is_over = settings.lasts_seconds != 0.0 && held.lasted > settings.lasts_seconds;
        if held.is_active {
            held.seconds_left -= seconds;
            let place = held.object(&self.holder, anatomy.armory[held.weapon].node).place();
            let forward = script::turn_vector(place.rotation, FORWARD);
            self.shakes.push((forward + in_a_ball(&mut self.random)) * (seconds * settings.shake));
        }
        let is_used_up = held.seconds_left < 0.0;
        let goes_on = held.empties_itself && self.fighting.counter > settings.cooldown;
        if goes_on {
            self.fighting.counter = 0.0;
            self.shoot(anatomy, stage);
        }
        if is_over {
            self.lose_the_weapon(anatomy, stage);
        }
        if is_used_up {
            self.let_go(stage);
        }
    }

    pub(super) fn shoot_after_the_delay(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let Some(left) = self.held.as_mut().and_then(|held| held.shoots_in.as_mut()) else { return };
        *left -= seconds;
        if *left > 0.0 {
            return;
        }
        if let Some(held) = &mut self.held {
            held.shoots_in = None;
        }
        self.shoot(anatomy, stage);
    }

    pub(crate) fn armament<'a>(&self, anatomy: &'a Anatomy) -> Option<&'a Armament> {
        self.held.as_ref().map(|held| &anatomy.armory[held.weapon])
    }

    /// Only a step makes the game's objects follow their bodies, whose places are rounded. Until then they stand exactly
    /// where a script put them.
    pub(super) fn let_the_weapon_follow(&mut self, scene: &Scene, shown: Shown) {
        let Some(held) = &mut self.held else { return };
        let bodies: Vec<_> = held.added.bodies.iter().copied().enumerate().collect();
        for (node, body) in bodies {
            let (Some(body), Some(parent)) = (body, held.tree.nodes[node].parent) else { continue };
            let above = held.object(&self.holder, parent as usize);
            let there = scene.place_shown(body, shown).unwrap_or_else(|| scene.bodies[body].pose());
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

    pub(crate) fn use_up_a_bullet(&mut self) -> bool {
        let Some(held) = &mut self.held else { return false };
        held.bullets_left -= 1;
        held.bullets_left <= 0
    }

    pub(crate) fn call_swing_event(&mut self, anatomy: &Anatomy, scene: &mut Scene) {
        const BLINKS_BY: f32 = 3.0;
        let Some(held) = &mut self.held else { return };
        let armament = &anatomy.armory[held.weapon];
        held.shoots_in = armament.settings.shoots_when_swung.then_some(armament.settings.shoot_delay);
        if armament.blinks {
            self.blink(scene, self.aim.forward * BLINKS_BY);
        }
    }

    pub fn let_go(&mut self, stage: &mut Stage) {
        let Some(mut held) = self.held.take() else { return };
        let bodies = held.added.bodies.iter();
        held.before = bodies.map(|body| body.map(|body| stage.scene.bodies[body])).collect();
        held.bodies.clear();
        stage.switch_off(&held.tree, &held.added);
        held.added = Added::default();
        self.put_away.insert(held.weapon, held);
    }

    fn lose_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(armament) = self.armament(anatomy) else { return };
        let settings = &armament.settings;
        if settings.rests_seconds_once_lost != 0.0 {
            self.fighting.counter = -settings.rests_seconds_once_lost;
        }
        self.let_go(stage);
        self.takes = settings.turns_into;
    }

    pub(super) fn draw(&mut self, anatomy: &Anatomy, stage: &mut Stage, weapon: usize) {
        let armament = &anatomy.armory[weapon];
        let place = self.holder.pose();
        let (kept, added) = match self.put_away.remove(&weapon) {
            Some(kept) => {
                let added = stage.switch_on_again(&kept.tree, place, &kept.before);
                (kept, added)
            }
            None => (Held::new(weapon, armament), stage.switch_on(&armament.tree, place)),
        };
        let bodies: Vec<BodyId> = added.bodies[armament.node..].iter().copied().flatten().collect();
        let is_own = |shape: &&mut Shape| shape.body.is_some_and(|body| bodies.contains(&body));
        for shape in stage.scene.shapes.iter_mut().filter(is_own) {
            if ![HOLLOW_LAYER, LAYER_OF_LYING_WEAPONS].contains(&shape.layer) {
                shape.layer = self.layer;
            }
        }
        self.held = Some(Held {
            bodies,
            added,
            has_its_zone_on: true,
            endures: armament.endures_damage,
            grasp: None,
            waits_for_the_next_frame: false,
            bullets_left: armament.settings.start_bullets,
            seconds_left: armament.settings.seconds_of_use,
            lasted: 0.0,
            shoots_in: None,
            reach: None,
            shots_fired: 0,
            ..kept
        });
    }

    pub(super) fn go_on_grasping(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let waits = self.held.as_mut().is_some_and(|held| std::mem::take(&mut held.waits_for_the_next_frame));
        if !waits {
            self.grasp_the_weapon(anatomy, stage, seconds);
        }
    }

    fn grasp_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        const WITHIN_REACH: f32 = 0.3;
        const HAND_FORCE: f32 = 50_000.0;
        let Some(held) = self.held.as_ref().filter(|held| held.grasp.is_none()) else { return };
        let (hand, weapon, kind) = (self.body(Limb::RightHand), held.body(), held.weapon);
        if length(position(&stage.scene, hand) - position(&stage.scene, weapon)) > WITHIN_REACH {
            let rotation = self.aim.rotation();
            self.put_the_weapon(anatomy, stage, &Transform { position: self.aim.at(), rotation });
            let from = stage.scene.place_of_the_object(hand).position;
            let toward = position(&stage.scene, weapon) - from;
            accelerate(&mut stage.scene, hand, toward * HAND_FORCE * seconds);
            return;
        }
        let weapon_place = held.object(&self.holder, anatomy.armory[kind].node);
        let grip = weapon_place.holding(held.grip).place();
        let own = &anatomy.tree.nodes[anatomy.nodes[Limb::RightHand as usize]];
        let hand_place = self.put(stage, (hand, own), &grip, anatomy.hand_scale);
        let joint = grasp(hand_place.inverse_point(weapon_place.place().position));
        let tied = stage.tie((hand, &hand_place), Some((weapon, &weapon_place)), &joint);
        if let Some(held) = &mut self.held {
            held.grasp = Some(tied);
        }
    }

    /// The hand goes to the first child of the weapon, and with some weapons of the boss that is what shows the aim.
    pub(super) fn turn_the_grip(&mut self, anatomy: &Anatomy) {
        let rotation = self.aim.rotation();
        if let Some((held, weapon)) = self.held_with_a_grip_that_follows(anatomy) {
            held.grip.rotation = weapon.local(&Transform { rotation, ..Transform::IDENTITY }, UNIT).rotation;
        }
    }

    pub(super) fn move_the_grip(&mut self, anatomy: &Anatomy) {
        let at = self.aim.at();
        if let Some((held, weapon)) = self.held_with_a_grip_that_follows(anatomy) {
            held.grip.position = weapon.inverse_point(at);
        }
    }

    fn held_with_a_grip_that_follows(&mut self, anatomy: &Anatomy) -> Option<(&mut Held, Object)> {
        let held = self.held.as_mut()?;
        let armament = &anatomy.armory[held.weapon];
        let weapon = armament.grip_follows_the_aim.then(|| held.object(&self.holder, armament.node))?;
        Some((held, weapon))
    }

    fn put_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage, place: &Transform) {
        let Some(held) = &mut self.held else { return };
        let node = anatomy.armory[held.weapon].node;
        stage.put(&mut held.tree, self.holder.pose(), &held.added, (node, self.holder.local(place, UNIT)));
    }

    /// The game writes the position first and then the rotation, and the engine takes what it isn't given from the body.
    fn put(&self, stage: &mut Stage, (body, node): (BodyId, &Node), place: &Transform, scale: Vec3) -> Object {
        let object = self.holder.holding_at(place, scale);
        let there = object.place();
        let turned = pose_rotation(stage.scene.bodies[body].pose().rotation);
        stage.scene.place(body, &Transform { position: there.position, rotation: turned });
        let position = stage.scene.bodies[body].pose().position;
        stage.scene.place(body, &Transform { position, rotation: pose_rotation(there.rotation) });
        stage.place_colliders(body, node, &object);
        object
    }

    /// The engine moves the bodies at once, but until its next step the game's objects stand where they were.
    pub(super) fn blink(&self, scene: &mut Scene, by: Vec3) {
        let held = self.held.iter().flat_map(|held| &held.bodies);
        for body in self.bodies.iter().chain(held) {
            let (pose, object) = (scene.bodies[*body].pose(), scene.local_of_the_object(*body));
            scene.place(*body, &Transform { position: pose.position + by, ..pose });
            scene.stored_places.insert(*body, object);
        }
    }

    pub(crate) fn shoot(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(armament) = self.armament(anatomy) else { return };
        let settings = &armament.settings;
        let Some(held) = &mut self.held else { return };
        held.empties_itself = settings.shoots_all_bullets;
        let mut is_lost = false;
        if settings.shots_before_reload != 0 {
            held.shots += 1;
            if held.shots >= settings.shots_before_reload {
                self.fighting.counter = -settings.reload_time;
                (held.shots, held.empties_itself, is_lost) = (0, false, settings.is_lost_on_reload);
            }
        }
        let weapon = held.weapon;
        let mut off = || (self.random.f32() * 2.0 - 1.0) * settings.spread;
        let place = held.object(&self.holder, armament.node);
        let forward = script::turn_vector(place.place().rotation, FORWARD);
        let toward = if settings.shoots_where_aimed {
            self.aim.forward
        } else {
            vec3(0.0, forward.y + off(), forward.z + off())
        };
        let from = armament.muzzle.iter().rev().fold(place, |above, own| above.holding(*own)).place().position;
        self.recoil(anatomy, &mut stage.scene, toward);
        self.fired.push((weapon, [from, toward]));
        self.events.push(Event::Shot { weapon, from: vec3(0.0, from.y, from.z), toward });
        if is_lost {
            self.lose_the_weapon(anatomy, stage);
        }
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
        self.standing.gravity = (self.standing.gravity - lift).clamp(0.0, 1000.0);
    }
}

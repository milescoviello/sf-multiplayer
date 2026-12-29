mod aim;
mod arms;
mod balance;
mod block;
mod brawl;
mod ground;
mod hazard;
mod health;
mod jump;
mod punch;
mod remote;
mod rig;
mod saw;
mod walk;

use std::collections::BTreeMap;

use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::unity::Object;
use sf_physics::{Balance, BodyId, Push, Scene, script};
use sf_stage::Stage;

pub use aim::Aim;
pub use arms::Held;
pub(crate) use arms::in_a_ball;
pub use block::Block;
pub use brawl::Brawl;
pub(crate) use brawl::FIRST_LAYER;
pub use ground::Footing;
pub use health::HealthOptions;
pub use punch::{Fists, Piece};
pub use remote::{PushKind, Report, Stance};
use rig::{DOWN, FORWARD, UP, accelerate, accelerate_spin, length};
pub use walk::Pace;

use crate::anatomy::{Anatomy, Limb};
use crate::loose::{Empty, Loose};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub movement: [f32; 2],
    pub aim: [f32; 2],
    pub jump_pressed: bool,
    pub punch_pressed: bool,
    pub punch_held: bool,
    pub throw_pressed: bool,
    pub block_held: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub seconds: f32,
    pub real_seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Means {
    Punch,
    Throw,
    Shot,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Jumped { off_a_wall: bool },
    Landed(Vec3),
    Stepped,
    Stamped(Vec3),
    Swung(Piece),
    Shot { weapon: usize, from: Vec3, toward: Vec3 },
    SawHit { at: Vec3, normal: Vec3 },
    Dropped { weapon: usize, at: Vec3 },
    Threw { weapon: usize, at: Vec3, toward: Vec3, aim: Vec3 },
    ThrewAway { weapon: usize, at: Vec3, degrees: [f32; 2] },
    BlockStarted,
    Hit { target: usize, damage: f32, kills: bool, means: Means, spatter: Option<(Vec3, Vec3)> },
    Reached { loose: BodyId, weapon: usize },
    Hurt { damage: f32, kills: bool, by: Option<usize> },
    Burned { force: Vec3 },
    FellOut { normal: Vec3, at: Vec3 },
    Struck { with: Piece },
    Clashed { target: usize, at: Vec3, with: Piece },
    Blocked { target: usize, force: Vec3 },
    Deflected { target: usize },
    Opened { spawnable: usize, at: Vec3, degrees: Vec3 },
    Pushed { fighter: usize, limb: Limb, force: Vec3, kind: PushKind },
    Died,
}

#[derive(Clone, Debug)]
struct Drag {
    standing: f32,
    spin_standing: f32,
    frozen: f32,
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub bodies: Vec<BodyId>,
    pub input: Input,
    report: Option<Report>,
    moved: u8,
    has_attacked: bool,
    is_told_to_attack: bool,
    is_disarmed: bool,
    takes: Option<usize>,
    just_blinked_by: Vec3,
    pub(crate) tossed: Option<Loose>,
    pub(crate) emptied: Option<(BodyId, Empty)>,
    pub(crate) lays_weapons_down: bool,
    pub(crate) fired: Vec<(usize, [Vec3; 2])>,
    pub asks_before_throwing: bool,
    pub held: Option<Held>,
    put_away: BTreeMap<usize, Held>,
    throws_toward: Vec3,
    random: fastrand::Rng,
    pub(crate) layer: u8,
    pub footing: Footing,
    pub since_fallen: f32,
    pub is_dead: bool,
    pub looking_right: bool,
    pub gravity: f32,
    pub pace: Pace,
    pub aim: Aim,
    pub block: Block,
    pub fists: Fists,
    pub health: f32,
    pub health_options: HealthOptions,
    pub damager: Option<usize>,
    pub since_spawn: f32,
    pub since_damage: f32,
    since_lava: f32,
    pub weakness: f32,
    pub events: Vec<Event>,
    pub(crate) shakes: Vec<Vec3>,
    pub(crate) holder: Object,
    has_fallen: bool,
    knees_push: bool,
    drags: Vec<Drag>,
    carried: Vec<(BodyId, Transform)>,
}

fn weigh(scene: &mut Scene, body: BodyId) {
    let own = scene.shapes.iter().filter(|shape| shape.body == Some(body));
    let balance = Balance::of(scene.bodies[body].mass, own.map(|shape| (&shape.form, shape.place)));
    scene.bodies[body].set_balance(&balance);
}

/// The engine keeps the inverse of a mass, so even a multiplier of one changes the last digits of some.
fn weigh_again(scene: &mut Scene, body: BodyId, multiplier: f32) {
    let mass = 1.0 / scene.bodies[body].inverse_mass * multiplier;
    (scene.bodies[body].mass, scene.bodies[body].inverse_mass) = (mass, 1.0 / mass);
    weigh(scene, body);
}

impl Fighter {
    pub(super) fn new(anatomy: &Anatomy, bodies: Vec<BodyId>, holder: Object, layer: u8, scene: &mut Scene) -> Self {
        let settings = &anatomy.body_settings;
        let mut drags = Vec::with_capacity(bodies.len());
        for body in &bodies {
            weigh_again(scene, *body, settings.weight_multiplier);
            let body = &mut scene.bodies[*body];
            if body.drag == 0.0 {
                body.drag = settings.drag;
            }
            body.top_spin = settings.max_angular_velocity;
            drags.push(Drag { standing: body.drag, spin_standing: body.spin_drag, frozen: 0.0 });
        }
        let fighter = Self {
            input: Input::default(),
            report: None,
            moved: 0,
            has_attacked: false,
            is_told_to_attack: false,
            is_disarmed: false,
            takes: None,
            just_blinked_by: Vec3::ZERO,
            tossed: None,
            emptied: None,
            lays_weapons_down: true,
            fired: vec![],
            asks_before_throwing: false,
            held: None,
            put_away: BTreeMap::new(),
            throws_toward: FORWARD,
            random: fastrand::Rng::with_seed(u64::from(layer)),
            layer,
            footing: Footing::new(bodies.len(), anatomy.information.since_wall),
            since_fallen: anatomy.information.since_fallen,
            is_dead: false,
            looking_right: anatomy.rotation.looking_right,
            gravity: anatomy.standing.gravity,
            pace: Pace::default(),
            aim: Aim::new(anatomy, holder.clone(), scene.bodies[bodies[Limb::Neck as usize]].pose().position),
            block: Block::default(),
            fists: Fists::default(),
            health: anatomy.health,
            health_options: HealthOptions::default(),
            damager: None,
            since_spawn: 0.0,
            since_damage: 5.0,
            since_lava: 1.0,
            weakness: 1.0,
            events: vec![],
            shakes: vec![],
            has_fallen: false,
            knees_push: true,
            holder,
            bodies,
            drags,
            carried: vec![],
        };
        fighter.keep_the_hip_in_line(scene);
        fighter
    }

    /// The game writes the hip's place anew each frame, and the engine takes no notice unless that changes it.
    fn keep_the_hip_in_line(&self, scene: &mut Scene) {
        let hip = &mut scene.bodies[self.body(Limb::Hip)];
        let Transform { position, rotation } = hip.pose();
        let local = self.holder.inverse_point(position);
        let Vec3 { y, z, .. } = self.holder.point(local);
        let kept = self.holder.inverse_point(vec3(0.0, y, z));
        if kept != local {
            hip.set_pose(&Transform { position: self.holder.point(kept), rotation: rotation.normalized() });
            hip.sleep.disturb();
            scene.body_was_placed(self.body(Limb::Hip));
        }
    }

    fn body(&self, limb: Limb) -> BodyId {
        self.bodies[limb as usize]
    }

    fn turned(&self, scene: &Scene, body: BodyId, direction: Vec3) -> Vec3 {
        script::turn_vector(self.holder.kept(&scene.bodies[body].pose()).rotation, direction)
    }

    pub(super) fn before_the_step(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32, time_scale: f32) {
        const STANDS_FROM_TIME_SCALE: f32 = 0.1;
        self.reach_where_it_was_carried(scene);
        if self.knees_push {
            for (body, force) in &anatomy.knee_forces {
                scene.bodies[self.bodies[*body]].shove(*force, Push::Force);
            }
        }
        if self.is_dead {
            const FOR_GOOD: f32 = -10.0;
            self.since_fallen = FOR_GOOD;
        }
        let head = self.holder.kept(&scene.bodies[self.body(Limb::Head)].pose()).position;
        let head = head - std::mem::replace(&mut self.just_blinked_by, Vec3::ZERO);
        if let Some(at) = self.footing.fixed_step(head, seconds) {
            self.events.push(Event::Landed(at));
            self.shakes.push(DOWN * 0.01);
        }
        self.since_fallen += seconds;
        if time_scale >= STANDS_FROM_TIME_SCALE {
            self.stand(anatomy, scene, seconds);
        }
        self.keep_the_weapon_upright(anatomy, scene);
        self.slow_down_behind_the_block(scene);
        self.footing.forget_old_touches();
    }

    fn stand(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const DUCK_FORCE: f32 = 2000.0;
        const KNEES_PUSH_FOR: f32 = 0.3;
        let standing = &anatomy.standing;
        let stick_up = self.report.map_or(self.input.movement[1], |report| report.stick_up);
        let duck = (stick_up + 0.5).clamp(-1.0, 0.0);
        if let Some(body) = anatomy.duck_limb.filter(|_| !self.is_dead && self.report.is_none()) {
            accelerate(scene, self.bodies[body], UP * 60.0 * seconds * duck * DUCK_FORCE);
        }
        self.knees_push = self.footing.since_grounded < KNEES_PUSH_FOR && self.since_fallen > 0.0;
        if self.footing.is_grounded {
            self.gravity = 0.0;
        } else {
            self.gravity += seconds;
        }
        if self.since_fallen <= 0.0 {
            return;
        }
        for body in &self.bodies {
            accelerate(scene, *body, DOWN * seconds * self.gravity * standing.gravity_force_multiplier);
        }
        if self.footing.is_grounded {
            let duck = if self.is_dead { 0.0 } else { duck * 2.0 };
            self.lift(anatomy, scene, duck, seconds);
        }
    }

    fn lift(&self, anatomy: &Anatomy, scene: &mut Scene, duck: f32, seconds: f32) {
        const KEEPS_MOVING: f64 = 100.0;
        let standing = &anatomy.standing;
        let height = self.footing.head_to_ground - duck;
        let mut force = sf_maps::evaluate(&standing.stand_force_curve, height) * standing.stand_force_multiplier;
        if self.since_fallen < 1.0 {
            force *= sf_maps::evaluate(&standing.get_up_curve, self.since_fallen);
        }
        for (body, multiplier) in &anatomy.lifted {
            let body = self.bodies[*body];
            let speed = length(scene.bodies[body].velocity);
            let lift = (f64::from(force) + KEEPS_MOVING * f64::from(speed)) as f32;
            accelerate(scene, body, UP * lift * *multiplier * seconds);
        }
    }

    pub(super) fn every_frame(&mut self, anatomy: &Anatomy, stage: &mut Stage, moment: Moment, acts: bool) {
        let Moment { seconds, real_seconds } = moment;
        if self.is_disarmed {
            self.drop_the_weapon(anatomy, stage);
        }
        if self.since_fallen >= 0.0 {
            self.fists.pass(seconds);
            self.hold_the_hands_up(&mut stage.scene, seconds);
            self.hold_the_weapon(anatomy, &mut stage.scene, seconds);
            self.throws_toward = self.aim.throws_toward(self.armament(anatomy).map(|armament| &armament.settings));
        }

        self.turn(anatomy, &mut stage.scene, seconds);
        self.has_fallen = if self.has_fallen { self.since_fallen <= 0.0 } else { self.since_fallen < 0.0 };
        if acts && !self.is_dead {
            self.act(anatomy, stage, seconds);
        }
        self.pass_the_weapon(anatomy, stage, seconds);
        self.switch_the_zone(anatomy, stage);
        self.spin_the_barrel(anatomy, stage, seconds);
        self.update_saw(anatomy, stage, seconds);
        self.hold_the_bow(anatomy, stage);
        self.turn_the_grip(anatomy);
        let scene = &mut stage.scene;
        self.pace_the_legs(anatomy, scene, seconds);
        self.balance(anatomy, scene, seconds);
        self.pass_the_health(anatomy, scene, seconds, acts);
        self.block.pass(seconds);
        self.settle_drags(scene, seconds, real_seconds);
        self.shoot_after_the_delay(anatomy, stage, seconds);
        self.take_what_it_wants(anatomy, stage);
        self.grasp_the_weapon(anatomy, stage, seconds);
        self.keep_the_hip_in_line(&mut stage.scene);
        self.move_the_grip(anatomy);
        self.carry_the_aim(&stage.scene);
    }

    fn act(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        if let Some(report) = self.report {
            self.act_as_told(anatomy, &report, stage, seconds);
            return;
        }
        let input = &std::mem::take(&mut self.input);
        self.input = Input { jump_pressed: false, punch_pressed: false, throw_pressed: false, ..*input };
        self.pace.is_walking = false;
        self.take_aim(anatomy, input, seconds);
        self.use_hands(anatomy, input, stage);
        self.jump(anatomy, input, &mut stage.scene);
        self.walk(anatomy, input, &mut stage.scene, seconds);
        if input.throw_pressed {
            self.throw(anatomy, stage);
        }
    }

    fn use_hands(&mut self, anatomy: &Anatomy, input: &Input, stage: &mut Stage) {
        let settings = self.armament(anatomy).map(|armament| &armament.settings);
        if let Some(held) = self.held.as_mut().filter(|_| settings.is_some_and(|settings| settings.is_energy_based)) {
            held.is_active = input.punch_held;
            self.has_attacked = input.punch_held;
            return;
        }
        if input.punch_pressed || (input.punch_held && settings.is_some_and(|settings| settings.full_auto)) {
            self.attack(anatomy, stage);
        }
        self.guard(input);
    }

    fn turn(&self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const FAR_AHEAD: f32 = 10.0;
        let hip = self.body(Limb::Hip);
        let ahead = if self.looking_right { FORWARD * FAR_AHEAD } else { -(FORWARD * FAR_AHEAD) };
        let at = scene.bodies[hip].pose();
        let stands_at = at.position - self.just_blinked_by;
        let own = self.holder.holding_at(&Transform { position: stands_at, ..at }, anatomy.hip_scale);
        let across = own.inverse_point(at.position + ahead).x;
        accelerate_spin(scene, hip, UP * seconds * anatomy.rotation.rotation_force * -across);
    }

    pub(crate) fn freeze(&mut self, limb: Limb) {
        const DRAG: f32 = 80.0;
        self.drags[limb as usize].frozen += DRAG;
    }

    pub fn thaw(&mut self) {
        self.drags.iter_mut().for_each(|drag| drag.frozen = 0.0);
    }

    fn settle_drags(&mut self, scene: &mut Scene, seconds: f32, real_seconds: f32) {
        const THAWS_PER_SECOND: f32 = 25.0;
        const PER_SECOND: f32 = 5.0;
        let toward = |now: f32, wanted: f32| script::lerp(now, wanted, real_seconds * PER_SECOND);
        for (body, drag) in self.bodies.iter().zip(&mut self.drags) {
            let body = &mut scene.bodies[*body];
            let standing = [drag.standing + drag.frozen, drag.spin_standing + drag.frozen];
            let [wanted, spin_wanted] = if self.has_fallen { [0.0; 2] } else { standing };
            drag.frozen = if drag.frozen > 0.0 { drag.frozen - seconds * THAWS_PER_SECOND } else { 0.0 };
            (body.drag, body.spin_drag) = (toward(body.drag, wanted), toward(body.spin_drag, spin_wanted));
        }
    }
}

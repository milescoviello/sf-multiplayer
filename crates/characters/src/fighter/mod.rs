mod aim;
mod balance;
mod block;
mod brawl;
mod ground;
mod health;
mod punch;
mod rig;
mod walk;

use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::unity::{Object, pose_rotation, stored_rotation, turned_back};
use sf_physics::{Balance, BodyId, Scene};

pub use aim::Aim;
pub use block::Block;
pub use brawl::Brawl;
pub use ground::Footing;
pub use punch::Fists;
use rig::{DOWN, FORWARD, UP, accelerate, accelerate_spin, change_velocity, length};
pub use walk::Pace;

use crate::anatomy::{Anatomy, Limb};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub movement: [f32; 2],
    pub aim: [f32; 2],
    pub jump_pressed: bool,
    pub punch_pressed: bool,
    pub block_held: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub seconds: f32,
    pub real_seconds: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Jumped { off_a_wall: bool },
    Landed(Vec3),
    Stepped,
    Swung(Limb),
    BlockStarted,
    Hit { target: usize, damage: f32, at: Vec3, toward: Vec3 },
    Clashed { target: usize, at: Vec3 },
    Blocked { target: usize },
    Died,
}

#[derive(Clone, Debug)]
struct Drag {
    standing: f32,
    spin_standing: f32,
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub bodies: Vec<BodyId>,
    pub input: Input,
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
    pub since_spawn: f32,
    pub since_damage: f32,
    pub weakness: f32,
    pub events: Vec<Event>,
    holder: Object,
    has_fallen: bool,
    knees_push: bool,
    drags: Vec<Drag>,
}

/// The engine keeps the inverse of a mass, so even a multiplier of one changes the last digits of some.
fn weigh_again(scene: &mut Scene, body: BodyId, multiplier: f32) {
    let mass = 1.0 / scene.bodies[body].inverse_mass * multiplier;
    let own = scene.shapes.iter().filter(|shape| shape.body == Some(body));
    let balance = Balance::of(mass, own.map(|shape| (shape.form, shape.place)));
    scene.bodies[body].inverse_mass = 1.0 / mass;
    scene.bodies[body].set_balance(&balance);
}

impl Fighter {
    pub(super) fn new(anatomy: &Anatomy, bodies: Vec<BodyId>, holder: Object, scene: &mut Scene) -> Self {
        let settings = &anatomy.body_settings;
        let mut drags = Vec::with_capacity(bodies.len());
        for body in &bodies {
            weigh_again(scene, *body, settings.weight_multiplier);
            let body = &mut scene.bodies[*body];
            if body.drag == 0.0 {
                body.drag = settings.drag;
            }
            body.top_spin = settings.max_angular_velocity;
            drags.push(Drag { standing: body.drag, spin_standing: body.spin_drag });
        }
        let fighter = Self {
            holder,
            input: Input::default(),
            footing: Footing::new(bodies.len(), anatomy.information.since_wall),
            since_fallen: anatomy.information.since_fallen,
            is_dead: false,
            looking_right: anatomy.rotation.looking_right,
            gravity: anatomy.standing.gravity,
            pace: Pace::default(),
            aim: Aim::new(anatomy, scene.bodies[bodies[Limb::Neck as usize]].pose().position),
            block: Block::default(),
            fists: Fists::default(),
            health: anatomy.health,
            since_spawn: 0.0,
            since_damage: 5.0,
            weakness: 1.0,
            events: vec![],
            has_fallen: false,
            knees_push: true,
            bodies,
            drags,
        };
        fighter.keep_the_hip_in_line(scene);
        fighter
    }

    /// The game writes the hip's place anew each frame, which rounds it through its parents and stops it from sleeping.
    fn keep_the_hip_in_line(&self, scene: &mut Scene) {
        let hip = &mut scene.bodies[self.body(Limb::Hip)];
        let Transform { position: Vec3 { y, z, .. }, rotation } = hip.pose();
        let round = |place: Vec3| self.holder.point(self.holder.inverse_point(place));
        let position = round(vec3(0.0, round(vec3(0.0, y, z)).y, z));
        hip.set_pose(&Transform { position, rotation: pose_rotation(rotation) });
        hip.sleep.disturb();
    }

    fn body(&self, limb: Limb) -> BodyId {
        self.bodies[limb as usize]
    }

    pub(super) fn before_the_step(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        if self.knees_push {
            for (body, force) in &anatomy.knee_forces {
                scene.bodies[self.bodies[*body]].add_force(*force);
            }
        }
        if self.is_dead {
            const FOR_GOOD: f32 = -10.0;
            self.since_fallen = FOR_GOOD;
        }
        let head = self.body(Limb::Head);
        self.events.extend(self.footing.fixed_step(scene, head, seconds).map(Event::Landed));
        self.since_fallen += seconds;
        self.stand(anatomy, scene, seconds);
        self.slow_down_behind_the_block(scene);
        self.footing.forget_old_touches();
    }

    fn stand(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const DUCK_FORCE: f32 = 2000.0;
        const KNEES_PUSH_FOR: f32 = 0.3;
        let standing = &anatomy.standing;
        let duck = (self.input.movement[1] + 0.5).clamp(-1.0, 0.0);
        if let Some(body) = anatomy.duck_limb.filter(|_| !self.is_dead) {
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

    pub(super) fn every_frame(&mut self, anatomy: &Anatomy, scene: &mut Scene, moment: Moment) {
        let Moment { seconds, real_seconds } = moment;
        if self.since_fallen >= 0.0 {
            self.fists.pass(seconds);
            self.hold_the_hands_up(scene, seconds);
        }
        self.turn(anatomy, scene, seconds);
        self.has_fallen = if self.has_fallen { self.since_fallen <= 0.0 } else { self.since_fallen < 0.0 };
        if !self.is_dead {
            self.act(anatomy, scene, seconds);
        }
        self.pace_the_legs(anatomy, scene, seconds);
        self.balance(anatomy, scene, seconds);
        self.pass_the_health(anatomy, scene, seconds);
        self.block.pass(seconds);
        self.settle_drags(scene, real_seconds);
        self.keep_the_hip_in_line(scene);
        self.carry_the_aim(anatomy, scene);
    }

    fn act(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        let input = &self.input.clone();
        self.pace.is_walking = false;
        self.take_aim(input);
        if input.punch_pressed {
            self.attack();
        }
        self.guard(input);
        self.jump(anatomy, input, scene);
        self.walk(anatomy, input, scene, seconds);
    }

    fn turn(&self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const FAR_AHEAD: f32 = 10.0;
        let hip = self.body(Limb::Hip);
        let ahead = if self.looking_right { FORWARD * FAR_AHEAD } else { -(FORWARD * FAR_AHEAD) };
        let at = scene.bodies[hip].pose();
        let across = turned_back(stored_rotation(at.rotation), (at.position + ahead) - at.position).x;
        let across = across * anatomy.inverse_hip_width;
        accelerate_spin(scene, hip, UP * seconds * anatomy.rotation.rotation_force * -across);
    }

    fn jump(&mut self, anatomy: &Anatomy, input: &Input, scene: &mut Scene) {
        const STILL_GROUNDED: f32 = 0.2;
        const BETWEEN_JUMPS: f32 = 0.3;
        const FROM_A_WALL: [f32; 2] = [0.75, 0.85];
        let near = self.footing.since_grounded < STILL_GROUNDED || self.footing.since_wall < STILL_GROUNDED;
        if !input.jump_pressed || !near || self.since_fallen <= 0.0 || self.footing.since_jumped <= BETWEEN_JUMPS {
            return;
        }
        if self.footing.since_wall > self.footing.since_grounded {
            self.footing.wall_normal = Vec3::ZERO;
        }
        (self.footing.since_grounded, self.footing.since_wall, self.footing.since_jumped) = (1.0, 1.0, 0.0);
        let movement = &anatomy.movement;
        self.gravity = movement.jump_time * 0.5;
        let wall = self.footing.wall_normal;
        self.events.push(Event::Jumped { off_a_wall: wall != Vec3::ZERO });
        for body in &self.bodies {
            scene.bodies[*body].velocity.y = 0.0;
            if wall == Vec3::ZERO {
                change_velocity(scene, *body, UP * movement.jump_force_multiplier);
            } else {
                change_velocity(scene, *body, wall * movement.jump_force_multiplier * FROM_A_WALL[0]);
                change_velocity(scene, *body, UP * movement.jump_force_multiplier * FROM_A_WALL[1]);
            }
        }
    }

    fn settle_drags(&self, scene: &mut Scene, real_seconds: f32) {
        const PER_SECOND: f32 = 5.0;
        let toward = |now: f32, wanted: f32| now + (wanted - now) * (real_seconds * PER_SECOND).clamp(0.0, 1.0);
        for (body, drag) in self.bodies.iter().zip(&self.drags) {
            let body = &mut scene.bodies[*body];
            let [wanted, spin_wanted] = if self.has_fallen { [0.0; 2] } else { [drag.standing, drag.spin_standing] };
            (body.drag, body.spin_drag) = (toward(body.drag, wanted), toward(body.spin_drag, spin_wanted));
        }
    }
}

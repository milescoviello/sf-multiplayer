mod aim;
mod arms;
mod block;
mod brawl;
mod hazard;
mod health;
mod punch;
mod remote;
pub(crate) mod rig;
mod saw;

use std::collections::BTreeMap;

use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::unity::Object;
use sf_physics::{Balance, BodyId, Push, Scene};
use sf_stage::Stage;

pub use aim::Aim;
pub use arms::Held;
pub(crate) use arms::in_a_ball;
pub use block::Block;
pub use brawl::Brawl;
pub(crate) use brawl::FIRST_LAYER;
pub use health::HealthOptions;
pub use punch::{Fists, Piece};
pub use remote::{PushKind, Report, Stance};
use rig::FORWARD;

use crate::anatomy::{Anatomy, Limb};
use crate::controller::Controller;
use crate::loose::{Empty, Loose};
use crate::{
    CharacterInformation, CheckForGroundCollision, GrabHandler, Movement, RigidbodySettings, Rotation, Standing,
    StepController,
};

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

#[derive(Clone, Copy, Debug)]
pub(crate) struct Statics {
    pub time_scale: f32,
    pub is_paused: bool,
    pub is_typing: bool,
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
pub struct Fighter {
    pub bodies: Vec<BodyId>,
    pub input: Input,
    pub controller: Controller,
    pub grab_handler: GrabHandler,
    pub info: CharacterInformation,
    pub movement: Movement,
    pub standing: Standing,
    pub rotation: Rotation,
    pub step_controller: StepController,
    pub rigidbody_settings: RigidbodySettings,
    has_attacked: bool,
    is_told_to_attack: bool,
    is_disarmed: bool,
    takes: Option<usize>,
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
    pub shakes: Vec<Vec3>,
    pub(crate) holder: Object,
}

pub(crate) fn weigh(scene: &mut Scene, body: BodyId) {
    let own = scene.shapes.iter().filter(|shape| shape.body == Some(body));
    let balance = Balance::of(scene.bodies[body].mass, own.map(|shape| (&shape.form, shape.place)));
    scene.bodies[body].set_balance(&balance);
}

impl Fighter {
    pub(super) fn new(anatomy: &Anatomy, bodies: Vec<BodyId>, holder: Object, layer: u8, scene: &mut Scene) -> Self {
        let mut rigidbody_settings = anatomy.rigidbody_settings.clone();
        rigidbody_settings.start(&bodies, scene);
        let mut info = anatomy.information.clone();
        info.start(bodies.len());
        let fighter = Self {
            input: Input::default(),
            controller: Controller::default(),
            grab_handler: anatomy.grab_handler.clone(),
            info,
            movement: anatomy.movement.clone(),
            standing: anatomy.standing.clone(),
            rotation: anatomy.rotation.clone(),
            step_controller: anatomy.step_controller.clone(),
            rigidbody_settings,
            has_attacked: false,
            is_told_to_attack: false,
            is_disarmed: false,
            takes: None,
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
            holder,
            bodies,
        };
        fighter.keep_the_hip_in_line(scene);
        fighter
    }

    /// The game writes the hip's place anew each frame, and the engine takes no notice unless that changes it.
    fn keep_the_hip_in_line(&self, scene: &mut Scene) {
        let hip = self.body(Limb::Hip);
        let local = scene.local_of_the_object(hip).position;
        let Vec3 { y, z, .. } = self.holder.point(local);
        let kept = self.holder.inverse_point(vec3(0.0, y, z));
        if kept != local {
            let body = &mut scene.bodies[hip];
            let rotation = body.pose().rotation.normalized();
            body.set_pose(&Transform { position: self.holder.point(kept), rotation });
            body.sleep.disturb();
            scene.start_smoothing_over(hip);
            scene.body_was_placed(hip);
            if let Some(object) = scene.stored_places.get_mut(&hip) {
                object.position = kept;
            }
        }
    }

    pub(crate) fn body(&self, limb: Limb) -> BodyId {
        self.bodies[limb as usize]
    }

    pub(crate) fn movement_multiplier(&self, anatomy: &Anatomy) -> f32 {
        self.armament(anatomy).map_or(1.0, |armament| armament.settings.movement_multiplier)
    }

    pub(super) fn before_the_step(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32, statics: Statics) {
        if self.standing.are_knee_forces_enabled {
            for (body, force) in &anatomy.knee_forces {
                scene.bodies[self.bodies[*body]].shove(*force, Push::Force);
            }
        }
        let head = scene.place_of_the_object(self.body(Limb::Head)).position;
        CharacterInformation::fixed_update(self, head, seconds);
        Movement::fixed_update(self, anatomy, scene, seconds);
        Standing::fixed_update(self, scene, seconds, statics);
        self.keep_the_weapon_upright(anatomy, scene);
        self.slow_down_behind_the_block(scene);
        self.info.ground_checkers.iter_mut().for_each(CheckForGroundCollision::fixed_update);
    }

    pub(super) fn every_frame(
        &mut self,
        anatomy: &Anatomy,
        stage: &mut Stage,
        moment: Moment,
        acts: bool,
        is_typing: bool,
    ) {
        let Moment { seconds, real_seconds } = moment;
        if self.is_disarmed {
            self.drop_the_weapon(anatomy, stage);
        }
        if self.info.since_fallen >= 0.0 {
            self.fists.pass(seconds);
            self.hold_the_hands_up(&mut stage.scene, seconds);
            self.hold_the_weapon(anatomy, &mut stage.scene, seconds);
            self.throws_toward = self.aim.throws_toward(self.armament(anatomy).map(|armament| &armament.settings));
        }

        Rotation::update(self, anatomy, &mut stage.scene, seconds);
        RigidbodySettings::update(self);
        if acts && !self.info.is_dead {
            self.attack_as_told(anatomy, stage);
            Controller::update(self, anatomy, stage, seconds, is_typing);
        }
        self.pass_the_weapon(anatomy, stage, seconds);
        self.switch_the_zone(anatomy, stage);
        self.spin_the_barrel(anatomy, stage, seconds);
        self.update_saw(anatomy, stage, seconds);
        self.hold_the_bow(anatomy, stage);
        self.turn_the_grip(anatomy);
        let scene = &mut stage.scene;
        StepController::update(self, scene, seconds);
        anatomy.balance.update(self, scene, seconds);
        self.pass_the_health(anatomy, scene, seconds, acts);
        self.block.pass(seconds);
        for (drag, body) in self.rigidbody_settings.drag_handlers.iter_mut().zip(&self.bodies) {
            drag.update(&mut scene.bodies[*body], seconds, real_seconds);
        }
        self.shoot_after_the_delay(anatomy, stage, seconds);
        self.take_what_it_wants(anatomy, stage);
        self.go_on_grasping(anatomy, stage, seconds);
        self.keep_the_hip_in_line(&mut stage.scene);
        self.move_the_grip(anatomy);
    }

    pub(crate) fn use_hands(&mut self, anatomy: &Anatomy, input: &Input, stage: &mut Stage) {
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

    pub(crate) fn freeze(&mut self, limb: Limb) {
        const DRAG: f32 = 80.0;
        self.rigidbody_settings.drag_handlers[limb as usize].extra_drag += DRAG;
    }

    pub fn thaw(&mut self) {
        self.rigidbody_settings.drag_handlers.iter_mut().for_each(|drag| drag.extra_drag = 0.0);
    }
}

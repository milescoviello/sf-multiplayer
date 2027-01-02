mod aim;
pub(crate) mod arms;
pub(crate) mod brawl;
mod remote;
pub(crate) mod rig;
mod saw;

use std::collections::BTreeMap;

use sf_maps::UnityRandom;
use sf_physics::math::{Transform, Vec3};
use sf_physics::unity::Object;
use sf_physics::{Balance, BodyId, Push, Scene};
use sf_stage::{Added, Frame, Stage};

pub use aim::Aim;
pub use arms::Held;
pub(crate) use brawl::FIRST_LAYER;
pub use brawl::{Brawl, Underway};
pub use remote::{FightingState, PushKind, Report};

use crate::anatomy::{Anatomy, Limb};
use crate::block_animation::BlockAnimation;
use crate::block_handler::BlockHandler;
use crate::body_part::BodyPart;
use crate::character_stats::CharacterStats;
use crate::controller::Controller;
use crate::fighting::Rig;
use crate::health_handler::{DamageType, HealthHandler, HealthOptions};
use crate::loose::{Emptied, Loose};
use crate::movement::accelerations;
use crate::one_shot::OneShot;
use crate::set_color_when_damaged::SetColorWhenDamaged;
use crate::set_movement_ability::SetMovementAbility;
use crate::stay_in_dimension::StayInDimension;
use crate::weapon::Fired;
use crate::wings::Wings;
use crate::{
    AI, CharacterInformation, CheckForGroundCollision, Fighting, GrabHandler, Movement, PunchForce, RemoveAI,
    RigidbodySettings, Rotation, Standing, StepController, Weapon,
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
    pub is_keyboard: bool,
    pub mouse: Option<[f32; 2]>,
}

impl Input {
    #[must_use]
    pub fn without_new_presses(self) -> Self {
        Self { jump_pressed: false, punch_pressed: false, throw_pressed: false, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Limb(Limb),
    Weapon,
}

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub seconds: f32,
    pub real_seconds: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Statics {
    pub time_scale: f32,
    pub time: f32,
    pub is_paused: bool,
    pub is_typing: bool,
    pub is_network_match: bool,
    pub is_play_testing: bool,
    pub can_die: bool,
    pub health: HealthOptions,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PlayedOneShot(OneShot),
    Jumped { off_a_wall: bool },
    Landed(Vec3),
    Stamped(Vec3),
    Swung { at: Vec3, toward: Vec3 },
    LeftATrail,
    Shot { weapon: usize, from: Vec3, toward: Vec3 },
    SawHit { at: Vec3, normal: Vec3 },
    Dropped { weapon: usize, at: Vec3 },
    Threw { weapon: usize, at: Vec3, toward: Vec3, aim: Vec3 },
    ThrewAway { weapon: usize, at: Vec3, degrees: [f32; 2] },
    Bled { at: Vec3, toward: Vec3, speed: f32, drops: i32 },
    Reached { loose: BodyId, weapon: usize },
    UnitWasDamaged { damage: f32, killing_blow: bool, dmg_type: DamageType, particles_toward: Option<Vec3> },
    WonWithRicochet,
    Burned { force: Vec3 },
    FellOut { normal: Vec3, at: Vec3 },
    Clashed { target: usize, sparks: Vec<Vec3> },
    Blocked { target: usize, force: Vec3 },
    Deflected { target: usize },
    Opened { spawnable: usize, at: Vec3, degrees: Vec3 },
    Pushed { fighter: usize, limb: Limb, force: Vec3, kind: PushKind, delays_syncing: bool },
    Died,
    LeftTheHoard,
    ExitedPlayMode,
    BecameTheBoss,
    PhaseBegan,
    Counts { digit: usize },
}

#[derive(Clone, Debug)]
pub struct Fighter {
    pub bodies: Vec<BodyId>,
    pub is_active: bool,
    pub input: Input,
    pub controller: Controller,
    pub ai: Option<AI>,
    pub remove_ai: Option<RemoveAI>,
    pub grab_handler: GrabHandler,
    pub info: CharacterInformation,
    pub movement: Movement,
    pub standing: Standing,
    pub rotation: Rotation,
    pub step_controller: StepController,
    pub rigidbody_settings: RigidbodySettings,
    told: Option<FightingState>,
    pub(crate) is_disarmed: bool,
    pub(crate) takes: Option<usize>,
    pub(crate) tossed: Option<Loose>,
    pub(crate) emptied: Option<(Emptied, (usize, Added))>,
    pub(crate) fired: Vec<Fired>,
    pub(crate) frame: Frame,
    pub random_at_its_death: Option<UnityRandom>,
    pub held: Option<Held>,
    pub hand_before_the_grab: Option<Transform>,
    pub(crate) is_held_still: bool,
    pub(crate) put_away: BTreeMap<usize, Held>,
    pub(crate) own_layer: u8,
    pub(crate) layer: u8,
    pub aim: Aim,
    pub fighting: Fighting,
    pub block_handler: BlockHandler,
    pub block_animation: BlockAnimation,
    punch_forces: Vec<Option<PunchForce>>,
    pub health_handler: HealthHandler,
    pub stats: CharacterStats,
    pub movement_ability: SetMovementAbility,
    pub set_color_when_damaged: SetColorWhenDamaged,
    pub(crate) body_parts: Vec<BodyPart>,
    pub events: Vec<Event>,
    pub shakes: Vec<Vec3>,
    pub holder: Object,
}

pub(crate) fn weigh(scene: &mut Scene, body: BodyId) {
    let shapes = scene.shapes_of(body).iter().map(|shape| &scene.shapes[*shape]);
    let own = shapes.filter(|shape| !shape.is_trigger);
    let balance = Balance::of(scene.bodies[body].mass, own.map(|shape| (&shape.form, shape.place)));
    let place = scene.bodies[body].pose();
    scene.weigh(body, &balance, &place);
}

impl Fighter {
    pub(super) fn new(anatomy: &Anatomy, bodies: Vec<BodyId>, holder: Object, layer: u8, scene: &mut Scene) -> Self {
        let mut rigidbody_settings = anatomy.rigidbody_settings.clone();
        rigidbody_settings.start(&bodies, scene);
        let mut info = anatomy.information.clone();
        info.start(bodies.len());
        let mut fighter = Self {
            is_active: true,
            input: Input::default(),
            controller: Controller::default(),
            ai: None,
            remove_ai: None,
            grab_handler: anatomy.grab_handler.clone(),
            info,
            movement: anatomy.movement.clone(),
            standing: anatomy.standing.clone(),
            rotation: anatomy.rotation.clone(),
            step_controller: anatomy.step_controller.clone(),
            rigidbody_settings,
            told: None,
            is_disarmed: false,
            takes: None,
            tossed: None,
            emptied: None,
            fired: vec![],
            frame: Frame::of(0.0),
            random_at_its_death: None,
            held: None,
            hand_before_the_grab: None,
            is_held_still: false,
            put_away: BTreeMap::new(),
            own_layer: layer,
            layer,
            aim: Aim::new(anatomy, holder.clone(), scene.bodies[bodies[Limb::Neck as usize]].pose().position),
            fighting: anatomy.fighting.clone(),
            block_handler: anatomy.block_handler,
            block_animation: BlockAnimation::default(),
            punch_forces: anatomy.punch_forces.clone(),
            health_handler: anatomy.health_handler.clone(),
            stats: CharacterStats::default(),
            movement_ability: anatomy.movement_ability.clone(),
            set_color_when_damaged: SetColorWhenDamaged::default(),
            body_parts: anatomy.body_parts.clone(),
            events: vec![],
            shakes: vec![],
            holder,
            bodies,
        };
        fighter.movement_ability.boss_health.attach_boss(&fighter.health_handler);
        fighter
    }

    pub(crate) fn body(&self, limb: Limb) -> BodyId {
        self.bodies[limb as usize]
    }

    pub(crate) fn movement_multiplier(&self, anatomy: &Anatomy) -> f32 {
        self.armament(anatomy).map_or(1.0, |armament| armament.settings.movement_multiplier)
    }

    pub(super) fn before_the_step(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32, statics: Statics) {
        let scene = &mut stage.scene;
        if self.standing.are_knee_forces_enabled {
            for (body, force) in &anatomy.knee_forces {
                scene.bodies[self.bodies[*body]].shove(*force, Push::Force);
            }
        }
        let head = scene.place_of_the_object(self.body(Limb::Head)).position;
        CharacterInformation::fixed_update(self, &mut stage.random, head, seconds);
        Standing::fixed_update(self, scene, seconds, statics);
        Movement::fixed_update(self, anatomy, seconds, &mut accelerations(scene));
        self.keep_the_weapon_upright(anatomy, scene);
        Fighting::fixed_update(self, scene);
        Wings::fixed_update(self, scene);
        let torso = self.body(Limb::Torso);
        self.grab_handler.fixed_update(&mut self.info, (scene, torso), seconds);
        self.info.ground_checkers.iter_mut().for_each(CheckForGroundCollision::fixed_update);
    }

    /// `NetworkPlayer` updates between these two halves: what it hears counts for the `Controller` of the same frame.
    pub(super) fn update_up_to_the_controller(
        &mut self,
        anatomy: &Anatomy,
        stage: &mut Stage,
        frame: Frame,
        acts: bool,
    ) {
        let Frame { seconds, .. } = frame;
        self.frame = frame;
        self.hand_before_the_grab = None;
        if let Some(held) = &mut self.held {
            held.has_just_come_on = false;
            Weapon::begin_a_frame(held, anatomy, seconds);
        }
        if self.is_disarmed {
            Fighting::drop_weapon(self, anatomy, stage);
        }
        Fighting::update(self, anatomy, &mut stage.scene, seconds);
        self.punch_forces.iter_mut().flatten().for_each(|own| own.update(seconds));
        self.held.iter_mut().flat_map(|held| &mut held.punch_forces).for_each(|(_, own)| own.update(seconds));
        Rotation::update(self, anatomy, &mut stage.scene, seconds);
        RigidbodySettings::update(self);
        self.do_as_told(anatomy, stage, acts);
    }

    pub(super) fn update_from_the_controller_on(
        &mut self,
        anatomy: &Anatomy,
        stage: &mut Stage,
        Moment { seconds, real_seconds }: Moment,
        acts: bool,
        statics: &Statics,
    ) {
        if acts && !self.info.is_dead {
            Controller::update(self, anatomy, stage, seconds, statics.is_typing);
        }
        StepController::update(self, &stage.scene, seconds);
        anatomy.balance.update(self, &mut stage.scene, seconds);
        HealthHandler::update(self, anatomy, stage, statics, seconds);
        self.block_handler.update(&mut self.block_animation, self.aim.forward, seconds);
        for (drag, body) in self.rigidbody_settings.drag_handlers.iter_mut().zip(&self.bodies) {
            drag.update(&mut stage.scene.bodies[*body], seconds, real_seconds);
        }
        self.set_color_when_damaged.update(&self.health_handler);
        self.update_the_bar(seconds);
        Wings::update(self, &stage.scene, seconds);
        if let Some(weapon) = self.takes.take() {
            Fighting::pick_up_weapon(self, anatomy, stage, weapon, seconds);
        }
    }

    pub(super) fn resume_coroutines(&mut self, anatomy: &Anatomy, stage: &mut Stage, realtime_seconds: f32) {
        Weapon::shoot_after_delay(self, anatomy, stage);
        StepController::play_step_sound(self, &mut stage.random);
        HealthHandler::wait_then_exit_play_mode(self);
        let shown = self.movement_ability.boss_timer.count_down(&mut stage.random, realtime_seconds);
        self.events.extend(shown.into_iter().map(|digit| Event::Counts { digit }));
    }

    pub(super) fn end_of_frame(&mut self) {
        let frame = self.frame;
        if let Some(held) = &mut self.held {
            let spikes = held.saw.iter_mut().flat_map(|saw| &mut saw.spikes);
            held.parts.iter_mut().chain(spikes).for_each(|part| part.end_of_frame(frame));
        }
    }

    /// Unity updates what is switched on during the updates of a frame only from the next frame on.
    pub(super) fn update_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let updates: [fn(&mut Self, &Anatomy, &mut Stage, f32); 7] = [
            Weapon::update,
            |own, anatomy, stage, _| own.switch_the_zone(anatomy, stage),
            Self::spin_the_barrel,
            Self::update_saw,
            |own, anatomy, stage, _| own.hold_the_bow(anatomy, stage),
            |own, anatomy, _, _| own.turn_the_grip(anatomy),
            |own, anatomy, _, _| own.update_the_timer(anatomy),
        ];
        for update in updates {
            if self.held.as_ref().is_some_and(|held| !held.has_just_come_on) {
                update(self, anatomy, stage, seconds);
            }
        }
    }

    fn update_the_bar(&mut self, seconds: f32) {
        let is_shown = self.movement_ability.shows_the_bar();
        self.movement_ability.boss_health.update(&self.health_handler, is_shown, seconds);
    }

    fn update_the_timer(&mut self, anatomy: &Anatomy) {
        let boss_timer = &mut self.movement_ability.boss_timer;
        let Some(held) = self.held.as_ref().filter(|_| boss_timer.is_active) else { return };
        boss_timer.update(&anatomy.armory[held.weapon].settings, held, self.fighting.counter);
    }

    pub(super) fn late_update(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        self.fighting.grabs.iter_mut().for_each(|grab| grab.waits_for_the_next_frame = false);
        let parts = self.body_parts.iter_mut().chain(self.held.iter_mut().filter_map(|held| held.body_part.as_mut()));
        for part in parts {
            part.start(&self.health_handler);
            part.late_update(&self.health_handler);
        }
        StayInDimension::OF_THE_HIP.late_update(self, anatomy, stage);
        if self.movement_ability.ability.is_some() {
            let torso = stage.scene.place_of_the_object(self.body(Limb::Torso)).position;
            self.movement_ability.wings.late_update(torso);
        }
        self.carry_the_aim(&stage.scene);
        if let Some(held) = &mut self.held
            && let Some((saw, state)) = anatomy.armory[held.weapon].saw.as_ref().zip(held.saw.as_mut())
        {
            let followed = stage.scene.place_of_the_object(self.bodies[saw.follow]).position;
            state.late_update(saw, stage, &self.holder, followed);
        }
    }

    pub fn revive(&mut self) {
        const HEALTH: f32 = 100.0;
        const UP_ALREADY: f32 = 2.0;
        (self.health_handler.health, self.health_handler.since_spawn) = (HEALTH, 0.0);
        self.info.is_dead &= self.health_handler.first_death_flag;
        self.info.since_fallen = UP_ALREADY;
        self.grab_handler.end_grab(&mut self.info);
        self.controller.damager = None;
    }

    pub(crate) fn body_of(&self, rig: Rig) -> Option<BodyId> {
        match rig {
            Rig::Limb(limb) => Some(self.body(limb)),
            Rig::Weapon(weapon) => self.held.as_ref().filter(|held| held.weapon == weapon).map(Held::body),
        }
    }

    pub(crate) fn first_punch_force(&self) -> Option<&PunchForce> {
        self.punch_forces.iter().flatten().next()
    }

    pub(crate) fn punch_force_of(&mut self, body: BodyId) -> Option<&mut PunchForce> {
        if let Some(limb) = self.bodies.iter().position(|own| *own == body) {
            return self.punch_forces[limb].as_mut();
        }
        self.held.as_mut()?.punch_force_of(body)
    }

    pub(crate) fn weapon_of(&self, piece: Piece) -> Option<usize> {
        self.held.as_ref().filter(|_| piece == Piece::Weapon).map(|held| held.weapon)
    }

    pub(crate) fn own_weapon(&mut self, weapon: usize) -> Option<&mut Held> {
        match &mut self.held {
            Some(held) if held.weapon == weapon => Some(held),
            _ => self.put_away.get_mut(&weapon),
        }
    }

    pub(crate) fn freeze(&mut self, limb: Limb) {
        const DRAG: f32 = 80.0;
        self.rigidbody_settings.drag_handlers[limb as usize].extra_drag += DRAG;
    }

    pub(crate) fn is_here(&self) -> bool {
        self.is_active && !self.bodies.is_empty()
    }

    pub fn thaw(&mut self) {
        self.rigidbody_settings.drag_handlers.iter_mut().for_each(|drag| drag.extra_drag = 0.0);
    }
}

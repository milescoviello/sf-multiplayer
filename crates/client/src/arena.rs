use std::collections::BTreeMap;

use glam::{Affine3A, Quat, Vec2, Vec3};
use sf_characters::{
    Anatomy, Brawl, Burst, Event, Fighter, Fighting, HealthHandler, Input, Limb, Moment, Report, START, Stance, Toss,
    Volley,
};
use sf_maps::{GameMap, PhysicsSettings, StartScene};
use sf_physics::math::{self, Transform, vec3};
use sf_physics::{BodyId, ShapeId, Surface};
use sf_stage::Stage;

use crate::devices::Lit;
use crate::fight::{Fight, Seat, drawn, flat};
use crate::net::{PlayerState, Push};
use crate::network_player::LerpState;
use crate::shots::Fired;
use crate::spawned::Numbered;
use crate::walls::{Block, Walls};

mod map;

struct Seated {
    fighter: usize,
    lerp: LerpState,
    pressed: Input,
    flies_from: Vec3,
}

impl Seated {
    fn new(fighter: usize) -> Self {
        Self { fighter, lerp: LerpState::default(), pressed: Input::default(), flies_from: Vec3::ZERO }
    }
}

pub struct Arena {
    settings: PhysicsSettings,
    pub(crate) stage: Stage,
    pub(crate) brawl: Brawl,
    pub(crate) numbered: Numbered,
    pub numbers_taken: u16,
    blocks: Vec<(usize, ShapeId)>,
    map: map::LiveMap,
    clock: f64,
    pub start: Option<StartScene>,
    seats: BTreeMap<u8, Seated>,
    pub(crate) now: f64,
    ahead: f32,
    events: Vec<(u8, Event)>,
    is_slow: bool,
    way_to_go: f32,
}

impl Arena {
    pub fn new(anatomy: Anatomy, settings: PhysicsSettings) -> Self {
        let stage = Stage::new(&settings);
        let mut brawl = Brawl::new(anatomy);
        (brawl.is_network_match, brawl.makes_shared_things, brawl.plays_as_guest) = (true, false, true);
        let (blocks, seats) = (Vec::new(), BTreeMap::new());
        Self {
            settings,
            stage,
            brawl,
            numbered: Numbered::default(),
            numbers_taken: 0,
            blocks,
            map: map::LiveMap::default(),
            clock: 0.0,
            start: None,
            seats,
            now: 0.0,
            ahead: 0.0,
            events: vec![],
            is_slow: false,
            way_to_go: 0.0,
        }
    }

    pub fn fight(&self) -> Fight<'_> {
        let seat = |(slot, own): (&u8, &Seated)| Seat {
            slot: *slot,
            fighter: own.fighter,
            away: own.flies_from * self.way_to_go,
        };
        Fight { stage: &self.stage, brawl: &self.brawl, seats: self.seats.iter().map(seat).collect() }
    }

    pub fn enter(&mut self, walls: &Walls, map: Option<&GameMap>, has_begun: bool) {
        self.now = 0.0;
        self.ahead = 0.0;
        for own in self.seats.values_mut() {
            own.lerp = LerpState::default();
        }
        for (_, shape) in self.blocks.drain(..) {
            self.stage.scene.remove_shape(shape);
        }
        self.brawl.hazards_of_the_edges.clear();
        self.brawl.leave_the_map(&mut self.stage);
        self.map = map::LiveMap::default();
        let walls_only = walls.blocks().filter(|_| map.is_none());
        self.blocks = walls_only.map(|(solid, block)| (solid, self.build(&block))).collect();
        self.brawl.unload(&mut self.stage, START);
        if let Some(start) = &self.start {
            self.brawl.open_the_start_scene_without_its_room(&mut self.stage, start, has_begun);
        }
        if let Some(map) = map {
            self.bring_in(map);
        }
        self.brawl.facets = walls.facets();
        self.brawl.volleys.clear();
        self.numbered.clear();
        for device in self.brawl.devices.keys().copied().collect::<Vec<_>>() {
            self.brawl.unmake(&mut self.stage, device);
        }
        self.brawl.fighters.iter_mut().for_each(Fighter::thaw);
    }

    fn build(&mut self, Block { form, place, layer, hazard }: &Block) -> ShapeId {
        let shape = self.stage.scene.add_shape(sf_physics::Shape {
            body: None,
            layer: *layer,
            place: *place,
            form: form.clone(),
            surface: Surface {
                static_friction: 0.6,
                dynamic_friction: 0.6,
                bounce: 0.0,
                friction_combine: sf_physics::Combine::Average,
                bounce_combine: sf_physics::Combine::Average,
            },
        });
        self.brawl.hazards.extend(hazard.map(|hazard| (shape, hazard)));
        self.brawl.hazards_of_the_edges.extend(hazard.map(|hazard| (shape, hazard)));
        shape
    }

    pub fn begin_at(&mut self, place_of: impl Fn(u8) -> Vec2) {
        for (slot, own) in &mut self.seats {
            let (place, fighter) = (place_of(*slot), &mut self.brawl.fighters[own.fighter]);
            let hip = fighter.bodies[Limb::Hip as usize];
            let from = self.stage.scene.bodies[hip].pose().position;
            fighter.carry_to(&mut self.stage.scene, vec3(0.0, place.x, place.y));
            fighter.revive();
            fighter.stop_acting();
            Fighting::dissarm(fighter, &mut self.stage);
            let flown = from - self.stage.scene.bodies[hip].pose().position;
            *own = Seated { flies_from: drawn(flown), ..Seated::new(own.fighter) };
        }
    }

    pub fn let_them_fly(&mut self, share: f32) {
        self.way_to_go = 1.0 - share;
    }

    pub fn let_them_fight(&mut self, is_fight_on: bool, is_typing: bool) {
        (self.brawl.is_fight_on, self.brawl.is_typing) = (is_fight_on, is_typing);
    }

    pub fn follow(&mut self, walls: &Walls) {
        for ((_, id), (_, block)) in self.blocks.iter().zip(walls.blocks()) {
            self.stage.scene.move_shape(*id, block.place);
        }
        self.brawl.facets = walls.facets();
    }

    pub fn hear(&mut self, slot: u8, state: &PlayerState, _sent: Option<u16>) {
        let place = Vec2::from(state.position);
        let is_new = !self.seats.contains_key(&slot);
        if is_new {
            let Some(fighter) = self.brawl.join(&mut self.stage, vec3(0.0, place.x, place.y)) else { return };
            self.seats.insert(slot, Seated::new(fighter));
            self.put(slot, place);
        }
        let Some(own) = self.seats.get(&slot) else { return };
        let fighter_index = own.fighter;
        let (current, average) = {
            let fighter = &self.brawl.fighters[fighter_index];
            (fighter.middle(&self.stage.scene).to_array(), fighter.rig_average(&self.stage.scene).to_array())
        };
        let Some(own) = self.seats.get_mut(&slot) else { return };
        if is_new {
            own.lerp.last_package_position = current;
        }
        own.lerp.sync_client_state(state, average, current);
        let stance = match state.fighting {
            1 => Stance::Attacks,
            2 => Stance::Blocks,
            _ => Stance::Idle,
        };
        let stick_up = f32::from(state.stick_up) / 100.0;
        self.brawl.fighters[fighter_index].hear(Report {
            aim: state.aim,
            stick_up,
            movement: state.movement,
            stance,
            weapon: state.weapon.checked_sub(1),
        });
    }

    fn put(&mut self, slot: u8, place: Vec2) {
        let Some(own) = self.seats.get(&slot) else { return };
        let fighter = &mut self.brawl.fighters[own.fighter];
        let away = place - flat(fighter.middle(&self.stage.scene));
        fighter.shift(&mut self.stage.scene, vec3(0.0, away.x, away.y));
    }

    pub fn play(&mut self, slot: u8, at: Vec2) {
        self.leave(slot);
        let Some(fighter) = self.brawl.join(&mut self.stage, vec3(0.0, at.x, at.y)) else { return };
        self.brawl.fighters[fighter].asks_before_throwing = true;
        self.seats.insert(slot, Seated::new(fighter));
    }

    pub fn press(&mut self, slot: u8, input: Input) {
        if let Some(own) = self.seats.get_mut(&slot) {
            own.pressed = input;
        }
    }

    pub fn tell(&mut self, slot: u8) -> Option<PlayerState> {
        let fighter = &mut self.brawl.fighters[self.seats.get(&slot)?.fighter];
        let (place, report) = fighter.tell(&self.stage.scene);
        let fighting = match report.stance {
            Stance::Idle => 0,
            Stance::Attacks => 1,
            Stance::Blocks => 2,
        };
        Some(PlayerState {
            position: flat(place).to_array(),
            aim: report.aim,
            stick_up: (report.stick_up * 100.0) as i8,
            movement: report.movement,
            fighting,
            weapon: report.weapon.map_or(0, |weapon| weapon + 1),
        })
    }

    pub fn push(&mut self, slot: u8, push: &Push) {
        let Some(own) = self.seats.get_mut(&slot) else { return };
        let force = vec3(0.0, push.force.x, push.force.y);
        self.brawl.fighters[own.fighter].push(&mut self.stage.scene, push.limb, force, push.kind);
        own.lerp.dont_sync_for_frames = 1;
    }

    pub fn fire(&mut self, slot: u8, weapon: u8, fired: Fired) {
        let Some(own) = self.seats.get(&slot) else { return };
        let (from, toward) = (vec3(0.0, fired.from.x, fired.from.y), vec3(0.0, fired.toward.x, fired.toward.y));
        self.brawl.fighters[own.fighter].recoil(&self.brawl.anatomy, &mut self.stage.scene, toward);
        let made = self.brawl.fire(&mut self.stage, own.fighter, usize::from(weapon), from, toward);
        if let Some((snake, device)) = fired.snake.zip(made) {
            self.numbered.note(snake, device);
            self.numbers_taken = self.numbers_taken.max(snake);
        }
    }

    pub fn volleys(&self) -> &[Volley] {
        &self.brawl.volleys
    }

    pub fn take_bursts(&mut self) -> Vec<Burst> {
        std::mem::take(&mut self.brawl.bursts)
    }

    pub fn shake(&mut self, toward: Vec2) {
        self.brawl.shakes.push(vec3(0.0, toward.x, toward.y));
    }

    pub fn shake_a_little(&mut self) {
        const STRENGTH: f32 = 0.01;
        let toward = Vec2::from_angle(fastrand::f32() * std::f32::consts::TAU) * fastrand::f32().sqrt();
        self.shake(toward * STRENGTH);
    }

    pub fn shake_from(&mut self, slot: u8) {
        const STRENGTH: f32 = 15.0 * 0.02;
        let toward = self.fight().fighter(slot).map(|own| own.aim.forward * STRENGTH);
        self.brawl.shakes.extend(toward);
    }

    pub fn take_lit(&mut self) -> Vec<Lit> {
        let lit = self.fight().lit();
        self.brawl.scorches.clear();
        lit
    }

    pub fn lay(&mut self, weapon: u8, at: Vec2, rotation: Quat, toss: Toss) -> Option<BodyId> {
        let turn = math::Quat { x: rotation.x, y: rotation.y, z: rotation.z, w: rotation.w };
        self.brawl.lay(&mut self.stage, usize::from(weapon), vec3(0.0, at.x, at.y), turn, toss)
    }

    pub fn lay_empty(&mut self, weapon: u8, at: Vec2, degrees: Vec2) -> Option<BodyId> {
        self.brawl.lay_empty(&mut self.stage, usize::from(weapon), vec3(0.0, at.x, at.y), degrees.to_array())
    }

    pub fn place_of(&self, body: BodyId) -> Option<Affine3A> {
        let lies = self.brawl.loose.contains_key(&body) || self.brawl.empties.contains_key(&body);
        lies.then(|| self.fight().place_of(body))
    }

    pub fn carry(&mut self, body: BodyId, at: Vec2, turn: Quat) {
        if self.brawl.loose.contains_key(&body) {
            let rotation = math::Quat { x: turn.x, y: turn.y, z: turn.z, w: turn.w };
            self.stage.scene.place(body, &Transform { position: vec3(0.0, at.x, at.y), rotation });
            let body = &mut self.stage.scene.bodies[body];
            (body.velocity, body.spin) = (math::Vec3::ZERO, math::Vec3::ZERO);
        }
    }

    pub fn take_away(&mut self, body: BodyId) {
        self.brawl.take_away(&mut self.stage, body);
    }

    pub fn arm(&mut self, slot: u8, weapon: u8) {
        if let Some(own) = self.seats.get(&slot) {
            self.brawl.fighters[own.fighter].take(usize::from(weapon));
        }
    }

    pub fn throw(&mut self, slot: u8) {
        if let Some(own) = self.seats.get(&slot) {
            Fighting::follow_through_a_throw(&mut self.brawl.fighters[own.fighter], &mut self.stage);
        }
    }

    pub fn fighter_of(&self, slot: u8) -> Option<usize> {
        self.seats.get(&slot).map(|own| own.fighter)
    }

    pub fn hurt(&mut self, slot: u8, damage: f32, attacker: u8) {
        if let Some(fighter) = self.fighter_of(slot) {
            let attacker = self.fighter_of(attacker);
            HealthHandler::take_damage_from_network(&mut self.brawl, &mut self.stage, fighter, damage, attacker);
        }
    }

    pub fn damager_of(&self, slot: u8) -> Option<u8> {
        let fight = self.fight();
        fight.slot_of(fight.fighter(slot)?.controller.damager?)
    }

    pub fn start_dead(&mut self, slot: u8) {
        if let Some(fighter) = self.fighter_of(slot) {
            HealthHandler::forced_die(&mut self.brawl.fighters[fighter], &mut self.stage);
        }
    }

    pub fn take_events(&mut self) -> Vec<(u8, Event)> {
        std::mem::take(&mut self.events)
    }

    pub fn leave(&mut self, slot: u8) {
        if let Some(own) = self.seats.remove(&slot) {
            self.brawl.leave(&mut self.stage, own.fighter);
        }
    }

    pub fn step(&mut self, real_seconds: f32, pace: f32) {
        let (seconds, step) = (real_seconds * pace, self.settings.step_seconds);
        self.ahead += seconds;
        self.clock += f64::from(seconds);
        self.brawl.time_scale = pace;
        self.smooth_in_slow_motion(pace < 1.0);
        while self.ahead >= step {
            self.ahead -= step;
            self.now += f64::from(step);
            self.brawl.put_objects_back_to_their_bodies(&mut self.stage);
            self.correct();
            self.brawl.step(&mut self.stage);
        }
        self.brawl.show_objects_between_steps(&mut self.stage, self.ahead / step);
        for own in self.seats.values() {
            self.brawl.fighters[own.fighter].input = own.pressed;
        }
        self.guide_the_map(seconds);
        self.brawl.end_of_frame(&mut self.stage);
        self.brawl.update(&mut self.stage, Moment { seconds, real_seconds });
        self.brawl.late_update(&mut self.stage);
        self.follow_the_courses(seconds);
        for (slot, own) in &self.seats {
            self.events.extend(self.brawl.fighters[own.fighter].events.drain(..).map(|event| (*slot, event)));
        }
    }

    fn smooth_in_slow_motion(&mut self, is_slow: bool) {
        if is_slow && !self.is_slow {
            self.stage.scene.smooth_every_object();
        }
        if !is_slow && self.is_slow {
            self.stage.scene.stop_smoothing();
        }
        self.is_slow = is_slow;
    }

    fn correct(&mut self) {
        let now = self.now as f32;
        let step = self.settings.step_seconds;
        for own in self.seats.values_mut() {
            if !own.lerp.is_lerping {
                continue;
            }
            let fighter = &mut self.brawl.fighters[own.fighter];
            let current = fighter.middle(&self.stage.scene);
            let next = own.lerp.lerp_local_dummy(current.to_array(), now, step);
            let by = math::Vec3::from_array(next) - current;
            if by != math::Vec3::ZERO {
                fighter.shift(&mut self.stage.scene, by);
            }
        }
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    use sf_characters::puppet::puppet;
    use sf_maps::PhysicsSettings;

    #[test]
    fn entering_a_map_resets_remote_clocks() {
        let mut arena = Arena::new(puppet(), PhysicsSettings::default());
        arena.now = 10.0;
        arena.ahead = 0.5;
        arena.seats.insert(0, Seated::new(0));
        let state = PlayerState::default();
        arena.seats.get_mut(&0).expect("seat").lerp.sync_client_state(&state, [0.0; 3], [0.0; 3]);
        assert!(arena.seats[&0].lerp.is_lerping);
        arena.enter(&Walls::default(), None, true);
        assert_eq!(arena.now, 0.0);
        assert_eq!(arena.ahead, 0.0);
        assert_eq!(arena.seats[&0].lerp, LerpState::default());
    }

    #[test]
    fn remote_lerp_moves_the_fighter_in_fixed_steps() {
        let mut arena = Arena::new(puppet(), PhysicsSettings::default());
        let fighter = arena.brawl.join(&mut arena.stage, vec3(0.0, 0.0, 0.0)).expect("a fighter");
        arena.seats.insert(0, Seated::new(fighter));
        let current = arena.brawl.fighters[fighter].middle(&arena.stage.scene).to_array();
        {
            let own = arena.seats.get_mut(&0).expect("seat");
            own.lerp.is_lerping = true;
            own.lerp.end_pos = [current[0] + 1.0, current[1], current[2]];
            own.lerp.time_taken_during_lerp = 1.0;
        }
        let before = arena.brawl.fighters[fighter].middle(&arena.stage.scene);
        arena.correct();
        let after = arena.brawl.fighters[fighter].middle(&arena.stage.scene);
        assert!(after.x > before.x);
    }
}

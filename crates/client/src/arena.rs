use std::collections::BTreeMap;

use glam::{Affine3A, Quat, Vec2, Vec3};
use sf_characters::{Anatomy, Brawl, Fighter, Input, Limb, Moment, Report, Stance};
use sf_maps::PhysicsSettings;
use sf_physics::math::{self, Transform, vec3};
use sf_physics::{ShapeId, Surface};
use sf_stage::Stage;

use crate::net::{PlayerState, Push};
use crate::track::Track;
use crate::walls::{Block, Walls};

const LIMBS: usize = Limb::ALL.len();

pub type Limbs = [Affine3A; LIMBS];

struct Seated {
    fighter: usize,
    track: Track,
    waits: u32,
}

pub struct Arena {
    settings: PhysicsSettings,
    stage: Stage,
    brawl: Brawl,
    blocks: Vec<(usize, ShapeId)>,
    seats: BTreeMap<u8, Seated>,
    now: f64,
    ahead: f32,
}

fn flat(place: math::Vec3) -> Vec2 {
    Vec2::new(place.y, place.z)
}

fn limb(fighter: &Fighter, stage: &Stage, limb: Limb) -> Affine3A {
    let Transform { position: p, rotation: q } = stage.scene.bodies[fighter.bodies[limb as usize]].pose();
    Affine3A::from_rotation_translation(Quat::from_xyzw(q.x, q.y, q.z, q.w), Vec3::new(p.x, p.y, p.z))
}

impl Arena {
    pub fn new(anatomy: Anatomy, settings: PhysicsSettings) -> Self {
        let stage = Stage::new(&settings);
        let (blocks, seats) = (Vec::new(), BTreeMap::new());
        Self { settings, stage, brawl: Brawl::new(anatomy), blocks, seats, now: 0.0, ahead: 0.0 }
    }

    pub fn enter(&mut self, walls: &Walls) {
        self.stage = Stage::new(&self.settings);
        self.brawl = Brawl::new(self.brawl.anatomy.clone());
        self.seats.clear();
        let shape = |Block { form, place, layer }: Block| sf_physics::Shape {
            body: None,
            layer,
            place,
            form,
            surface: Surface {
                static_friction: 0.6,
                dynamic_friction: 0.6,
                bounce: 0.0,
                friction_combine: sf_physics::Combine::Average,
                bounce_combine: sf_physics::Combine::Average,
            },
        };
        self.blocks = walls.blocks().map(|(solid, block)| (solid, self.stage.scene.add_shape(shape(block)))).collect();
    }

    pub fn follow(&mut self, walls: &Walls) {
        for ((_, id), (_, block)) in self.blocks.iter().zip(walls.blocks()) {
            self.stage.scene.shapes[*id].place = block.place;
        }
    }

    pub fn hear(&mut self, slot: u8, state: &PlayerState, sent: Option<u16>) {
        let place = Vec2::from(state.position);
        if !self.seats.contains_key(&slot) {
            let Some(fighter) = self.brawl.join(&mut self.stage, vec3(0.0, place.x, place.y)) else { return };
            self.seats.insert(slot, Seated { fighter, track: Track::default(), waits: 0 });
            self.put(slot, place);
        }
        let Some(own) = self.seats.get_mut(&slot) else { return };
        own.track.hear(place, sent, self.now);
        let stance = match state.fighting {
            1 => Stance::Attacks,
            2 => Stance::Blocks,
            _ => Stance::Idle,
        };
        let stick_up = f32::from(state.stick_up) / 100.0;
        self.brawl.fighters[own.fighter].hear(Report { aim: state.aim, stick_up, movement: state.movement, stance });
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
        self.seats.insert(slot, Seated { fighter, track: Track::default(), waits: 0 });
    }

    pub fn press(&mut self, slot: u8, input: Input) {
        if let Some(own) = self.seats.get(&slot) {
            self.brawl.fighters[own.fighter].input = input;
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
            weapon: 0,
        })
    }

    pub fn push(&mut self, slot: u8, push: &Push) {
        let Some(own) = self.seats.get_mut(&slot) else { return };
        let force = vec3(0.0, push.force.x, push.force.y);
        self.brawl.fighters[own.fighter].push(&mut self.stage.scene, push.limb, force, push.kind);
        own.waits = 1;
    }

    pub fn kill(&mut self, slot: u8) {
        if let Some(own) = self.seats.get(&slot) {
            self.brawl.fighters[own.fighter].kill();
        }
    }

    pub fn leave(&mut self, slot: u8) {
        if let Some(own) = self.seats.remove(&slot) {
            self.brawl.leave(&mut self.stage, own.fighter);
        }
    }

    pub fn step(&mut self, seconds: f32) {
        let step = self.settings.step_seconds;
        self.ahead += seconds;
        while self.ahead >= step {
            self.ahead -= step;
            self.now += f64::from(step);
            self.correct();
            self.brawl.step(&mut self.stage);
        }
        self.brawl.every_frame(&mut self.stage, Moment { seconds, real_seconds: seconds });
        for fighter in &mut self.brawl.fighters {
            fighter.events.clear();
        }
    }

    fn correct(&mut self) {
        for own in self.seats.values_mut() {
            let fighter = &mut self.brawl.fighters[own.fighter];
            if fighter.is_dead || !fighter.is_moved_elsewhere() {
                continue;
            }
            if own.waits > 0 {
                own.waits -= 1;
                continue;
            }
            let by = own.track.correction(flat(fighter.middle(&self.stage.scene)), self.now);
            if by != Vec2::ZERO {
                fighter.shift(&mut self.stage.scene, vec3(0.0, by.x, by.y));
            }
        }
    }

    pub fn limbs(&self, slot: u8) -> Option<Limbs> {
        let fighter = &self.brawl.fighters[self.seats.get(&slot)?.fighter];
        Some(Limb::ALL.map(|which| limb(fighter, &self.stage, which)))
    }
}

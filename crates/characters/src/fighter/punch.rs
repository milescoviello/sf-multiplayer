use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use super::arms::Held;
use super::rig::{UP, accelerate, direction};
use super::{Event, Fighter};
use crate::anatomy::{Anatomy, Limb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Limb(Limb),
    Weapon,
}

const SHAKE_PER_FORCE: f32 = 1e-5;
const SECONDS_PER_SHAKE: f32 = 0.0166;
const PIECES: usize = Limb::ALL.len() + 1;

#[derive(Clone, Debug)]
struct Swing {
    piece: Piece,
    with: Option<usize>,
    multiplier: f32,
    progress: f32,
    is_out: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Fists {
    pub since_attack: f32,
    pub since_swing: f32,
    since_hit: [f32; PIECES],
    targets: Vec<usize>,
    things: Vec<BodyId>,
    since_ready: f32,
    left_is_next: bool,
    swings: Vec<Swing>,
}

impl Piece {
    fn index(self) -> usize {
        match self {
            Self::Limb(limb) => limb as usize,
            Self::Weapon => Limb::ALL.len(),
        }
    }
}

impl Fists {
    pub(super) fn since_hit(&mut self, piece: Piece) -> &mut f32 {
        &mut self.since_hit[piece.index()]
    }

    pub(super) fn pass(&mut self, seconds: f32) {
        self.since_attack += seconds;
        self.since_swing += seconds;
        self.since_ready += seconds;
        for since_hit in &mut self.since_hit {
            *since_hit += seconds;
        }
    }

    pub(super) fn is_first_hit(&mut self, target: Option<usize>, thing: BodyId) -> bool {
        let (known, hit) = target.map_or((&mut self.things, thing), |target| (&mut self.targets, target));
        let is_first = !known.contains(&hit);
        if is_first {
            known.push(hit);
        }
        is_first
    }
}

impl Fighter {
    pub(super) fn is_hitting(&self) -> bool {
        const HITS_FOR: f32 = 0.2;
        self.fists.since_swing <= HITS_FOR && !self.info.is_dead
    }

    pub(super) fn clashes_with(&self, other: &Self) -> bool {
        const LATEST: f32 = 0.3;
        const AT_ONCE: f32 = 0.05;
        let (own, others) = (self.fists.since_swing, other.fists.since_swing);
        (own > others && own < LATEST) || own < AT_ONCE
    }

    pub(super) fn attack(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        const BETWEEN_PUNCHES: f32 = 0.3;
        if self.block.is_up {
            return;
        }
        if let Some(armament) = self.armament(anatomy) {
            if self.fists.since_attack > armament.settings.cooldown {
                self.use_the_weapon(anatomy, stage);
            }
        } else if self.fists.since_attack > BETWEEN_PUNCHES && self.fists.since_ready > 0.0 {
            self.punch();
            self.has_attacked = true;
            (self.fists.since_attack, self.fists.since_ready) = (0.0, 0.0);
        }
    }

    fn use_the_weapon(&mut self, anatomy: &Anatomy, stage: &mut Stage) {
        const WEAPON_SHARE: f32 = 0.5;
        const TORSO_SHARE: f32 = 0.2;
        let Some(held) = &mut self.held else { return };
        let (weapon, settings) = (held.weapon, &anatomy.armory[held.weapon].settings);
        held.bullets_left -= 1;
        let is_empty = held.bullets_left <= 0;
        self.fists.since_attack = 0.0;
        self.has_attacked = true;
        if settings.is_gun {
            self.shoot(anatomy, stage);
        } else {
            self.start_a_swing(Piece::Weapon, Some(weapon), WEAPON_SHARE * settings.swing_force_multiplier);
            let torso = Piece::Limb(Limb::Torso);
            self.start_a_swing(torso, Some(weapon), TORSO_SHARE * settings.swing_force_multiplier);
        }
        if is_empty {
            self.throw_the_empty_weapon_away(anatomy, stage);
        }
    }

    pub(super) fn start_a_swing(&mut self, piece: Piece, with: Option<usize>, multiplier: f32) {
        if !self.info.is_dead {
            self.fists.swings.push(Swing { piece, with, multiplier, progress: 0.0, is_out: false });
        }
    }

    fn punch(&mut self) {
        const IN_THE_AIR: f32 = 0.3;
        const JUST_JUMPED: f32 = 0.4;
        const PUNCH: f32 = 1.5;
        const KICK: f32 = 3.0;
        let is_flying = self.info.since_grounded > IN_THE_AIR || self.info.since_jumped < JUST_JUMPED;
        let (limb, multiplier) = if is_flying {
            (Limb::LeftKnee, KICK)
        } else {
            self.fists.left_is_next = !self.fists.left_is_next;
            (if self.fists.left_is_next { Limb::RightHand } else { Limb::LeftHand }, PUNCH)
        };
        self.start_a_swing(Piece::Limb(limb), None, multiplier);
    }

    pub(super) fn swing(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const TORSO_SHARE: f32 = 0.03;
        const KEPT_SPEED: f32 = 0.7;
        let fighting = &anatomy.fighting;
        let torso = self.body(Limb::Torso);
        for mut swing in std::mem::take(&mut self.fists.swings) {
            let settings = swing.with.map(|weapon| &anatomy.armory[weapon].settings);
            let (curve, lasts) = settings.map_or((&fighting.punch_curve, fighting.punch_time), |settings| {
                (&settings.curve, settings.swing_time)
            });
            if !swing.is_out && sf_maps::evaluate(curve, swing.progress) > 0.0 {
                swing.is_out = true;
                self.come_out(anatomy, scene, swing.piece);
            }
            swing.progress = (f64::from(swing.progress) + f64::from(seconds) / f64::from(lasts)) as f32;
            let strength = sf_maps::evaluate(curve, swing.progress);
            let toward = if strength < 0.0 {
                direction(self.aim.forward - UP * fighting.up_force_when_winding)
            } else {
                self.aim.forward
            };
            self.shakes.push(toward * fighting.punch_force * SHAKE_PER_FORCE * SECONDS_PER_SHAKE);
            let push = toward * seconds * swing.multiplier * fighting.punch_force;
            let body = match swing.piece {
                Piece::Limb(limb) => Some(self.body(limb)),
                Piece::Weapon => self.held.as_ref().map(Held::body),
            };
            if let Some(body) = body {
                accelerate(scene, body, push * strength);
            }
            accelerate(scene, torso, push * TORSO_SHARE * strength);
            if let Some(body) = body {
                scene.bodies[body].velocity *= KEPT_SPEED;
            }
            if swing.progress < 1.0 && !self.info.is_dead {
                self.fists.swings.push(swing);
            }
        }
    }

    fn come_out(&mut self, anatomy: &Anatomy, scene: &mut Scene, piece: Piece) {
        const BLINKS_BY: f32 = 3.0;
        self.fists.since_swing = 0.0;
        self.events.push(Event::Swung(piece));
        if piece == Piece::Limb(Limb::Torso) {
            return;
        }
        self.fists.targets.clear();
        self.fists.things.clear();
        if let Some(held) = self.held.as_mut().filter(|_| piece == Piece::Weapon) {
            let armament = &anatomy.armory[held.weapon];
            held.shoots_in = armament.settings.shoots_when_swung.then_some(armament.settings.shoot_delay);
            if armament.blinks {
                self.blink(scene, self.aim.forward * BLINKS_BY);
            }
        }
    }
}

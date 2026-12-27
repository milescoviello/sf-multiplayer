use sf_physics::{BodyId, Scene};

use super::rig::accelerate;
use super::{Event, Fighter};
use crate::anatomy::{Anatomy, Limb};

#[derive(Clone, Debug)]
struct Swing {
    limb: Limb,
    multiplier: f32,
    progress: f32,
    is_out: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Fists {
    pub since_attack: f32,
    pub since_swing: f32,
    pub since_hit: [f32; Limb::ALL.len()],
    targets: Vec<usize>,
    things: Vec<BodyId>,
    since_ready: f32,
    left_is_next: bool,
    swings: Vec<Swing>,
}

impl Fists {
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
        self.fists.since_swing <= HITS_FOR && !self.is_dead
    }

    pub(super) fn clashes_with(&self, other: &Self) -> bool {
        const LATEST: f32 = 0.3;
        const AT_ONCE: f32 = 0.05;
        let (own, others) = (self.fists.since_swing, other.fists.since_swing);
        (own > others && own < LATEST) || own < AT_ONCE
    }

    pub(super) fn attack(&mut self) {
        const BETWEEN_PUNCHES: f32 = 0.3;
        if self.block.is_up || self.fists.since_attack <= BETWEEN_PUNCHES || self.fists.since_ready <= 0.0 {
            return;
        }
        self.punch();
        self.has_attacked = true;
        (self.fists.since_attack, self.fists.since_ready) = (0.0, 0.0);
    }

    fn punch(&mut self) {
        const IN_THE_AIR: f32 = 0.3;
        const JUST_JUMPED: f32 = 0.4;
        const PUNCH: f32 = 1.5;
        const KICK: f32 = 3.0;
        let is_flying = self.footing.since_grounded > IN_THE_AIR || self.footing.since_jumped < JUST_JUMPED;
        let (limb, multiplier) = if is_flying {
            (Limb::LeftKnee, KICK)
        } else {
            self.fists.left_is_next = !self.fists.left_is_next;
            (if self.fists.left_is_next { Limb::RightHand } else { Limb::LeftHand }, PUNCH)
        };
        if !self.is_dead {
            self.fists.swings.push(Swing { limb, multiplier, progress: 0.0, is_out: false });
        }
    }

    pub(super) fn swing(&mut self, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const TORSO_SHARE: f32 = 0.03;
        const KEPT_SPEED: f32 = 0.7;
        let fighting = &anatomy.fighting;
        let strength = |progress: f32| sf_maps::evaluate(&fighting.punch_curve, progress);
        let torso = self.body(Limb::Torso);
        for mut swing in std::mem::take(&mut self.fists.swings) {
            if !swing.is_out && strength(swing.progress) > 0.0 {
                swing.is_out = true;
                self.fists.since_swing = 0.0;
                self.fists.targets.clear();
                self.fists.things.clear();
                self.events.push(Event::Swung(swing.limb));
            }
            swing.progress += seconds / fighting.punch_time;
            let body = self.body(swing.limb);
            let push = self.aim.forward * seconds * swing.multiplier * fighting.punch_force;
            accelerate(scene, body, push * strength(swing.progress));
            accelerate(scene, torso, push * TORSO_SHARE * strength(swing.progress));
            scene.bodies[body].velocity *= KEPT_SPEED;
            if swing.progress < 1.0 && !self.is_dead {
                self.fists.swings.push(swing);
            }
        }
    }
}

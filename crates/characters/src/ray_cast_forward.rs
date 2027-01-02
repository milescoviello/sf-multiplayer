use sf_maps::{UnityRandom, draw};
use sf_physics::casts::{self, Hit};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::length;
use sf_physics::unity::{euler_degrees, from_euler_degrees};
use sf_physics::{Cast, Scene, ShapeId};
use sf_stage::Stage;

use crate::fighter::Brawl;
use crate::projectile_collision::ProjectileCollision;
use crate::shots::{Bullet, Flight, Holder, Volley};
use crate::solid_shot::SolidShot;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayCastForward {
    pub(crate) speed: f32,
    pub(crate) mask: u32,
    own: draw::RayCastForward,
    last_position: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RaycastHit {
    pub shape: Option<ShapeId>,
    pub at: Hit,
}

struct Ray {
    from: Vec3,
    direction: Vec3,
}

impl RayCastForward {
    pub(crate) fn new(own: draw::RayCastForward) -> Self {
        Self { speed: own.speed, mask: own.mask, own, last_position: Vec3::ZERO }
    }

    pub(crate) fn start(bullet: &mut Bullet, holder: &Holder, random: &mut UnityRandom) {
        let own = bullet.forward.own;
        bullet.stand_at(vec3(0.0, bullet.at.y, bullet.at.z), holder);
        if !own.ignore_rotation {
            bullet.turn_to(scattered(bullet.turn, own.spread, random), holder);
            bullet.level(holder);
        }
        bullet.forward.last_position = bullet.at;
    }

    #[cfg(test)]
    pub(crate) fn last_position(&self) -> Vec3 {
        self.last_position
    }

    /// After a bounce the next ray starts behind the wall, where the shot had already been moved to. The game does the
    /// same, and as it never hits a wall from inside, nothing comes of it.
    pub(crate) fn fixed_update(
        brawl: &mut Brawl,
        stage: &mut Stage,
        (volley, solid): (&Volley, Option<&mut SolidShot>),
        bullet: &mut Bullet,
        flight: &Flight,
    ) {
        let holder = volley.holder(flight);
        let ray = Self::move_on(bullet, &holder);
        if let Some(solid) = solid {
            solid.follow(stage, bullet, flight);
        }
        let RayCastForward { mask, own, .. } = bullet.forward;
        let Some(hit) = brawl.first_hit(&mut stage.scene, &ray, mask, own.ignore_players) else { return };
        let struck = brawl.player_with(&stage.scene, hit.shape);
        let is_no_boss = struck.is_some_and(|player| !brawl.fighters[player].controller.can_fly);
        if (own.only_bosses || volley.only_bosses) && is_no_boss {
            return;
        }
        let is_blocked = ProjectileCollision::hit_object(brawl, stage, volley, bullet, flight, &hit);
        if let Some(gravity) = &mut bullet.gravity {
            if is_blocked {
                gravity.force = 0.0;
            } else {
                gravity.enabled = false;
            }
        }
    }

    fn move_on(bullet: &mut Bullet, holder: &Holder) -> Ray {
        const SECONDS_PER_STEP: f32 = 0.0166;
        let own = bullet.forward.own;
        if !own.ignore_rotation {
            bullet.level(holder);
        }
        bullet.stand_at(bullet.at + bullet.toward() * (SECONDS_PER_STEP * bullet.forward.speed), holder);
        let direction = bullet.at - bullet.forward.last_position;
        if own.friction != 0.0 {
            let [speed, friction] = [bullet.forward.speed, own.friction].map(f64::from);
            let lost = if own.hard_friction {
                speed * f64::from(0.01_f32) * friction
            } else {
                f64::from((speed * speed) as f32) * f64::from(0.001_f32) * friction
            };
            bullet.forward.speed = (speed - lost) as f32;
        }
        Ray { from: std::mem::replace(&mut bullet.forward.last_position, bullet.at), direction }
    }
}

fn scattered(turn: Quat, degrees: f32, random: &mut UnityRandom) -> Quat {
    let mut off = |angle: f32| angle + random.between(-degrees, degrees);
    let Vec3 { x, y, z } = euler_degrees(turn);
    from_euler_degrees([off(x), off(y), off(z)])
}

impl Brawl {
    fn player_with(&self, scene: &Scene, shape: Option<ShapeId>) -> Option<usize> {
        let shape = shape?;
        match scene.shapes[shape].body {
            Some(body) => self.owners.get(&body).map(|(player, _)| *player),
            None => self.wearer_of(shape).map(|(player, _)| player),
        }
    }

    fn first_hit(&self, scene: &mut Scene, ray: &Ray, mask: u32, ignore_players: bool) -> Option<RaycastHit> {
        const THICKNESS: f32 = 0.3;
        let (from, along, reach) = (ray.from, casts::direction(ray.direction), length(ray.direction));
        let is_met = |layer: u8| mask >> (layer % 32) & 1 == 1;
        let counts =
            |scene: &Scene, hit: &RaycastHit| !(ignore_players && self.player_with(scene, hit.shape).is_some());
        let shapes = scene.nearest(&Cast { from, along, reach, radius: 0.0 }, |shape| is_met(shape.layer));
        let thin = shapes.map(|(shape, at)| RaycastHit { shape: Some(shape), at });
        if let Some(found) = thin.filter(|found| counts(scene, found)) {
            return Some(found);
        }
        let thick = scene.nearest(&Cast { from, along, reach, radius: THICKNESS }, |shape| is_met(shape.layer));
        thick.map(|(shape, at)| RaycastHit { shape: Some(shape), at }).filter(|found| counts(scene, found))
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::UnityRandom;
    use sf_physics::math::{Quat, Transform, Vec3, vec3};
    use sf_physics::unity::Local;

    use super::RayCastForward;
    use crate::puppet::{GUN, puppet};
    use crate::shots::{Bullet, Flight, Holder};

    const RECORDED_PLACES_AND_DIRECTIONS: [[u32; 4]; 6] = [
        [0x3fc5_4f95, 0x407d_681c, 0x3da7_6dc7, 0xbf7f_24a0],
        [0x3fcf_bbba, 0x403d_e046, 0x3da7_6dc8, 0xbf7f_24a0],
        [0x3fda_27df, 0x3ffc_b0e2, 0x3da7_6dc9, 0xbf7f_24a0],
        [0x3fe4_9404, 0x3f7b_4270, 0x3da7_6dca, 0xbf7f_24a0],
        [0x3fef_002a, 0xbc37_3600, 0x3da7_6dcb, 0xbf7f_24a0],
        [0x3ff9_6c50, 0xbf80_7e14, 0x3da7_6dcc, 0xbf7f_24a0],
    ];

    #[test]
    fn a_pellet_that_a_shot_holds_flies_as_in_the_game() {
        let still = Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
        let shot = puppet().armory[GUN].shot.clone().expect("the gun shoots");
        let mut flight = Flight { own_and_parents: vec![still; 2], ..shot.flights[0].clone() };
        flight.settings.forward.speed = 60.0;
        let [y, z, turn_y, turn_z] = [0x3fba_e370, 0x409e_77f9, 0x3f7f_c922, 0x3d27_91d9].map(f32::from_bits);
        let root = Transform { position: vec3(0.0, y, z), rotation: Quat { x: 0.0, y: turn_y, z: turn_z, w: 0.0 } };
        let mut bullet = Bullet::new(0, &flight, &root, 0);
        let holder = Holder::new(&flight, &root, vec3(1.0, 1.0, 1.0));
        RayCastForward::start(&mut bullet, &holder, &mut UnityRandom::new(0));
        for wanted in RECORDED_PLACES_AND_DIRECTIONS {
            RayCastForward::move_on(&mut bullet, &holder);
            let toward = bullet.toward();
            assert_eq!([bullet.at.y, bullet.at.z, toward.y, toward.z].map(f32::to_bits), wanted);
        }
    }
}

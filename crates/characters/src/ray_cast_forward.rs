use sf_maps::draw;
use sf_physics::casts::{self, Hit};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::length;
use sf_physics::unity::{euler_degrees, from_euler_degrees};
use sf_physics::{Cast, Scene, ShapeId};
use sf_stage::Stage;

use crate::fighter::Brawl;
use crate::projectile_collision::ProjectileCollision;
use crate::shots::{Bullet, Flight, Holder, Volley};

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
    pub(crate) fn start(
        own: draw::RayCastForward,
        place: &mut Transform,
        holder: &Holder,
        random: &mut fastrand::Rng,
    ) -> Self {
        place.position = holder.moved(vec3(0.0, place.position.y, place.position.z));
        if !own.ignore_rotation {
            place.rotation = holder.turned(scattered(place.rotation, own.spread, random));
            place.rotation = holder.levelled(place.rotation);
        }
        Self { speed: own.speed, mask: own.mask, own, last_position: place.position }
    }

    /// After a bounce the next ray starts behind the wall, where the shot had already been moved to. The game does the
    /// same, and as it never hits a wall from inside, nothing comes of it.
    pub(crate) fn fixed_update(
        brawl: &mut Brawl,
        stage: &mut Stage,
        volley: &Volley,
        bullet: &mut Bullet,
        flight: &Flight,
    ) {
        let holder = Holder::new(flight, &volley.root);
        let ray = Self::move_on(bullet, &holder);
        let RayCastForward { mask, own, .. } = bullet.forward;
        let Some(hit) = brawl.first_hit(&mut stage.scene, &ray, mask, own.ignore_players) else { return };
        if own.only_bosses && brawl.is_a_player(&stage.scene, hit.shape) {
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
            bullet.turn = holder.levelled(bullet.turn);
        }
        bullet.at = holder.moved(bullet.at + bullet.toward() * (SECONDS_PER_STEP * bullet.forward.speed));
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

fn scattered(turn: Quat, degrees: f32, random: &mut fastrand::Rng) -> Quat {
    let mut off = |angle: f32| angle + (random.f32() * 2.0 - 1.0) * degrees;
    let Vec3 { x, y, z } = euler_degrees(turn);
    from_euler_degrees([off(x), off(y), off(z)])
}

impl Brawl {
    fn is_a_player(&self, scene: &Scene, shape: Option<ShapeId>) -> bool {
        let body = shape.and_then(|shape| scene.shapes[shape].body);
        body.is_some_and(|body| self.owners.contains_key(&body))
    }

    fn first_hit(&self, scene: &mut Scene, ray: &Ray, mask: u32, ignore_players: bool) -> Option<RaycastHit> {
        const THICKNESS: f32 = 0.3;
        let (from, along, reach) = (ray.from, casts::direction(ray.direction), length(ray.direction));
        let is_met = |layer: u8| mask >> (layer % 32) & 1 == 1;
        let counts = |scene: &Scene, hit: &RaycastHit| !(ignore_players && self.is_a_player(scene, hit.shape));
        let shapes = scene.nearest(&Cast { from, along, reach, radius: 0.0 }, |shape| is_met(shape.layer));
        let facets = self.facets.iter().filter(|facet| is_met(facet.layer));
        let facets = facets.filter_map(|facet| Some(RaycastHit { shape: None, at: facet.meets(from, along, reach)? }));
        let shapes = shapes.map(|(shape, at)| RaycastHit { shape: Some(shape), at });
        let thin = facets.chain(shapes).min_by(|one, other| one.at.distance.total_cmp(&other.at.distance));
        if let Some(found) = thin.filter(|found| counts(scene, found)) {
            return Some(found);
        }
        let thick = scene.nearest(&Cast { from, along, reach, radius: THICKNESS }, |shape| is_met(shape.layer));
        thick.map(|(shape, at)| RaycastHit { shape: Some(shape), at }).filter(|found| counts(scene, found))
    }
}

#[cfg(test)]
mod tests {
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
        let mut bullet = Bullet::new(0, &flight, &root, 0, &mut fastrand::Rng::with_seed(0));
        for wanted in RECORDED_PLACES_AND_DIRECTIONS {
            RayCastForward::move_on(&mut bullet, &Holder::new(&flight, &root));
            let toward = bullet.toward();
            assert_eq!([bullet.at.y, bullet.at.z, toward.y, toward.z].map(f32::to_bits), wanted);
        }
    }
}

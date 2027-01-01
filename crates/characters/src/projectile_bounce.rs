use sf_maps::{UnityRandom, draw};
use sf_physics::casts::Hit;
use sf_physics::math::Vec3;
use sf_physics::script::dot;
use sf_physics::unity::look_along;

use crate::shots::{Bullet, Flight, Holder, Volley};

pub(crate) const EVERY_LAYER: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileBounce {
    pub(crate) bounces: i32,
    lose_team_on_bounce: bool,
}

impl ProjectileBounce {
    pub(crate) fn new(own: draw::ProjectileBounce) -> Self {
        Self { bounces: own.bounces, lose_team_on_bounce: own.lose_team_on_bounce }
    }

    pub(crate) fn bounce(
        mut self,
        (bullet, flight): (&mut Bullet, &Flight),
        volley: &Volley,
        random: &mut UnityRandom,
        hit: &Hit,
    ) {
        self.bounces -= 1;
        turn_back(bullet, hit, &volley.holder(flight));
        if self.lose_team_on_bounce {
            bullet.forward.mask = EVERY_LAYER;
        }
        bullet.play_particles(volley, random, hit.normal);
        bullet.bounce = (self.bounces >= 0).then_some(self);
    }
}

pub(crate) fn turn_back(bullet: &mut Bullet, hit: &Hit, holder: &Holder) {
    bullet.turn_to(look_along(reflect(bullet.toward(), hit.normal)), holder);
    bullet.level(holder);
    bullet.stand_at(hit.point, holder);
}

fn reflect(direction: Vec3, normal: Vec3) -> Vec3 {
    normal * (-2.0 * dot(normal, direction)) + direction
}

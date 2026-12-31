use sf_physics::script::{clamp, direction, length};

use super::{Script, Touch};
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct ShakeOnImpact {
    own: sf_maps::ShakeOnImpact,
    counter: f32,
}

impl ShakeOnImpact {
    pub fn new(own: sf_maps::ShakeOnImpact) -> Self {
        Self { own, counter: 0.0 }
    }
}

impl Script for ShakeOnImpact {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
    }

    fn on_collision_enter(&mut self, moment: &mut Moment, touch: &Touch) {
        const OUT_OF_SIGHT: f32 = -15.0;
        const SECONDS_BETWEEN_SHAKES: f32 = 0.5;
        const SHARE_OF_A_PERSON: f32 = 0.1;
        let sf_maps::ShakeOnImpact { ignore_rigidbodies, amount, threshold, scale_with_impact, impact_clips } =
            self.own;
        let speed = length(touch.rush);
        if moment.position(moment.node).y < OUT_OF_SIGHT
            || ignore_rigidbodies && touch.by.is_some()
            || speed < threshold
            || self.counter < SECONDS_BETWEEN_SHAKES
        {
            return;
        }
        self.counter = 0.0;
        let mut num = if touch.by_a_person(moment).is_some() { SHARE_OF_A_PERSON } else { 1.0 };
        if impact_clips > 0 {
            if scale_with_impact {
                num = clamp((speed - threshold) / threshold, 0.0, 1.0);
            }
            let clip = moment.draw_whole([0, impact_clips]) as usize;
            moment.happened.push(Happening::PlayedOneShot { node: moment.node, clip, volume: num, pitch: None });
        }
        moment.happened.push(Happening::Shake(-direction(touch.rush) * num * amount));
    }
}

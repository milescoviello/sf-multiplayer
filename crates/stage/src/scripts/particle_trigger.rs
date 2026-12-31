use sf_maps::NodeId;
use sf_physics::BodyId;
use sf_physics::script::{clamp, length};
use sf_physics::unity::look_along;

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct ParticleTrigger {
    part: Option<NodeId>,
    multiplier: f32,
    cap: i32,
    clips: i32,
    counter: f32,
}

impl ParticleTrigger {
    pub fn start(part: Option<NodeId>, multiplier: f32, cap: i32, clips: i32) -> Self {
        Self { part, multiplier, cap, clips, counter: 0.0 }
    }

    fn rustle(&mut self, moment: &mut Moment) {
        const VARIED: [f32; 2] = [0.95, 1.05];
        let pitch = Some(moment.draw(VARIED));
        if self.clips > 0 {
            let clip = moment.draw_whole([0, self.clips]) as usize;
            let volume = 0.2 * moment.draw(VARIED);
            moment.happened.push(Happening::PlayedOneShot { node: moment.node, clip, volume, pitch });
        }
        self.counter = 0.0;
    }
}

impl Script for ParticleTrigger {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
    }

    fn on_trigger_stay(&mut self, moment: &mut Moment, component: BodyId) {
        const SECONDS_BETWEEN_SOUNDS: f32 = 0.5;
        const HEARD_ABOVE: f32 = 10.0;
        const FASTER_BY: f64 = 10.0;
        let velocity = moment.stage.scene.bodies[component].velocity;
        let speed = length(velocity);
        if self.counter > SECONDS_BETWEEN_SOUNDS && speed > HEARD_ABOVE {
            self.rustle(moment);
        }
        let Some(node) = self.part.map(|part| part as usize) else { return };
        let strength = clamp(speed * self.multiplier, 0.0, self.cap as f32);
        moment.happened.push(Happening::Sprinkled {
            node,
            turned: (velocity.dot(velocity) > 0.0).then(|| look_along(velocity)),
            start_speed: (1.0 + f64::from(strength) * FASTER_BY) as f32,
            count: strength as i32,
        });
    }
}

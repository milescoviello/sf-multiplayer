use sf_physics::BodyId;
use sf_physics::script::length;

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct ParticleTrigger {
    clips: i32,
    counter: f32,
}

impl ParticleTrigger {
    pub fn start(clips: i32) -> Self {
        Self { clips, counter: 0.0 }
    }
}

impl Script for ParticleTrigger {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
    }

    fn on_trigger_stay(&mut self, moment: &mut Moment, component: BodyId) {
        const SECONDS_BETWEEN_SOUNDS: f32 = 0.5;
        const HEARD_ABOVE: f32 = 10.0;
        const VARIED: [f32; 2] = [0.95, 1.05];
        if self.counter > SECONDS_BETWEEN_SOUNDS && length(moment.stage.scene.bodies[component].velocity) > HEARD_ABOVE
        {
            let pitch = Some(moment.draw(VARIED));
            if self.clips > 0 {
                let clip = moment.draw_whole([0, self.clips]) as usize;
                let volume = 0.2 * moment.draw(VARIED);
                moment.happened.push(Happening::PlayedOneShot { node: moment.node, clip, volume, pitch });
            }
            self.counter = 0.0;
        }
    }
}

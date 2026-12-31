use sf_maps::CallAction;

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct IceDestructionAudio {
    clips: i32,
    counter: f32,
}

impl IceDestructionAudio {
    pub fn awake(clips: i32) -> Self {
        Self { clips, counter: 0.0 }
    }

    pub fn play_destruction(&mut self, draw_whole: impl FnOnce([i32; 2]) -> f32) -> Option<usize> {
        const SECONDS_BETWEEN_CLIPS: f32 = 0.5;
        if self.counter < SECONDS_BETWEEN_CLIPS || self.clips < 1 {
            return None;
        }
        self.counter = 0.0;
        Some(draw_whole([0, self.clips]) as usize)
    }

    pub fn count(&mut self, seconds: f32) {
        self.counter += seconds;
    }
}

impl Script for IceDestructionAudio {
    fn update(&mut self, moment: &mut Moment) {
        self.count(moment.seconds);
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        if action == CallAction::PlayDestruction {
            let clip = self.play_destruction(|limits| moment.draw_whole(limits)).filter(|_| moment.is_active());
            moment.happened.extend(clip.map(|clip| Happening::PlayedOneShot {
                node: moment.node,
                clip,
                volume: 1.0,
                pitch: None,
            }));
        }
    }
}

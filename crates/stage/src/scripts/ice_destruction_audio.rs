use sf_maps::CallAction;

use super::Script;
use crate::level::{Happening, MapSound, Moment};

#[derive(Clone)]
pub struct IceDestructionAudio {
    clips: i32,
    counter: f32,
}

impl IceDestructionAudio {
    pub fn awake(clips: i32) -> Self {
        Self { clips, counter: 0.0 }
    }

    fn play_destruction(&mut self, moment: &mut Moment) {
        const SECONDS_BETWEEN_CLIPS: f32 = 0.5;
        if self.counter < SECONDS_BETWEEN_CLIPS || self.clips < 1 {
            return;
        }
        let clip = moment.draw_whole([0, self.clips]) as usize;
        moment.happened.push(Happening::Heard(MapSound::BreakingIce { clip }));
        self.counter = 0.0;
    }
}

impl Script for IceDestructionAudio {
    fn update(&mut self, moment: &mut Moment) {
        self.counter += moment.seconds;
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        if action == CallAction::PlayDestruction {
            self.play_destruction(moment);
        }
    }
}

use sf_maps::CallAction;

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct PlayRandomClip {
    clips: i32,
    starts: bool,
}

impl PlayRandomClip {
    pub fn clip(clips: i32, draw_whole: impl FnOnce([i32; 2]) -> f32) -> usize {
        draw_whole([0, clips]) as usize
    }

    pub fn start(clips: i32, moment: &mut Moment) {
        let clip = Self::clip(clips, |limits| moment.draw_whole(limits));
        moment.happened.push(Happening::PlayedOneShot { node: moment.node, clip, volume: 1.0, pitch: None });
    }

    pub(super) fn switched_off(clips: i32) -> Self {
        Self { clips, starts: false }
    }
}

/// The engine starts a script that was switched on during the updates right after all of them.
impl Script for PlayRandomClip {
    fn called(&mut self, action: CallAction, _: &mut Moment) {
        self.starts |= action == CallAction::EnableRandomClip;
    }

    fn after_the_updates(&mut self, moment: &mut Moment) {
        if std::mem::take(&mut self.starts) {
            Self::start(self.clips, moment);
        }
    }
}

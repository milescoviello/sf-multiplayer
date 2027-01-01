use sf_maps::CallAction;

use super::Script;
use crate::level::Happening;
use crate::moment::Moment;

#[derive(Clone)]
pub struct PlayRandomClip {
    clips: i32,
    enabled: bool,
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
        Self { clips, enabled: false, starts: false }
    }
}

impl Script for PlayRandomClip {
    fn begin_a_frame(&mut self, _: f32) {
        self.starts = std::mem::take(&mut self.enabled);
    }

    fn update(&mut self, moment: &mut Moment) {
        if std::mem::take(&mut self.starts) {
            Self::start(self.clips, moment);
        }
    }

    fn called(&mut self, action: CallAction, _: &mut Moment) {
        self.enabled |= action == CallAction::EnableRandomClip;
    }
}

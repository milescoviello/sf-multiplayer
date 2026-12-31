use crate::level::Happening;
use crate::moment::Moment;

pub struct PlayRandomClip;

impl PlayRandomClip {
    pub fn clip(clips: i32, draw_whole: impl FnOnce([i32; 2]) -> f32) -> usize {
        draw_whole([0, clips]) as usize
    }

    pub fn start(clips: i32, moment: &mut Moment) {
        let clip = Self::clip(clips, |limits| moment.draw_whole(limits));
        moment.happened.push(Happening::PlayedOneShot { node: moment.node, clip, volume: 1.0, pitch: None });
    }
}

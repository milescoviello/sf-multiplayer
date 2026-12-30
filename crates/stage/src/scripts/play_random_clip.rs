use crate::level::{Happening, Moment};

pub struct PlayRandomClip;

impl PlayRandomClip {
    pub fn start(clips: i32, moment: &mut Moment) {
        let clip = moment.draw_whole([0, clips]) as usize;
        moment.happened.push(Happening::PlayedOneShot { node: moment.node, clip, volume: 1.0, pitch: None });
    }
}

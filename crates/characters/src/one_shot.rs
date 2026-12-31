use sf_maps::UnityRandom;

use crate::fighter::{Event, Fighter};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Clips {
    Jumps,
    Lands,
    Steps,
    Throws,
    Swings,
    Deaths,
    Blocks,
    BlockConnects,
    Punches { weapon: Option<usize> },
    Parries { weapon: Option<usize> },
    Shots { weapon: usize },
    Draws { weapon: usize },
    Drops { weapon: usize },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OneShot {
    pub clips: Clips,
    pub chosen: usize,
    pub volume: f32,
    pub tone: Option<Tone>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub pitch: f32,
    pub volume: f32,
}

impl OneShot {
    fn drawn(random: &mut UnityRandom, clips: Clips, length: i32, volume: f32) -> Option<Self> {
        (length > 0).then(|| Self { clips, chosen: random.range(0, length) as usize, volume, tone: None })
    }
}

impl Fighter {
    /// The clip is drawn here, also when nobody listens: everything else of the match is drawn from the same generator.
    pub(crate) fn play_one_shot(&mut self, random: &mut UnityRandom, clips: Clips, length: i32, volume: f32) {
        self.events.extend(OneShot::drawn(random, clips, length, volume).map(Event::PlayedOneShot));
    }

    pub(crate) fn play_a_shot(&mut self, random: &mut UnityRandom, weapon: usize, settings: &crate::Weapon) {
        if settings.clips == 0 {
            return;
        }
        let mut varied = || random.between(0.95, 1.05) * settings.pitch_fix;
        let tone = if settings.can_no_change_pitch {
            Tone { pitch: 1.0, volume: 1.0 }
        } else {
            let pitch = varied();
            Tone { pitch, volume: varied().clamp(0.0, 1.0) }
        };
        let shot = OneShot::drawn(random, Clips::Shots { weapon }, settings.clips, settings.volume_fix);
        self.events.extend(shot.map(|shot| Event::PlayedOneShot(OneShot { tone: Some(tone), ..shot })));
    }
}

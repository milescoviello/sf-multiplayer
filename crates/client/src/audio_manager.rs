use sf_physics::script::lerp;

use crate::mixer::AudioLevels;

#[derive(Clone, Copy, Debug)]
pub struct Volumes {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
}

#[derive(Clone, Debug)]
pub struct AudioManager {
    target: [f32; 3],
    current: [f32; 3],
}

impl Default for AudioManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioManager {
    pub fn new() -> Self {
        Self { target: [0.0; 3], current: [0.0; 3] }
    }

    pub(crate) fn initialize(&mut self, current: [f32; 3]) {
        self.current = current;
    }

    pub fn set_mixers(&mut self, curve: impl Fn(f32) -> f32, volumes: Volumes) {
        self.target = [volumes.master, volumes.music, volumes.effects].map(curve);
    }

    pub fn update(&mut self, seconds: f32) -> AudioLevels {
        let share = seconds * 10.0;
        for index in 0..3 {
            self.current[index] = lerp(self.current[index], self.target[index], share);
        }
        AudioLevels {
            master: self.current[0],
            music: self.current[1],
            effects: self.current[2],
            black_hole: self.current[2],
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Curve, Key, evaluate};

    use super::*;

    #[test]
    fn mixers_follow_the_curve_and_smooth_each_bus() {
        let key = |time, value| Key { time, value, slope_in: 0.8, slope_out: 0.8 };
        let curve = Curve { keys: vec![key(0.0, -80.0), key(100.0, 0.0)] };
        let volumes = Volumes { master: 50.0, music: 100.0, effects: 0.0 };
        let mut audio = AudioManager::new();
        audio.initialize([0.0; 3]);
        audio.set_mixers(|option| evaluate(&curve, option), volumes);
        assert_eq!(audio.update(1.0), AudioLevels { master: -40.0, music: 0.0, effects: -80.0, black_hole: -80.0 });

        audio.initialize([-80.0, -60.0, -40.0]);
        audio.set_mixers(|option| evaluate(&Curve::default(), option), volumes);
        assert_eq!(audio.update(0.05), AudioLevels { master: -40.0, music: -30.0, effects: -20.0, black_hole: -20.0 });
    }
}

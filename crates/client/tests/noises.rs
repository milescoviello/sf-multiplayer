use std::path::PathBuf;

use sf_client::noises::{Noise, Noises};
use sf_maps::sound::Sounds;

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn a_shot_varies_and_a_hit_right_after_it_is_quieter() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let files = Sounds::open(&data).expect("the game's files");
    let mut noises = Noises::new(files.fighter().expect("the fighter's sounds"));
    let mut heard = |noise: Noise| {
        let voices = noises.voices(noise, &files).expect("sounds that decode");
        voices.iter().map(|voice| (voice.volume, voice.pitch)).collect::<Vec<_>>()
    };
    let shots: Vec<(f32, f32)> = (0..50).flat_map(|_| heard(Noise::Shot { weapon: 0 })).collect();
    assert_eq!(shots.len(), 50);
    let range = |values: &mut dyn Iterator<Item = f32>| {
        values.fold([f32::MAX, f32::MIN], |[low, high], value| [low.min(value), high.max(value)])
    };
    for [low, high] in [range(&mut shots.iter().map(|shot| shot.0)), range(&mut shots.iter().map(|shot| shot.1))] {
        assert!((0.95..0.98).contains(&low) && (1.02..=1.05).contains(&high), "{low} to {high}");
    }
    assert_eq!(heard(Noise::Hit { weapon: 0, after_seconds: 0.05 }), [(0.2, 1.0)]);
    assert_eq!(heard(Noise::Hit { weapon: 0, after_seconds: 0.5 }), [(1.0, 1.0)]);
    assert_eq!(heard(Noise::Drawn { weapon: 200 }), []);
}

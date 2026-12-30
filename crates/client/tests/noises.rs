use std::path::PathBuf;

use sf_characters::{Clips, OneShot};
use sf_client::mixer::Tone;
use sf_client::noises::{Noise, Noises, Sounding};
use sf_maps::sound::{MapSounds, Sounds};

fn one_shot(clips: Clips, volume: f32) -> Noise {
    Noise::OneShot(OneShot { clips, chosen: 0, volume, tone: None })
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn a_shot_varies_and_a_hit_right_after_it_is_quieter() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let files = Sounds::open(&data).expect("the game's files");
    let mut noises = Noises::new(files.fighter().expect("the fighter's sounds"));
    let map = MapSounds::default();
    let mut heard = |noise: Noise| {
        let voices = noises.voices(Sounding { by: Some(0), noise }, &files, &map).expect("sounds that decode");
        (voices.iter().map(|voice| voice.volume).collect::<Vec<_>>(), noises.tone(noise))
    };
    let shots = (0..50).map(|_| heard(Noise::Shot { weapon: 0 }));
    let shots: Vec<Tone> = shots.filter(|(volumes, _)| volumes == &[1.0]).filter_map(|(_, tone)| tone).collect();
    assert_eq!(shots.len(), 50);
    let range = |values: &mut dyn Iterator<Item = f32>| {
        values.fold([f32::MAX, f32::MIN], |[low, high], value| [low.min(value), high.max(value)])
    };
    for [low, high] in
        [range(&mut shots.iter().map(|shot| shot.volume)), range(&mut shots.iter().map(|shot| shot.pitch))]
    {
        assert!((0.95..0.98).contains(&low) && (1.02..=1.05).contains(&high), "{low} to {high}");
    }
    assert_eq!(heard(Noise::Hit { weapon: 0, after_seconds: 0.05, heard: [Some(0), None] }), (vec![0.2], None));
    assert_eq!(heard(Noise::Hit { weapon: 0, after_seconds: 0.5, heard: [Some(0), None] }), (vec![1.0], None));
    let lists = [
        (one_shot(Clips::Lands, 0.4), 0.4),
        (one_shot(Clips::Punches { weapon: Some(2) }, 1.0), 1.0),
        (Noise::Struck, 1.0),
        (Noise::Blocked, 1.0),
        (Noise::FellOut, 1.0),
        (Noise::StartsTyping, 1.0),
        (Noise::StopsTyping, 1.0),
        (Noise::Talks, 1.0),
        (Noise::TalksOn, 1.0),
    ];
    for (noise, volume) in lists {
        assert_eq!(heard(noise), (vec![volume], None), "{noise:?}");
    }
    let buses = files.buses().expect("the game's mixer");
    assert_eq!((buses.music_ducks.ratio, buses.effects_duck.ratio), (10.0, 10.0));
}

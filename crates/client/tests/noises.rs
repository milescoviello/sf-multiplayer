use std::path::PathBuf;

use sf_characters::{Clips, OneShot};
use sf_client::noises::{Noise, Noises, Sounding};
use sf_game::chat_manager::ChatClip;
use sf_maps::sound::{MapSounds, Sounds};

fn one_shot(clips: Clips, volume: f32) -> Noise {
    Noise::OneShot(OneShot { clips, chosen: 0, volume, tone: None })
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn a_hit_right_after_the_shot_is_quieter() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let files = Sounds::open(&data).expect("the game's files");
    let mut noises = Noises::new(files.fighter().expect("the fighter's sounds"));
    let map = MapSounds::default();
    let mut heard = |noise: Noise| {
        let voices = noises.voices(Sounding { by: Some(0), noise }, &files, &map).expect("sounds that decode");
        (voices.iter().map(|voice| voice.volume).collect::<Vec<_>>(), Noises::tone(noise))
    };
    assert_eq!(heard(Noise::Hit { weapon: 0, after_seconds: 0.05, heard: [Some(0), None] }), (vec![0.2], None));
    assert_eq!(heard(Noise::Hit { weapon: 0, after_seconds: 0.5, heard: [Some(0), None] }), (vec![1.0], None));
    let lists = [
        (one_shot(Clips::Lands, 0.4), 0.4),
        (one_shot(Clips::Punches { weapon: Some(2) }, 1.0), 1.0),
        (one_shot(Clips::Punches { weapon: None }, 1.0), 1.0),
        (one_shot(Clips::BlockConnects, 1.0), 1.0),
        (Noise::Chats(ChatClip::StartType), 1.0),
        (Noise::Chats(ChatClip::EndType), 1.0),
        (Noise::Chats(ChatClip::StartBubble), 1.0),
        (Noise::Chats(ChatClip::UpdateBubble), 1.0),
    ];
    for (noise, volume) in lists {
        assert_eq!(heard(noise), (vec![volume], None), "{noise:?}");
    }
    let buses = files.buses().expect("the game's mixer");
    assert_eq!((buses.music_ducks.ratio, buses.effects_duck.ratio), (10.0, 10.0));
}

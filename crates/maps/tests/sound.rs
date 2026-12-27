use std::path::PathBuf;

use sf_maps::sound::Sounds;

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn every_sound_of_the_game_decodes() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let sounds = sf_maps::sound::every_sound(&data).expect("the game's sounds");
    assert_eq!(sounds.len(), 238);
    for sound in &sounds {
        assert!(sound.samples.iter().any(|sample| sample.unsigned_abs() > 300), "{} is silent", sound.name);
    }
    let song = sounds.iter().find(|sound| sound.name == "Stick fight").expect("the title song");
    let seconds = song.samples.len() as f32 / song.channels as f32 / song.rate as f32;
    assert!((seconds - 201.0).abs() < 0.5, "{seconds} s");
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn six_songs_play_everywhere_and_four_levels_have_their_own() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let sounds = Sounds::open(&data).expect("the game's files");
    let songs = sounds.songs().expect("the songs");
    assert_eq!(songs.len(), 6);
    assert!(songs.iter().all(|song| (song.volume - 0.8).abs() < 1e-6));
    let own = |level: &u32| sounds.song_of_level(*level).expect("a level").is_some();
    assert_eq!((1..=124).filter(own).collect::<Vec<_>>(), [92, 95, 98, 101]);
}

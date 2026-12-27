use std::path::PathBuf;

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

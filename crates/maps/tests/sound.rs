use std::path::PathBuf;

use sf_maps::draw::Art;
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
    let songs = sounds.music().expect("the songs").songs;
    assert_eq!(songs.len(), 6);
    assert!(songs.iter().all(|song| (song.volume - 0.8).abs() < 1e-6));
    let art = Art::open(&data).expect("the game's files");
    let own = |level: &u32| art.songs_of(*level).expect("a level").of_the_map.is_some();
    assert_eq!((1..=124).filter(own).collect::<Vec<_>>(), [92, 95, 98, 101]);
}

#[test]
#[ignore = "needs the game's files in SF_GAME_DATA"]
fn every_gun_can_be_heard_when_it_shoots_and_when_it_hits() {
    let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
    let sounds = Sounds::open(&data).expect("the game's files");
    let fighter = sounds.fighter().expect("the fighter's sounds");
    assert_eq!((fighter.weapons.len(), fighter.throws.len()), (65, 2));
    let pistol = &fighter.weapons[0];
    let counts = (pistol.shots.len(), pistol.drawn.len(), pistol.put_away.len(), pistol.hits[0].len());
    assert_eq!((counts, pistol.shot_volume, pistol.hit_volume), ((6, 2, 3, 4), 1.0, 1.0));
    assert!((fighter.weapons[14].shot_volume - 0.5).abs() < 1e-6, "the laser is half as loud");
    for sound in fighter.weapons.iter().flat_map(|weapon| weapon.shots.iter().chain(weapon.hits.iter().flatten())) {
        sounds.load(sound).expect("a sound that decodes");
    }
}

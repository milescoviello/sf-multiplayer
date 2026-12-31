use sf_maps::sound::SoundId;

use crate::music_handler::MusicHandler;

pub fn on_destroy(
    music: &mut MusicHandler,
    sends_an_ability: bool,
    special_music: Option<SoundId>,
    sound_effect: Option<SoundId>,
) {
    const VOLUME: f32 = 0.6;
    if let Some(song) = special_music.filter(|_| sends_an_ability) {
        music.play_special_song(song, 0, 1);
    }
    if let Some(sound) = sound_effect {
        music.special_au2.play_one_shot(sound, VOLUME);
    }
}

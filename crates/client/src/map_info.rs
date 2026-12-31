use sf_maps::sound::SoundId;

use crate::music_handler::MusicHandler;

pub fn start(music: &mut MusicHandler, map_music: Option<&SoundId>) {
    match map_music {
        Some(song) => music.play_special_song(song.clone(), 0, 0),
        None => music.stop_playing_special_song(),
    }
}

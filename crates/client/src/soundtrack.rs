use sf_maps::draw::Songs;
use sf_maps::sound::{Bus, Music, SongSource, SoundId};
use sf_maps::{Curve, UnityRandom, evaluate};

use crate::audio_manager::{AudioManager, Volumes};
use crate::audio_source::{AudioSource, Played};
use crate::mixer::{MusicNow, Origin};
use crate::music_handler::{MusicHandler, Seconds};
use crate::noises::SoundOfAThing;
use crate::speaker::Speaker;
use crate::{map_info, weapon_pick_up};

pub struct Soundtrack {
    pub music: MusicHandler,
    audio_manager: AudioManager,
    decibels_of_an_option: Curve,
    has_volumes: bool,
}

fn source(own: SongSource) -> AudioSource {
    AudioSource::new(None, [own.volume, own.pitch, 0.0])
}

impl Soundtrack {
    pub fn new(Music { songs, sources }: Music, decibels_of_an_option: Curve, random: &mut UnityRandom) -> Self {
        let cutoff = sources[0].cutoff;
        let mut music = MusicHandler::awake(songs, sources.map(source), cutoff, random);
        music.start_music();
        Self { music, audio_manager: AudioManager::new(), decibels_of_an_option, has_volumes: false }
    }

    pub fn set_volumes(&mut self, volumes: Volumes) {
        let decibels = |option| evaluate(&self.decibels_of_an_option, option);
        if !std::mem::replace(&mut self.has_volumes, true) {
            self.audio_manager.initialize([volumes.master, volumes.music, volumes.effects].map(decibels));
        }
        self.audio_manager.set_mixers(decibels, volumes);
    }

    pub fn enter_a_map(&mut self, songs: &Songs) {
        map_info::start(&mut self.music, songs.of_the_map.as_ref());
    }

    pub fn boss_weapon_is_gone(&mut self, songs: Songs) {
        weapon_pick_up::on_destroy(&mut self.music, true, songs.of_the_boss_weapon, songs.when_it_is_gone);
    }

    pub fn update(&mut self, speaker: &Speaker, seconds: Seconds, is_quieted: bool, random: &mut UnityRandom) {
        self.music.au.is_playing &= !speaker.is_the_song_over();
        self.music.update(seconds, is_quieted, random);
        let levels = self.audio_manager.update(seconds.unscaled);
        let MusicHandler { au, special_au, special_au2, cutoff_frequency, .. } = &mut self.music;
        let sources = [au, special_au, special_au2].map(|own| (own.take_played(), own));
        let mut one_shots = Vec::new();
        for (index, (played, own)) in sources.iter().enumerate() {
            for played in played {
                match (played, &own.clip) {
                    (Played::Clip, Some(song)) => speaker.play_song(index, song.clone()),
                    (Played::Clip, None) => {}
                    (Played::OneShot(sound, volume), _) => one_shots.push(of_the_song(sound.clone(), *volume)),
                }
            }
        }
        let sources = sources.map(|(_, own)| [own.volume(), own.pitch]);
        speaker.follow_the_music(MusicNow { sources, cutoff: *cutoff_frequency, levels });
        speaker.play(one_shots);
    }
}

fn of_the_song(sound: SoundId, volume: f32) -> SoundOfAThing {
    SoundOfAThing { origin: Origin::SpecialSong, bus: Bus::Music, sound, volume }
}

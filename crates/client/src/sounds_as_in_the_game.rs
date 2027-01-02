use sf_game::{OptionsHolder, Preferences, Resolution};
use sf_maps::sound::{Song, SoundId};
use sf_maps::{Curve, GameMap, Key, UnityRandom};
use sf_physics::math::vec3;
use sf_stage::{IceDestructionAudio, PlayRandomClip};

use crate::answers::{Answers, compare, yes};
use crate::audio_manager::{AudioManager, Volumes};
use crate::audio_source::{AudioSource, Played};
use crate::chain_sounds::ChainSounds;
use crate::dice::Dice;
use crate::flame_audio_handler::FlameAudioHandler;
use crate::ghost_platform_sound::GhostPlatformSound;
use crate::music_handler::{MusicHandler, Seconds};
use crate::{laser_audio_handler, map_info, random_pitch, sound_pan, weapon_pick_up};

fn share(dice: &mut Dice) -> f32 {
    dice.roll(17) as f32 / 16.0
}

fn start(dice: &mut Dice) -> UnityRandom {
    UnityRandom::new(dice.roll(1_000_000) as i32)
}

fn source(dice: &mut Dice) -> AudioSource {
    let mut own = AudioSource::default();
    own.set_volume(share(dice));
    own.pitch = 0.5 + share(dice);
    own
}

fn ticks(dice: &mut Dice, choices: &[u32]) -> f32 {
    dice.of(choices) as f32 / 64.0
}

fn say(answers: &mut Answers, name: &str, own: &AudioSource) {
    let [volume, pitch, pan] = [own.volume(), own.pitch, own.pan_stereo].map(f32::to_bits);
    answers.say(format_args!("{name} {volume:08x} {pitch:08x} {pan:08x}"));
}

fn tell(answers: &mut Answers, name: &str, own: &mut AudioSource) {
    for played in own.take_played() {
        match played {
            Played::Clip => {
                let clip = own.clip.as_ref().map_or("nothing", SoundId::file);
                answers.say(format_args!("plays {name} {clip}"));
            }
            Played::OneShot(clip, volume) => {
                answers.say(format_args!("plays {name} {} {:08x}", clip.file(), volume.to_bits()));
            }
        }
    }
}

fn tell_all(answers: &mut Answers, own: &mut MusicHandler) {
    tell(answers, "music", &mut own.au);
    tell(answers, "first", &mut own.special_au);
    tell(answers, "second", &mut own.special_au2);
}

#[test]
fn the_music_plays_as_in_the_game() {
    compare("MusicHandler", |dice, answers| {
        let mut random = start(dice);
        let sources = [source(dice), source(dice), source(dice)];
        let cutoff = dice.of(&[600.0, 5000.0, 22_000.0]);
        let songs = dice
            .some(1, 7, |dice, index| Song { sound: SoundId::new(&format!("song{index}"), 0), volume: share(dice) });
        let special = ["boss", "end"].map(|name| SoundId::new(name, 0));
        let mut own = MusicHandler::awake(songs, sources, cutoff, &mut random);
        answers.say("same yes");
        for _ in 0..30 {
            let seconds = Seconds { delta: ticks(dice, &[0, 1, 2, 8]), unscaled: ticks(dice, &[1, 2, 8]) };
            if dice.one_in(4) {
                own.start_music();
                tell_all(answers, &mut own);
            }
            if dice.one_in(6) {
                own.au.is_playing = false;
            }
            let is_quieted = dice.one_in(3) | dice.one_in(3);
            if dice.one_in(6) {
                let clip = dice.of(&special);
                let fade_type = dice.roll(2) as i32;
                own.play_special_song(clip, fade_type, dice.roll(3) as usize);
                tell_all(answers, &mut own);
            }
            if dice.one_in(6) {
                let song = dice.chance().then_some(&special[0]);
                let map = GameMap { dont_spawn_bots: dice.chance(), ..GameMap::default() };
                map_info::start(&mut own, song);
                tell_all(answers, &mut own);
                answers.say(format_args!("bots may come {}", yes(map.can_spawn_bots())));
            }
            if dice.one_in(8) {
                let sends_an_ability = dice.chance();
                let song = dice.chance().then(|| special[1].clone());
                let sound = dice.chance().then(|| special[0].clone());
                weapon_pick_up::on_destroy(&mut own, sends_an_ability, song, sound);
                tell_all(answers, &mut own);
            }
            own.update(seconds, is_quieted, &mut random);
            tell_all(answers, &mut own);
            if dice.one_in(8) {
                answers.say(format_args!("silent {}", yes(own.fade_out_volume(seconds.unscaled))));
            }
            say(answers, "song", &own.au);
            say(answers, "first", &own.special_au);
            say(answers, "second", &own.special_au2);
            answers.say(format_args!("{:08x}", own.cutoff_frequency.to_bits()));
        }
    });
}

fn step(curve: &Curve, time: f32) -> f32 {
    let place = curve.keys.partition_point(|key| key.time <= time);
    curve.keys[place.max(1) - 1].value
}

#[test]
fn the_mixer_follows_the_options_as_in_the_game() {
    compare("AudioManager", |dice, answers| {
        start(dice);
        let key = |(time, value)| Key { time, value, slope_in: 0.0, slope_out: 0.0 };
        let keys = [(0.0, -80.0), (25.0, -20.0), (50.0, -10.0), (75.0, 0.0)].map(key).to_vec();
        let curve = Curve { keys };
        let [master, music, effects, _] = [(); 4].map(|()| -(dice.roll(81) as f32));
        let mut own = AudioManager::new();
        own.initialize([master, music, effects]);
        for _ in 0..10 {
            let unscaled = ticks(dice, &[0, 1, 2, 8]);
            if dice.one_in(3) {
                let [master, music, effects] = [(); 3].map(|()| dice.roll(101) as f32);
                own.set_mixers(|option| step(&curve, option), Volumes { master, music, effects });
            }
            let levels = own.update(unscaled);
            let levels = [levels.master, levels.music, levels.effects, levels.black_hole];
            answers.say(levels.map(|level| format!("{:08x}", level.to_bits())).join(" "));
        }
    });
}

#[test]
fn the_options_set_the_mixer_when_the_game_starts() {
    compare("OptionsHolder.Start", |dice, answers| {
        start(dice);
        let key = |(time, value)| Key { time, value, slope_in: 0.0, slope_out: 0.0 };
        let curve = Curve { keys: [(0.0, -80.0), (25.0, -20.0), (50.0, -10.0), (75.0, 0.0)].map(key).to_vec() };
        let [master, music, effects, _] = [(); 4].map(|()| -(dice.roll(81) as f32));
        let mut own = AudioManager::new();
        own.initialize([master, music, effects]);
        let chosen = ["Master", "Music", "SFX"].map(|name| (name.to_owned(), dice.roll(11) as i32));
        let mut holder = OptionsHolder::default();
        let resolution = Resolution { width: 800, height: 600, refresh_rate: 60 };
        holder.check_options(&mut Preferences::from(chosen), &[resolution], &mut None);
        let OptionsHolder { master_volume, music_volume, sfx_volume, .. } = holder;
        let volumes = Volumes { master: master_volume as f32, music: music_volume as f32, effects: sfx_volume as f32 };
        own.set_mixers(|option| step(&curve, option), volumes);
        let levels = own.update(0.125);
        answers.say(format_args!("{master_volume} {music_volume} {sfx_volume}"));
        let levels = [levels.master, levels.music, levels.effects, levels.black_hole];
        answers.say(levels.map(|level| format!("{:08x}", level.to_bits())).join(" "));
    });
}

#[test]
fn chains_flames_and_lasers_are_as_loud_as_in_the_game() {
    compare("ChainSounds", |dice, answers| {
        start(dice);
        let mut au = source(dice);
        let own = ChainSounds { multiplier: 1.0 + dice.roll(4) as f32, lerp_speed: dice.of(&[0.0, 0.5, 10.0]) };
        ChainSounds::start(&mut au);
        for _ in 0..10 {
            let seconds = ticks(dice, &[1, 2, 8]);
            let speed = vec3(dice.roll(9) as f32 - 4.0, dice.roll(9) as f32 / 3.0, dice.roll(9) as f32 / 7.0);
            own.update(&mut au, speed, seconds);
            say(answers, "chain", &au);
        }
    });
    compare("FlameAudioHandler", |dice, answers| {
        start(dice);
        let mut own = FlameAudioHandler::start(source(dice));
        for _ in 0..20 {
            let seconds = ticks(dice, &[1, 2, 16]);
            if dice.one_in(5) {
                own.add_fire(3.0);
            }
            own.update(seconds);
            say(answers, "flame", &own.au);
            answers.say(format_args!("{:08x}", own.fire_time.to_bits()));
        }
    });
    compare("LaserAudioHandler", |dice, answers| {
        start(dice);
        let (mut au, mut hit_source) = (source(dice), source(dice));
        for _ in 0..10 {
            let seconds = ticks(dice, &[1, 2, 8]);
            let hit = (!dice.one_in(3)).then(|| dice.roll(200) as f32 / 4.0);
            laser_audio_handler::update([&mut au, &mut hit_source], hit.unwrap_or(50.0), hit.is_some(), seconds);
            say(answers, "laser", &au);
            say(answers, "hit", &hit_source);
        }
    });
}

#[test]
fn things_on_the_map_sound_as_in_the_game() {
    compare("SoundsOfTheMap", |dice, answers| {
        let mut random = start(dice);
        let mut au = source(dice);
        let range = [0.9 + share(dice) / 8.0, 1.0 + share(dice)];
        random_pitch::awake(&mut au, random.between(range[0], range[1]));
        let place = (dice.roll(41) as f32 - 20.0) + share(dice);
        sound_pan::update(&mut au, place);
        say(answers, "crate", &au);
        let laughs = dice.some(1, 5, |_, index| format!("laugh{index}"));
        let laugh = PlayRandomClip::clip(laughs.len() as i32, |[low, high]| random.range(low, high) as f32);
        answers.say(format_args!("plays crate {} {:08x}", laughs[laugh], 1.0_f32.to_bits()));
        au.clip = Some(SoundId::new("ghost", 0));
        let mut ghost = GhostPlatformSound::awake(au);
        answers.say("same yes");
        let pieces = dice.some(0, 3, |_, index| format!("ice{index}"));
        let mut ice = IceDestructionAudio::awake(pieces.len() as i32);
        for _ in 0..10 {
            let seconds = ticks(dice, &[1, 4, 8, 20]);
            ghost.update(seconds);
            ice.count(seconds);
            if dice.chance() {
                ghost.play_sound();
                tell(answers, "crate", &mut ghost.au);
            }
            if dice.chance()
                && let Some(clip) = ice.play_destruction(|[low, high]| random.range(low, high) as f32)
            {
                answers.say(format_args!("plays crate {} {:08x}", pieces[clip], 1.0_f32.to_bits()));
            }
        }
    });
}

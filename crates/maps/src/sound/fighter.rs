use super::{SoundId, Sounds};
use crate::draw::AudioSource;
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::extract::{MAIN_SCENE, prefabs};
use crate::managed::{Record, Value};
use crate::unity::{Pointer, Result, fail};

#[derive(Default)]
pub struct WeaponSounds {
    pub shots: Vec<SoundId>,
    pub shot_volume: f32,
    pub shot_pitch: f32,
    pub varies: bool,
    pub hits: Vec<Vec<SoundId>>,
    pub hit_volume: f32,
    pub drawn: Vec<SoundId>,
    pub put_away: Vec<SoundId>,
    pub cuts: Vec<SoundId>,
    pub clashes: Vec<SoundId>,
}

#[derive(Default)]
pub struct FighterSounds {
    pub weapons: Vec<WeaponSounds>,
    pub throws: Vec<SoundId>,
    pub jumps: Vec<SoundId>,
    pub lands: Vec<SoundId>,
    pub steps: Vec<SoundId>,
    pub swings: Vec<SoundId>,
    pub hits: Vec<SoundId>,
    pub parries: Vec<SoundId>,
    pub block_starts: Vec<SoundId>,
    pub blocks: Vec<SoundId>,
    pub deaths: Vec<SoundId>,
    pub deaths_outside: Vec<SoundId>,
    pub typing_starts: Vec<SoundId>,
    pub typing_ends: Vec<SoundId>,
    pub talks: Vec<SoundId>,
    pub talks_on: Vec<SoundId>,
    pub wins: Vec<SoundId>,
    pub win_volume: f32,
}

impl Sounds {
    pub fn fighter(&self) -> Result<FighterSounds> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let character = Hierarchy::prefab(&self.files, &prefabs(&self.files, &main)?.character)?;
        let Some(rack) = character.child(0, "Weapons") else { return fail("the character has no weapons") };
        let weapons = character.nodes[rack].children.iter().map(|held| self.weapon(&character, *held));
        let of = |node: usize, script: &str, name: &str| {
            let Some(own) = character.script(node, script) else { return fail(format!("nobody has a {script}")) };
            self.choices(&own.at, &self.settings.read(&self.files, &own.at)?.values, name)
        };
        let Some(hand) = (0..character.nodes.len()).find(|node| character.script(*node, "PunchForce").is_some()) else {
            return fail("the character has no fists");
        };
        let (deaths, falls) = (of(0, "HealthHandler", "deathClips")?, of(0, "HealthHandler", "fallOutClips")?);
        let Some((_, chat)) =
            (0..character.nodes.len()).find_map(|node| Some((node, character.script(node, "ChatManager")?)))
        else {
            return fail("the character does not chat");
        };
        let chat_settings = self.settings.read(&self.files, &chat.at)?.values;
        let chats = |name: &str| -> Result<Vec<SoundId>> {
            Ok(self.sound_of(&chat.at, chat_settings.get(name)?)?.into_iter().collect())
        };
        let (game, manager) = main.find_script("GameManager")?;
        let game_settings = self.settings.read(&self.files, &manager.at)?.values;
        let mut speakers = main.active_descendants(game).into_iter().map(|node| self.volume(&main.nodes[node]));
        Ok(FighterSounds {
            weapons: weapons.collect::<Result<_>>()?,
            throws: of(0, "Fighting", "throws")?,
            jumps: of(0, "Movement", "jumpClips")?,
            lands: of(0, "CharacterInformation", "landClips")?,
            steps: of(0, "StepController", "steps")?,
            swings: of(0, "Fighting", "swings")?,
            hits: of(hand, "PunchForce", "clips")?,
            parries: of(hand, "PunchForce", "clipsBlock")?,
            block_starts: of(0, "BlockHandler", "clips")?,
            blocks: of(0, "BlockHandler", "blockConnectClips")?,
            deaths_outside: deaths[..falls.len().min(deaths.len())].to_vec(),
            deaths,
            typing_starts: chats("StartTypeClip")?,
            typing_ends: chats("endTypeClip")?,
            talks: chats("startBubbleClip")?,
            talks_on: chats("updateBubbleClip")?,
            wins: self.choices(&manager.at, &game_settings, "winClips")?,
            win_volume: speakers.find_map(Result::transpose).transpose()?.unwrap_or(1.0),
        })
    }

    fn volume(&self, raw: &RawNode) -> Result<Option<f32>> {
        Ok(AudioSource::of(&self.files, raw)?.map(|source| source.volume))
    }

    fn choices(&self, from: &Pointer, settings: &Record, name: &str) -> Result<Vec<SoundId>> {
        let Value::List(sounds) = settings.get(name)? else { return fail(format!("{name} is not a list")) };
        let found = sounds.iter().map(|sound| self.sound_of(from, sound)).collect::<Result<Vec<_>>>()?;
        Ok(found.into_iter().flatten().collect())
    }

    fn weapon(&self, character: &Hierarchy, held: usize) -> Result<WeaponSounds> {
        let Some(weapon) = character.script(held, "Weapon") else { return Ok(WeaponSounds::default()) };
        let settings = self.settings.read(&self.files, &weapon.at)?.values;
        let choices = |name: &str| self.choices(&weapon.at, &settings, name);
        let Value::Reference(shot) = settings.get("projectile")? else { return fail("a weapon that shoots no object") };
        let shot = self.files.follow(&weapon.at, *shot)?;
        let of_the_blade = |name: &str| match character.script(held, "PunchForce") {
            Some(blade) => self.choices(&blade.at, &self.settings.read(&self.files, &blade.at)?.values, name),
            None => Ok(vec![]),
        };
        let (hits, hit_volume) = shot.map_or(Ok((vec![], 0.0)), |shot| self.hits(&shot))?;
        Ok(WeaponSounds {
            shots: choices("clips")?,
            shot_volume: settings.number("volumeFix")?,
            shot_pitch: settings.number("pitchFix")?,
            varies: !settings.flag("canNoChangePitch")?,
            hits,
            hit_volume,
            drawn: choices("drawSounds")?,
            put_away: choices("dropSound")?,
            cuts: of_the_blade("clips")?,
            clashes: of_the_blade("clipsBlock")?,
        })
    }

    fn hits(&self, shot: &Pointer) -> Result<(Vec<Vec<SoundId>>, f32)> {
        let shot = Hierarchy::prefab(&self.files, shot)?;
        let bullet = (0..shot.nodes.len()).find_map(|node| Some((node, shot.script(node, "ProjectileCollision")?)));
        let Some((node, collision)) = bullet else { return Ok((vec![], 0.0)) };
        let settings = self.settings.read(&self.files, &collision.at)?.values;
        let hits = ["clips", "clips2"].map(|name| self.choices(&collision.at, &settings, name));
        let hits = hits.into_iter().collect::<Result<Vec<_>>>()?;
        Ok((
            hits.into_iter().filter(|choices| !choices.is_empty()).collect(),
            self.volume(&shot.nodes[node])?.unwrap_or(1.0),
        ))
    }
}

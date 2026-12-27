use super::{SoundId, Sounds};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::extract::{MAIN_SCENE, prefabs};
use crate::managed::{Record, Value};
use crate::unity::{Pointer, Reader, Result, fail};

const AUDIO_SOURCE: i32 = 82;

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
}

pub struct FighterSounds {
    pub weapons: Vec<WeaponSounds>,
    pub throws: Vec<SoundId>,
    pub wins: Vec<SoundId>,
    pub win_volume: f32,
}

fn volume(raw: &RawNode) -> Result<Option<f32>> {
    let Some(source) = raw.components.iter().find(|part| part.class == AUDIO_SOURCE) else { return Ok(None) };
    let mut data = source.at.read()?;
    data.pointer()?;
    data.script_bool()?;
    for _ in 0..2 {
        data.pointer()?;
    }
    data.script_bool()?;
    Reader::f32(&mut data).map(Some)
}

impl Sounds {
    pub fn fighter(&self) -> Result<FighterSounds> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let character = Hierarchy::prefab(&self.files, &prefabs(&self.files, &main)?.character)?;
        let Some(rack) = character.child(0, "Weapons") else { return fail("the character has no weapons") };
        let weapons = character.nodes[rack].children.iter().map(|held| self.weapon(&character, *held));
        let Some(fighting) = character.script(0, "Fighting") else { return fail("the character does not fight") };
        let settings = self.settings.read(&self.files, &fighting.at)?.values;
        let (game, manager) = main.find_script("GameManager")?;
        let game_settings = self.settings.read(&self.files, &manager.at)?.values;
        let mut volumes = main.active_descendants(game).into_iter().map(|node| volume(&main.nodes[node]));
        Ok(FighterSounds {
            weapons: weapons.collect::<Result<_>>()?,
            throws: self.choices(&fighting.at, &settings, "throws")?,
            wins: self.choices(&manager.at, &game_settings, "winClips")?,
            win_volume: volumes.find_map(Result::transpose).transpose()?.unwrap_or(1.0),
        })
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
            volume(&shot.nodes[node])?.unwrap_or(1.0),
        ))
    }
}

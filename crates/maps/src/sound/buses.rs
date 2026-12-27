use super::Sounds;
use crate::extract::MAIN_SCENE;
use crate::extract::hierarchy::Hierarchy;
use crate::managed::Value;
use crate::model::Curve;
use crate::unity::{Reader, Result, fail};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Bus {
    #[default]
    Unmixed,
    Music,
    Effects,
    BlackHole,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Duck {
    pub threshold: f32,
    pub ratio: f32,
    pub attack_seconds: f32,
    pub release_seconds: f32,
    pub gain: f32,
    pub knee: f32,
    pub share_of_the_other: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Buses {
    pub music_ducks: Duck,
    pub effects_duck: Duck,
    pub decibels_of_an_option: Curve,
}

struct Effect {
    kind: i32,
    group: usize,
    settings: Vec<usize>,
}

const DUCKS: i32 = -5;
const MUSIC: usize = 2;
const EFFECTS: usize = 3;

impl Bus {
    pub(crate) fn of(group: &str) -> Result<Self> {
        match group {
            "Music" => Ok(Self::Music),
            "BlackHole" => Ok(Self::BlackHole),
            "SFX" | "Player" | "Environment" | "Interface" | "Weapon" | "IntroEffects" => Ok(Self::Effects),
            other => fail(format!("an unknown sound group: {other}")),
        }
    }
}

fn group(data: &mut Reader) -> Result<()> {
    data.floats::<3>()?;
    data.bytes(3)?;
    data.align();
    Ok(())
}

fn effect(data: &mut Reader) -> Result<Effect> {
    let (kind, group) = (data.i32()?, data.u32()? as usize);
    for _ in 0..3 {
        data.u32()?;
    }
    data.script_bool()?;
    let settings = data.list(Reader::u32)?.into_iter().map(|index| index as usize).collect();
    Ok(Effect { kind, group, settings })
}

fn snapshot(data: &mut Reader) -> Result<Vec<f32>> {
    data.u32()?;
    let values = data.list(Reader::f32)?;
    data.list(Reader::u32)?;
    data.list(Reader::u32)?;
    Ok(values)
}

fn mixer(mut data: Reader) -> Result<(Vec<Effect>, Vec<f32>)> {
    data.string()?;
    data.pointer()?;
    data.pointer()?;
    data.list(Reader::pointer)?;
    data.pointer()?;
    data.f32()?;
    data.script_bool()?;
    data.i32()?;
    data.list(group)?;
    data.list(Reader::floats::<4>)?;
    let effects = data.list(effect)?;
    data.list(Reader::floats::<4>)?;
    data.u32()?;
    let Some(values) = data.list(snapshot)?.into_iter().next() else { return fail("the mixer has no snapshot") };
    Ok((effects, values))
}

impl Sounds {
    pub fn buses(&self) -> Result<Buses> {
        let main = Hierarchy::scene(&self.files, MAIN_SCENE)?;
        let (_, manager) = main.find_script("AudioManager")?;
        let settings = self.settings.read(&self.files, &manager.at)?.values;
        let Value::Reference(master) = settings.get("masterMixer")? else { return fail("the game has no mixer") };
        let Some(master) = self.files.follow(&manager.at, *master)? else { return fail("the game has no mixer") };
        let (effects, values) = mixer(master.read()?)?;
        let value = |index: usize| values.get(index).copied().map_or_else(|| fail("the mixer misses a value"), Ok);
        let duck = |group: usize| -> Result<Duck> {
            let Some(own) = effects.iter().find(|effect| (effect.kind, effect.group) == (DUCKS, group)) else {
                return fail("nothing ducks");
            };
            let settings = own.settings.iter().map(|index| value(*index)).collect::<Result<Vec<f32>>>()?;
            let [threshold, ratio, attack_seconds, release_seconds, gain, knee, share_of_the_other] = settings[..]
            else {
                return fail("ducking has other settings than expected");
            };
            Ok(Duck { threshold, ratio, attack_seconds, release_seconds, gain, knee, share_of_the_other })
        };
        Ok(Buses {
            music_ducks: duck(MUSIC)?,
            effects_duck: duck(EFFECTS)?,
            decibels_of_an_option: settings.curve("curve")?.clone(),
        })
    }
}

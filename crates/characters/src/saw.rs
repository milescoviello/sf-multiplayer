use serde::{Deserialize, Serialize};

use sf_maps::managed::Record;
use sf_maps::{CharacterPart, Curve, FormatError, Result};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::turn_turn;
use sf_physics::unity::{Local, Object, stored_rotation};

use super::anatomy::Limb;
use super::{FromScript, Spin, read};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Saw {
    pub root: usize,
    pub spin: usize,
    pub particle: usize,
    pub teeth: Vec<usize>,
    pub mask: u32,
    pub follow: usize,
    pub follow_multiplier: f32,
    pub follow_cap: [f32; 2],
    pub follow_cap_top: [f32; 2],
    pub degrees_per_second: [f32; 3],
    pub spin_when_shooting: bool,
    pub ignore_character_stuff: bool,
    pub spin_seconds_to_start: f32,
    pub spin_seconds_before_starting: f32,
    pub spin_start_curve: Curve,
    pub volume: f32,
    pub cutoff: f32,
}

#[derive(Clone, Debug)]
pub struct SawState {
    pub hit_value: f32,
    pub volume: f32,
    pub cutoff: f32,
    pub spin: Quat,
    pub spin_multiplier: f32,
    pub spin_started: f32,
    pub spin_delay: f32,
    pub particle: Option<Local>,
}

impl SawState {
    pub fn new(saw: &Saw) -> Self {
        Self {
            hit_value: 0.0,
            volume: saw.volume,
            cutoff: saw.cutoff,
            spin: Quat::IDENTITY,
            spin_multiplier: 1.0,
            spin_started: f32::from(saw.spin_seconds_to_start == 0.0),
            spin_delay: saw.spin_seconds_before_starting,
            particle: None,
        }
    }
}

fn below(parts: &[CharacterPart], root: usize, node: usize) -> bool {
    std::iter::successors(Some(node), |node| parts[*node].parent).any(|above| above == root)
}

const UNIT: Vec3 = vec3(1.0, 1.0, 1.0);

pub fn local(anatomy: &crate::Anatomy, node: usize) -> Local {
    let node = &anatomy.tree.nodes[node];
    let [x, y, z, w] = node.rotation;
    Local {
        position: Vec3::from_array(node.position),
        rotation: Quat { x, y, z, w },
        scale: Vec3::from_array(node.scale),
    }
}

fn clamp(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

pub fn root_transform(saw: &Saw, mut root: Transform) -> Transform {
    root.position *= saw.follow_multiplier;
    root.rotation = Quat::IDENTITY;
    if saw.follow_cap.iter().any(|limit| *limit != 0.0) {
        root.position.y = clamp(root.position.y, saw.follow_cap[1], saw.follow_cap_top[1]);
        root.position.z = clamp(root.position.z, saw.follow_cap[0], saw.follow_cap_top[0]);
    }
    root
}

pub fn object_for(anatomy: &crate::Anatomy, saw: &Saw, state: &SawState, root: Transform, node: usize) -> Object {
    let mut chain = Vec::new();
    let mut current = node;
    while current != saw.root {
        chain.push((current, local(anatomy, current)));
        current = anatomy.tree.nodes[current].parent.expect("a saw node has a parent") as usize;
    }
    let mut object = Object::world().holding_at(&root, UNIT);
    for (node, mut own) in chain.into_iter().rev() {
        if node == saw.spin {
            own.rotation = stored_rotation(turn_turn(own.rotation, state.spin));
        }
        if node == saw.particle
            && let Some(particle) = state.particle
        {
            own = particle;
        }
        object = object.holding(own);
    }
    object
}

fn script<'a>(part: &'a CharacterPart, name: &str) -> Option<&'a Record> {
    part.scripts.iter().find(|script| script.script.name.as_ref() == name).map(|script| &script.values)
}

impl Saw {
    pub(crate) fn of(parts: &[CharacterPart]) -> Result<Option<Self>> {
        let mut found = None;
        for (index, part) in parts.iter().enumerate() {
            if let Some(settings) = read::<SawSettings>(part)? {
                found = Some((index, settings));
                break;
            }
        }
        let Some((root, settings)) = found else { return Ok(None) };
        let root_part = &parts[root];
        let audio = root_part.audio.as_ref().ok_or_else(|| FormatError("the saw has no audio source".into()))?;
        let spin = (root + 1..parts.len())
            .find(|index| below(parts, root, *index) && script(&parts[*index], "Spin").is_some())
            .ok_or_else(|| FormatError("the saw has no spin".into()))?;
        let spin_part = &parts[spin];
        let spin_settings =
            read::<Spin>(spin_part)?.ok_or_else(|| FormatError("the saw spin has no settings".into()))?;
        let spin_values = script(spin_part, "Spin").expect("the saw spin script was found");
        let particle = (root + 1..parts.len())
            .find(|index| below(parts, root, *index) && parts[*index].particle)
            .ok_or_else(|| FormatError("the saw has no particle system".into()))?;
        let follow_settings = script(root_part, "FollowTransform")
            .ok_or_else(|| FormatError("the saw does not follow a target".into()))?;
        let target = follow_settings.part("target")?.ok_or_else(|| FormatError("the saw follows no target".into()))?;
        let follow = Limb::named(&parts[target].name)
            .map(|limb| limb as usize)
            .ok_or_else(|| FormatError(format!("the saw follows {}, which is not a limb", parts[target].name)))?;
        Ok(Some(Self {
            root,
            spin,
            particle,
            teeth: settings.teeth,
            mask: settings.mask,
            follow,
            follow_multiplier: follow_settings.number("multiplier")?,
            follow_cap: follow_settings.vector("cap")?,
            follow_cap_top: follow_settings.vector("capTop")?,
            degrees_per_second: spin_settings.degrees_per_second,
            spin_when_shooting: spin_settings.only_when_shooting,
            ignore_character_stuff: spin_values.flag("ignoreCharacterStuff")?,
            spin_seconds_to_start: spin_values.number("secondsToStart")?,
            spin_seconds_before_starting: spin_values.number("secondsBeforeStarting")?,
            spin_start_curve: spin_values.curve("startCurve")?.clone(),
            volume: audio.volume,
            cutoff: audio.cutoff,
        }))
    }
}

pub(crate) struct SawSettings {
    pub teeth: Vec<usize>,
    pub mask: u32,
}

impl FromScript for SawSettings {
    const SCRIPT: &'static str = "MutlipleRaycastParticles";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            teeth: values.parts("raycastObjects")?.into_iter().flatten().collect(),
            mask: values.integer("mask")? as u32,
        })
    }
}

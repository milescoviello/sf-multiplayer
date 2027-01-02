use serde::{Deserialize, Serialize};

use sf_maps::managed::Record;
use sf_maps::{CharacterPart, Curve, FormatError, Hazard, Node, Part, Result, Tree};
use sf_physics::ShapeId;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{clamp, turn_turn};
use sf_physics::unity::{Local, Object, stored_rotation};
use sf_stage::{Added, Stage};

use super::anatomy::{Limb, awake_below};
use super::armory::tree;
use super::weapon_events::{CalledPart, WeaponPart};
use super::{FromScript, Spin, read};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Saw {
    pub root: usize,
    pub spin: usize,
    pub particle: usize,
    pub sparks: Option<MutlipleRaycastParticles>,
    pub shell: Tree,
    pub shell_root: usize,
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
    pub spikes: Vec<CalledPart>,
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
    pub hangs: Object,
    pub(crate) spikes: Vec<WeaponPart>,
    shell: Tree,
    shell_root: usize,
    added: Option<Added>,
}

impl SawState {
    pub(crate) fn new(saw: &Saw, holder: &Object) -> Self {
        Self {
            hangs: above(&saw.shell, saw.shell_root, holder).holding(local_of(&saw.shell.nodes[saw.shell_root])),
            shell: saw.shell.clone(),
            shell_root: saw.shell_root,
            added: None,
            hit_value: 0.0,
            volume: saw.volume,
            cutoff: saw.cutoff,
            spin: Quat::IDENTITY,
            spin_multiplier: 1.0,
            spin_started: f32::from(saw.spin_seconds_to_start == 0.0),
            spin_delay: saw.spin_seconds_before_starting,
            particle: None,
            spikes: saw.spikes.iter().map(WeaponPart::new).collect(),
        }
    }

    pub(crate) fn switch_on(&mut self, stage: &mut Stage, holder: &Object, layer: u8) {
        self.shell.nodes[self.shell_root].active = true;
        self.shell.nodes.iter_mut().for_each(|node| node.layer = layer);
        self.added = Some(stage.switch_on(&self.shell, holder.pose()));
    }

    pub(crate) fn set_layer(&mut self, stage: &mut Stage, layer: u8) {
        let Some(added) = &self.added else { return };
        for node in 0..self.shell.nodes.len() {
            stage.set_layer(&mut self.shell, added, (node, layer));
        }
    }

    pub(crate) fn switch_off(&mut self, stage: &mut Stage, holder: &Object) {
        self.spikes.iter_mut().for_each(WeaponPart::on_disable);
        if let Some(mut added) = self.added.take() {
            stage.set_active(&mut self.shell, Some(holder.pose()), &mut added, (self.shell_root, false));
        }
    }

    pub(crate) fn late_update(&mut self, saw: &Saw, stage: &mut Stage, holder: &Object, followed: Vec3) {
        let Some(added) = &self.added else { return };
        let above = above(&self.shell, self.shell_root, holder);
        let world = Transform { position: saw.follows_to(followed), rotation: Quat::IDENTITY };
        let own = above.local(&world, UNIT);
        stage.put(&mut self.shell, holder.pose(), added, (self.shell_root, own));
        self.hangs = above.holding(own);
    }

    pub(crate) fn has_shell(&self, shape: ShapeId) -> bool {
        self.added.as_ref().is_some_and(|added| added.has_shape(shape))
    }

    pub(crate) fn hazard(&self) -> Option<Hazard> {
        let mut parts = self.shell.nodes.iter().flat_map(|node| &node.parts);
        parts.find_map(|part| if let Part::Collider(own) = part { own.hazard } else { None })
    }
}

fn below(parts: &[CharacterPart], root: usize, node: usize) -> bool {
    std::iter::successors(Some(node), |node| parts[*node].parent).any(|above| above == root)
}

const UNIT: Vec3 = vec3(1.0, 1.0, 1.0);

pub fn local(anatomy: &crate::Anatomy, node: usize) -> Local {
    local_of(&anatomy.tree.nodes[node])
}

fn local_of(node: &Node) -> Local {
    let [x, y, z, w] = node.rotation;
    Local {
        position: Vec3::from_array(node.position),
        rotation: Quat { x, y, z, w },
        scale: Vec3::from_array(node.scale),
    }
}

fn above(tree: &Tree, node: usize, holder: &Object) -> Object {
    let root = Object::world().holding_at(&holder.pose(), local_of(&tree.nodes[0]).scale);
    tree.nodes.iter().take(node).skip(1).fold(root, |above, node| above.holding(local_of(node)))
}

pub fn object_for(anatomy: &crate::Anatomy, saw: &Saw, state: &SawState, node: usize) -> Object {
    let mut chain = Vec::new();
    let mut current = node;
    while current != saw.root {
        chain.push((current, local(anatomy, current)));
        current = anatomy.tree.nodes[current].parent.expect("a saw node has a parent") as usize;
    }
    let mut object = state.hangs.clone();
    for (node, mut own) in chain.into_iter().rev() {
        if let Some(spike) = state.spikes.iter().find(|spike| spike.part == node) {
            own.scale = spike.scale;
        }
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
    pub(crate) fn of(parts: &[CharacterPart], needed_objects: &[usize]) -> Result<Option<Self>> {
        let found = needed_objects
            .iter()
            .find_map(|part| Some((*part, read::<MutlipleRaycastParticles>(&parts[*part]).transpose()?)));
        let Some((root, sparks)) = found else { return Ok(None) };
        let sparks = Some(sparks?);
        let (shell, kept) = tree(parts, root)?;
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
            sparks,
            shell,
            shell_root: kept.iter().position(|part| *part == root).unwrap_or_default(),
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
            spikes: CalledPart::animated(parts, awake_below(parts, root))?,
        }))
    }

    fn follows_to(&self, target: Vec3) -> Vec3 {
        let mut position = target * self.follow_multiplier;
        if self.follow_cap.iter().any(|limit| *limit != 0.0) {
            position.y = clamp(position.y, self.follow_cap[1], self.follow_cap_top[1]);
            position.z = clamp(position.z, self.follow_cap[0], self.follow_cap_top[0]);
        }
        position
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MutlipleRaycastParticles {
    pub teeth: Vec<usize>,
    pub mask: u32,
}

impl FromScript for MutlipleRaycastParticles {
    const SCRIPT: &'static str = "MutlipleRaycastParticles";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            teeth: values.parts("raycastObjects")?.into_iter().flatten().collect(),
            mask: values.integer("mask")? as u32,
        })
    }
}

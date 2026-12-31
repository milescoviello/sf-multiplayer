use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sf_maps::{CharacterPart, Makes, Node, Part, Result, Tree, fail};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_stage::count_the_draws_of_a_copy;

use crate::armory::{Armament, armory};
use crate::boss_health::BossHealth;
use crate::shots::Shot;
use crate::{
    Balance, BlockHandler, BodyPart, CharacterInformation, Fighting, GrabHandler, HealthHandler, JointAnimation,
    Movement, PunchForce, RigidbodyMovement, RigidbodySettings, Rotation, SetMovementAbility, Standing, StepController,
    Wings, read,
};

const BODIES: &str = "Rigidbodies";
const AIM: &str = "AimTarget";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Limb {
    Head,
    Neck,
    LeftArm,
    LeftElbow,
    LeftHand,
    RightArm,
    RightElbow,
    RightHand,
    Torso,
    Hip,
    LeftLeg,
    LeftKnee,
    RightLeg,
    RightKnee,
}

impl Limb {
    pub const ALL: [Self; 14] = [
        Self::Head,
        Self::Neck,
        Self::LeftArm,
        Self::LeftElbow,
        Self::LeftHand,
        Self::RightArm,
        Self::RightElbow,
        Self::RightHand,
        Self::Torso,
        Self::Hip,
        Self::LeftLeg,
        Self::LeftKnee,
        Self::RightLeg,
        Self::RightKnee,
    ];

    pub fn named(name: &str) -> Option<Self> {
        NAMES.iter().position(|own| *own == name).map(|index| Self::ALL[index])
    }

    pub fn is_a_knee(self) -> bool {
        matches!(self, Self::LeftKnee | Self::RightKnee)
    }
}

const NAMES: [&str; 14] = [
    "Head",
    "Neck",
    "Arm_Left",
    "Elbow_Left",
    "Hand_Left",
    "Arm_Right",
    "Elbow_Right",
    "Hand_Right",
    "Torso",
    "Hip",
    "Leg_Left",
    "Knee_Left",
    "Leg_Right",
    "Knee_Right",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Anatomy {
    pub tree: Tree,
    pub nodes: Vec<usize>,
    pub information: CharacterInformation,
    pub standing: Standing,
    pub movement: Movement,
    pub rotation: Rotation,
    pub rigidbody_settings: RigidbodySettings,
    pub grab_handler: GrabHandler,
    pub block_handler: BlockHandler,
    pub step_controller: StepController,
    pub balance: Balance,
    pub fighting: Fighting,
    pub punch_forces: Vec<Option<PunchForce>>,
    pub health_handler: HealthHandler,
    pub movement_ability: SetMovementAbility,
    pub armory: Arc<[Armament]>,
    pub makes: Arc<Makes>,
    pub bursts: Arc<Vec<Shot>>,
    pub hand_scale: Vec3,
    pub hip_scale: Vec3,
    pub body_parts: Vec<BodyPart>,
    pub aim_distance: f32,
    pub aim_starts_at: Quat,
    pub joint_animations: Vec<(usize, JointAnimation)>,
    pub knee_forces: Vec<(usize, Vec3)>,
    pub random_durations: Vec<f32>,
    pub parry_particles: usize,
}

fn flesh(limb: &CharacterPart) -> Result<BodyPart> {
    let own = needed::<BodyPart>(limb)?;
    Ok(BodyPart { is_gun: false, ..own })
}

pub(crate) fn body_part(part: &CharacterPart) -> Result<Option<Part>> {
    let own = part.scripts.iter().find(|own| own.script.name.as_ref() == <BodyPart as crate::FromScript>::SCRIPT);
    own.map(|own| Ok(Part::Flesh { softness: own.values.number("multiplier")? })).transpose()
}

fn is_active(parts: &[CharacterPart], part: usize) -> bool {
    std::iter::successors(Some(part), |part| parts[*part].parent).all(|part| parts[part].active)
}

fn random_durations<'a>(awake: impl Iterator<Item = &'a CharacterPart>) -> Result<Vec<f32>> {
    let animations =
        awake.flat_map(|part| &part.scripts).filter(|script| script.script.name.as_ref() == "CodeAnimation");
    animations.map(|script| script.values.number("aditionalRandomDuration")).collect()
}

pub(crate) fn random_durations_below(
    parts: &[CharacterPart],
    top: usize,
    counts: impl Fn(usize) -> bool,
) -> Result<Vec<f32>> {
    let above = |part: usize| std::iter::successors(Some(part), |part| parts[*part].parent);
    let is_below = |part: &usize| above(*part).any(|above| above == top);
    let is_active = |part: &usize| above(*part).take_while(|above| *above != top).all(|above| parts[above].active);
    let awake = (top..parts.len()).filter(|part| is_below(part) && is_active(part) && counts(*part));
    random_durations(awake.map(|part| &parts[part]))
}

fn parry_particles(parts: &[CharacterPart]) -> usize {
    let carries = |part: usize| parts[part].scripts.iter().any(|own| own.script.name.as_ref() == "ParryParticle");
    let is_below = |part: usize| std::iter::successors(Some(part), |part| parts[*part].parent).any(carries);
    (0..parts.len()).filter(|part| parts[*part].particle && is_active(parts, *part) && is_below(*part)).count()
}

fn needed<S: crate::FromScript>(root: &CharacterPart) -> Result<S> {
    read::<S>(root)?.map_or_else(|| fail(format!("the character has no {}", S::SCRIPT)), Ok)
}

impl Anatomy {
    pub fn read(parts: &[CharacterPart]) -> Result<Self> {
        let Some(root) = parts.first() else { return fail("an empty character") };
        let Some(holder) = parts.iter().position(|part| part.name == BODIES && part.parent == Some(0)) else {
            return fail("a character without bodies");
        };
        let nodes = NAMES.map(|name| parts.iter().position(|part| part.name == name && part.parent == Some(holder)));
        let Some(nodes) = nodes.into_iter().collect::<Option<Vec<usize>>>() else {
            return fail("a character without all of its limbs");
        };
        let carries = |part: &&CharacterPart| part.scripts.iter().any(|script| script.script.name.as_ref() == AIM);
        let Some(target) = parts.iter().find(carries) else { return fail("a character without an aim") };
        let Some(base) = target.parent.map(|base| &parts[base]) else { return fail("an aim without a base") };
        let [x, y, z, w] = base.rotation;
        let aim_starts_at = Quat { x, y, z, w };
        let limb = |part: Option<usize>| part.and_then(|part| nodes.iter().position(|node| *node == part));
        let to_limbs = |rigs: &mut Vec<RigidbodyMovement>| rigs.iter_mut().for_each(|rig| rig.body = limb(rig.body));
        let (mut standing, mut movement) = (needed::<Standing>(root)?, needed::<Movement>(root)?);
        let mut fighting = needed::<Fighting>(root)?;
        fighting.use_this_rig = limb(fighting.use_this_rig);
        fighting.move_these_as_well.iter_mut().for_each(|own| own.body = limb(own.body));
        to_limbs(&mut standing.rigs_to_lift);
        to_limbs(&mut movement.rigs_to_move);
        standing.duck_rig = limb(standing.duck_rig);
        let mut movement_ability = needed::<SetMovementAbility>(root)?;
        movement_ability.wings = Wings::read(parts)?;
        let bar = parts.iter().find_map(|part| read::<BossHealth>(part).transpose());
        movement_ability.boss_health = bar.transpose()?.unwrap_or_default();
        let rig = &mut movement_ability.wings.add_force_by_wobble.rig;
        *rig = limb(*rig);
        let mut joint_animations = Vec::new();
        let mut knee_forces = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            joint_animations.extend(read::<JointAnimation>(&parts[*node])?.map(|animation| (index, animation)));
            let force = parts[*node].constant_force.map(|force| force.force);
            knee_forces.extend(force.map(|[x, y, z]| (index, vec3(x, y, z))));
        }
        let scale = |limb: Limb| {
            let [x, y, z] = parts[nodes[limb as usize]].scale;
            vec3(x, y, z)
        };
        Ok(Self {
            tree: tree(parts, holder)?,
            information: needed(root)?,
            rotation: needed(root)?,
            rigidbody_settings: needed(root)?,
            grab_handler: needed(root)?,
            block_handler: needed(root)?,
            step_controller: needed(root)?,
            balance: needed(root)?,
            fighting,
            punch_forces: nodes.iter().map(|node| read(&parts[*node])).collect::<Result<_>>()?,
            health_handler: needed(root)?,
            movement_ability,
            armory: armory(parts)?.into(),
            makes: Arc::default(),
            bursts: Arc::default(),
            hand_scale: scale(Limb::RightHand),
            hip_scale: scale(Limb::Hip),
            body_parts: nodes.iter().map(|node| flesh(&parts[*node])).collect::<Result<_>>()?,
            aim_distance: target.position[2],
            aim_starts_at,
            standing,
            movement,
            joint_animations,
            knee_forces,
            random_durations: random_durations(
                parts.iter().enumerate().filter(|(index, _)| is_active(parts, *index)).map(|(_, part)| part),
            )?,
            parry_particles: parry_particles(parts),
            nodes,
        })
    }
}

impl Anatomy {
    #[must_use]
    pub fn with_drops(mut self, drops: Vec<Option<Tree>>) -> Self {
        for (armament, drop) in Arc::make_mut(&mut self.armory).iter_mut().zip(drops) {
            armament.drop = drop;
        }
        self
    }

    #[must_use]
    pub fn with_makes(mut self, makes: Makes) -> Self {
        for (armament, tree) in Arc::make_mut(&mut self.armory).iter_mut().zip(&makes.shots) {
            armament.draws_when_a_shot_awakes = tree.as_ref().map_or(0, count_the_draws_of_a_copy);
            if let (Some(shot), Some(tree)) = (&mut armament.shot, tree) {
                shot.act_as(tree);
            }
        }
        self.makes = Arc::new(makes);
        self
    }

    #[must_use]
    pub fn with_bursts(mut self, effects: &[sf_maps::draw::Shot]) -> Self {
        let mut bursts: Vec<Shot> = effects.iter().map(Shot::of).collect();
        bursts.iter_mut().zip(&self.makes.effects).for_each(|(shot, tree)| shot.act_as(tree));
        self.bursts = Arc::new(bursts);
        self
    }

    #[must_use]
    pub fn with_shots(mut self, shots: &[Option<sf_maps::draw::Shot>]) -> Self {
        for (armament, shot) in Arc::make_mut(&mut self.armory).iter_mut().zip(shots) {
            armament.shot = shot.as_ref().map(Shot::of);
        }
        self
    }
}

fn tree(parts: &[CharacterPart], holder: usize) -> Result<Tree> {
    let node = |(index, part): (usize, &CharacterPart)| {
        let mut held = Vec::new();
        let belongs = part.parent == Some(holder);
        if let Some(body) = part.body.as_ref().filter(|_| belongs) {
            held.push(Part::Body(body.clone()));
        }
        for collider in part.colliders.iter().filter(|_| belongs) {
            held.push(Part::Collider(collider.clone()));
        }
        held.extend(body_part(part)?.filter(|_| belongs));
        for joint in part.joints.iter().filter(|_| belongs) {
            let connected = joint.connected.map(|other| other as u32);
            held.push(Part::Joint(sf_maps::Joint { connected, ..joint.joint.clone() }));
        }
        Ok(Node {
            name: part.name.clone(),
            parent: part.parent.map(|parent| parent as u32),
            active: part.active && index < parts.len(),
            layer: part.layer,
            position: part.position,
            rotation: part.rotation,
            scale: part.scale,
            parts: held,
            file_orders: vec![],
        })
    };
    Ok(Tree { name: "Character".into(), nodes: parts.iter().enumerate().map(node).collect::<Result<_>>()? })
}

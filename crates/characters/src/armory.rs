use serde::{Deserialize, Serialize};
use sf_maps::{CharacterPart, Node, Part, Result, Shape, Tree, fail};
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::Local;

use crate::anatomy::{body_part, random_durations_below};
use crate::saw::Saw;
use crate::shots::Shot;
use crate::zones::{Effect, Trigger, Zone};
use crate::{BodyPart, BowHandler, FromScript, KeepUpUsingDot, PunchForce, Spin, Weapon, WeaponEvents, read};

const RACK: &str = "Weapons";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Armament {
    pub name: String,
    pub tree: Tree,
    pub node: usize,
    pub parts: Vec<usize>,
    pub grip: Local,
    pub grip_follows_the_aim: Option<usize>,
    pub aimers: Vec<usize>,
    pub events: WeaponEvents,
    pub muzzle: Vec<Local>,
    pub settings: Weapon,
    pub upright: Option<KeepUpUsingDot>,
    pub punch_forces: Vec<(usize, PunchForce)>,
    pub body_part: Option<BodyPart>,
    pub blinks: bool,
    pub leftover: Option<Leftover>,
    pub zone: Option<Zone>,
    pub spin: Option<(usize, Spin)>,
    pub bow: Option<BowHandler>,
    pub drop: Option<Tree>,
    pub shot: Option<Shot>,
    pub draws_when_a_shot_awakes: usize,
    pub saw: Option<Saw>,
    pub durations_of_what_it_needs: Vec<f32>,
    pub durations_of_its_parts: Vec<f32>,
}

/// Four weapons for the hand still hold the one that lies on the ground. Nothing can touch it, but until it is gone it
/// takes numbers of the engine, and the order of the solver follows those.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Leftover {
    pub node: usize,
    pub hover_force: f32,
    pub seconds_left: f32,
}

impl Armament {
    pub fn node_of_the_zone(&self) -> Option<usize> {
        let zone = self.zone?;
        self.parts.iter().position(|part| *part == zone.part)
    }
}

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x, y, z)
}

fn local(part: &CharacterPart) -> Local {
    let [x, y, z, w] = part.rotation;
    Local { position: vector(part.position), rotation: Quat { x, y, z, w }, scale: vector(part.scale) }
}

pub(crate) fn carries(part: &CharacterPart, script: &str) -> bool {
    part.scripts.iter().any(|own| own.script.name.as_ref() == script)
}

pub fn armory(parts: &[CharacterPart]) -> Result<Vec<Armament>> {
    let Some(rack) = parts.iter().position(|part| part.name == RACK && part.parent == Some(0)) else {
        return fail("a character without a place for its weapons");
    };
    let weapons = (0..parts.len()).filter(|part| parts[*part].parent == Some(rack));
    weapons.map(|weapon| armament(parts, weapon)).collect()
}

fn armament(parts: &[CharacterPart], weapon: usize) -> Result<Armament> {
    let part = &parts[weapon];
    let Some(settings) = read::<Weapon>(part)? else { return fail(format!("{} is no weapon", part.name)) };
    let Some(grip_part) = parts.iter().position(|child| child.parent == Some(weapon)) else {
        return fail(format!("{} has no place for the hand", part.name));
    };
    let grip = &parts[grip_part];
    let above = |start: usize| std::iter::successors(Some(start), |part| parts[*part].parent);
    let within = |part: usize| above(part).any(|above| above == weapon);
    let muzzle = (weapon..parts.len()).find(|part| within(*part) && carries(&parts[*part], "Shoot"));
    let muzzle = muzzle.map(|muzzle| above(muzzle).take_while(|part| *part != weapon).map(|part| local(&parts[part])));
    let (tree, kept) = tree(parts, weapon)?;
    let node = kept.iter().position(|part| *part == weapon).unwrap_or_default();
    let spins = kept.iter().enumerate().skip(node).filter(|(_, part)| parts[**part].parent == Some(weapon));
    let spins =
        spins.filter_map(|(node, part)| Some(read::<Spin>(&parts[*part]).transpose()?.map(|spin| (node, spin))));
    let place = |part: usize| kept.iter().position(|kept| *kept == part).unwrap_or_default();
    let bow = kept.iter().find_map(|part| read::<BowHandler>(&parts[*part]).transpose()).transpose()?;
    let bow = bow.map(|mut own| {
        own.limbs = own.limbs.map(|(part, degrees)| (place(part), degrees));
        own.string = place(own.string);
        own
    });
    let saw = Saw::of(parts, &settings.needed_objects)?;
    let needed = settings.needed_objects.iter().map(|needed| random_durations_below(parts, *needed, |_| true));
    let durations_of_what_it_needs = needed.collect::<Result<Vec<_>>>()?.concat();
    let events = events(parts, weapon)?;
    let durations_of_its_parts = random_durations_below(parts, weapon, |part| !events.has_part(part))?;
    let punch_forces = kept.iter().enumerate();
    let punch_forces = punch_forces
        .filter_map(|(node, part)| read::<PunchForce>(&parts[*part]).transpose().map(|own| Ok((node, own?))));
    Ok(Armament {
        name: part.name.clone(),
        leftover: leftover(parts, &kept)?,
        tree,
        node,
        parts: kept.clone(),
        grip: local(grip),
        grip_follows_the_aim: carries(grip, "FollowRotation").then_some(grip_part),
        aimers: kept.iter().copied().filter(|part| within(*part) && carries(&parts[*part], "FollowRotation")).collect(),
        muzzle: muzzle.map(Iterator::collect).unwrap_or_default(),
        events,
        settings,
        upright: read(part)?,
        punch_forces: punch_forces.collect::<Result<_>>()?,
        blinks: carries(part, "Blink"),
        zone: zone(parts, weapon)?,
        spin: spins.collect::<Result<Vec<_>>>()?.first().copied(),
        bow,
        drop: None,
        shot: None,
        draws_when_a_shot_awakes: 0,
        saw,
        durations_of_what_it_needs,
        durations_of_its_parts,
        body_part: read(part)?,
    })
}

fn events(parts: &[CharacterPart], weapon: usize) -> Result<WeaponEvents> {
    let script = parts[weapon].scripts.iter().find(|own| own.script.name.as_ref() == Weapon::SCRIPT);
    script.map_or_else(|| Ok(WeaponEvents::default()), |own| WeaponEvents::read(parts, &own.values))
}

fn node_of(part: &CharacterPart, parent: Option<u32>, parts: Vec<Part>) -> Node {
    Node {
        name: part.name.clone(),
        parent,
        active: part.active,
        layer: part.layer,
        position: part.position,
        rotation: part.rotation,
        scale: part.scale,
        parts,
        file_orders: vec![],
    }
}

fn leftover(parts: &[CharacterPart], kept: &[usize]) -> Result<Option<Leftover>> {
    for (node, part) in kept.iter().enumerate() {
        let values = |script: &str| parts[*part].scripts.iter().find(|own| own.script.name.as_ref() == script);
        if let Some((lying, removed)) = values("WeaponPickUp").zip(values("RemoveAfterSeconds")) {
            let hover_force = lying.values.number("upForce")?;
            return Ok(Some(Leftover { node, hover_force, seconds_left: removed.values.number("time")? }));
        }
    }
    Ok(None)
}

fn effect(part: &CharacterPart) -> Result<Option<Effect>> {
    let values = |script: &str| part.scripts.iter().find(|own| own.script.name.as_ref() == script);
    if let Some(burns) = values("TriggerDamage") {
        return Ok(Some(Effect::Burns {
            damage_per_second: burns.values.number("damagePerSecond")?,
            push_per_second: burns.values.number("forcePerSecond")?,
        }));
    }
    let Some(blows) = values("AddForceByTrigger") else { return Ok(None) };
    Ok(Some(Effect::Blows { force: blows.values.number("force")?, range: blows.values.number("range")? }))
}

fn zone(parts: &[CharacterPart], weapon: usize) -> Result<Option<Zone>> {
    let children = || (weapon..parts.len()).filter(|part| parts[*part].parent == Some(weapon));
    for child in children() {
        let part = &parts[child];
        let below = (child + 1..parts.len()).filter(|part| parts[*part].parent == Some(child));
        let mut trigger = None;
        for holder in std::iter::once(child).chain(below) {
            let shape = parts[holder].colliders.iter().find(|collider| collider.trigger).map(|own| &own.shape);
            if let (Some(effect), Some(Shape::Box { center, size })) = (effect(&parts[holder])?, shape) {
                let within = (holder != child).then(|| local(&parts[holder]));
                trigger = Some(Trigger { effect, within, center: vector(*center), size: vector(*size) });
            }
        }
        let sight = part.scripts.iter().find(|own| own.script.name.as_ref() == "RayCast");
        let layers = sight.map(|sight| sight.values.integer("mask")).transpose()?;
        if trigger.is_some() || layers.is_some() {
            let is_always_on = !carries(&parts[weapon], "EnableObjectIfActive");
            let stops_at_layers = layers.map(|layers| layers as u32);
            return Ok(Some(Zone { part: child, at: local(part), is_always_on, stops_at_layers, trigger }));
        }
    }
    Ok(None)
}

pub(crate) fn tree(parts: &[CharacterPart], weapon: usize) -> Result<(Tree, Vec<usize>)> {
    let mut kept: Vec<usize> = std::iter::successors(Some(weapon), |part| parts[*part].parent).collect();
    kept.reverse();
    let root = kept.len() - 1;
    for (index, part) in parts.iter().enumerate().skip(weapon + 1) {
        if part.parent.is_some_and(|parent| kept[root..].contains(&parent)) {
            kept.push(index);
        }
    }
    let place = |part: usize| kept.iter().position(|kept| *kept == part).map(|place| place as u32);
    let node = |(index, part): (usize, &usize)| {
        let part = &parts[*part];
        let mut held = Vec::new();
        if index >= root {
            held.extend(part.body.iter().cloned().map(Part::Body));
            held.extend(part.colliders.iter().cloned().map(Part::Collider));
            held.extend(body_part(part)?);
            held.extend(part.constant_force.map(Part::ConstantForce));
            held.extend(carries(part, "RemoveOnLevelChange").then_some(Part::RemovedOnLevelChange));
            held.extend(part.joints.iter().map(|own| {
                Part::Joint(sf_maps::Joint { connected: own.connected.and_then(place), ..own.joint.clone() })
            }));
        }
        Ok(Node { active: part.active || index <= root, ..node_of(part, part.parent.and_then(place), held) })
    };
    let nodes = kept.iter().enumerate().map(node).collect::<Result<_>>()?;
    Ok((Tree { name: parts[weapon].name.clone(), nodes }, kept))
}

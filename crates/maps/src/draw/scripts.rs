use std::rc::Rc;

use super::{Art, Ghost, Spray};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::managed::Value;
use crate::unity::{Pointer, Result, fail};

impl Art {
    fn node(&self, hierarchy: &Hierarchy, at: &Pointer, value: &Value) -> Result<Option<usize>> {
        let Value::Reference(target) = value else { return fail("not an object") };
        hierarchy.owner(&self.files, at, *target)
    }

    /// The game switches the background of a map on itself when it brings the map in.
    pub(super) fn running_scripts(raw: &RawNode) -> Result<Vec<Rc<str>>> {
        let mut running = Vec::new();
        for (script, part) in raw.components.iter().filter_map(|part| Some((part.script.as_ref()?, part))) {
            if part.is_enabled()? || &**script == "BackGround" {
                running.push(script.clone());
            }
        }
        Ok(running)
    }

    pub(super) fn followed(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Option<usize>> {
        let script = raw.components.iter().find(|part| part.script.as_deref() == Some("FollowTransform"));
        let Some(script) = script else { return Ok(None) };
        self.node(hierarchy, &script.at, self.settings.read(&self.files, &script.at)?.values.get("target")?)
    }

    pub(super) fn glows(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Vec<usize>> {
        let script = raw.components.iter().find(|part| part.script.as_deref() == Some("EnableParticleIfActive"));
        let Some(script) = script else { return Ok(vec![]) };
        let settings = self.settings.read(&self.files, &script.at)?.values;
        let Value::List(systems) = settings.get("parts")? else { return fail("no list of particles") };
        let nodes: Result<Vec<_>> = systems.iter().map(|system| self.node(hierarchy, &script.at, system)).collect();
        Ok(nodes?.into_iter().flatten().collect())
    }

    pub(super) fn what_a_hole_sucks_in(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Option<usize>> {
        let script = raw.components.iter().find(|part| part.script.as_deref() == Some("BlackHole"));
        let Some(script) = script else { return Ok(None) };
        self.node(hierarchy, &script.at, self.settings.read(&self.files, &script.at)?.values.get("suck")?)
    }

    pub(super) fn ghost(&mut self, node: usize, raw: &RawNode) -> Result<Option<Ghost>> {
        let running = |name: &str| raw.components.iter().find(|part| part.script.as_deref() == Some(name));
        let (gun, platform) = (running("GhostGun"), running("GhostPlatform"));
        let Some(script) = gun.or(platform) else { return Ok(None) };
        let settings = self.settings.read(&self.files, &script.at)?.values;
        let mut material = |name: &str| {
            let Value::Reference(target) = settings.get(name)? else { return fail("no material") };
            self.material(&script.at, *target)
        };
        Ok(Some(if gun.is_some() {
            let on_material = material("on")?;
            Ghost { node, on_material, off_material: material("off")?, sprite_material: on_material }
        } else {
            let (off_material, sprite_material) = (material("offMat")?, material("spriteDefault")?);
            Ghost { node, on_material: None, off_material, sprite_material }
        }))
    }

    pub(super) fn beam_end(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Option<usize>> {
        let script = raw.components.iter().find(|part| part.script.as_deref() == Some("SetPositionByRayCast"));
        let Some(script) = script else { return Ok(None) };
        self.node(hierarchy, &script.at, self.settings.read(&self.files, &script.at)?.values.get("target")?)
    }

    pub(super) fn enabled_later(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Option<(usize, f32)>> {
        for (name, object, delay) in [("EnableAfterFrame", "obj", None), ("EnableObject", "go", Some("delay"))] {
            let Some(script) = raw.components.iter().find(|part| part.script.as_deref() == Some(name)) else {
                continue;
            };
            let settings = self.settings.read(&self.files, &script.at)?.values;
            let seconds = delay.map_or(Ok(0.0), |delay| settings.number(delay))?;
            return Ok(self.node(hierarchy, &script.at, settings.get(object)?)?.map(|node| (node, seconds)));
        }
        Ok(None)
    }

    pub(super) fn sprays(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Option<Vec<Spray>>> {
        let script = raw.components.iter().find(|part| part.script.as_deref() == Some("LaserRaycast"));
        let Some(script) = script else { return Ok(None) };
        let settings = self.settings.read(&self.files, &script.at)?.values;
        let (Value::List(systems), Value::List(numbers)) =
            (settings.get("hitParts")?, settings.get("particleNumbers")?)
        else {
            return fail("a beam without its particles");
        };
        let mut sprays = Vec::new();
        for (system, number) in systems.iter().zip(numbers) {
            let Value::Integer(particles) = number else { return fail("a number of particles that is no number") };
            let node = self.node(hierarchy, &script.at, system)?;
            sprays.extend(node.map(|node| Spray { node, particles: (*particles).try_into().unwrap_or_default() }));
        }
        Ok(Some(sprays))
    }
}

use super::{Art, Spray};
use crate::extract::hierarchy::{Hierarchy, RawNode};
use crate::managed::Value;
use crate::unity::{Pointer, Result, fail};

impl Art {
    fn node(&self, hierarchy: &Hierarchy, at: &Pointer, value: &Value) -> Result<Option<usize>> {
        let Value::Reference(target) = value else { return fail("not an object") };
        hierarchy.owner(&self.files, at, *target)
    }

    pub(super) fn followed(&self, hierarchy: &Hierarchy, raw: &RawNode) -> Result<Option<usize>> {
        let script = raw.components.iter().find(|part| part.script.as_deref() == Some("FollowTransform"));
        let Some(script) = script else { return Ok(None) };
        self.node(hierarchy, &script.at, self.settings.read(&self.files, &script.at)?.values.get("target")?)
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

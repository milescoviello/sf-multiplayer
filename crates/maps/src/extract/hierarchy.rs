use std::collections::HashMap;
use std::rc::Rc;

use super::components::{self, GameObject, RECT_TRANSFORM, TRANSFORM, Transform};
use crate::unity::{GameFiles, LocalPointer, Pointer, Result, fail};

pub struct Component {
    pub at: Pointer,
    pub class: i32,
    pub script: Option<Rc<str>>,
}

pub struct RawNode {
    pub object: GameObject,
    pub transform: Transform,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub components: Vec<Component>,
}

#[derive(Default)]
pub struct Hierarchy {
    pub nodes: Vec<RawNode>,
    owners: Vec<HashMap<(Rc<str>, i64), usize>>,
    components: HashMap<(Rc<str>, i64), usize>,
    instances: Vec<usize>,
}

impl Hierarchy {
    pub fn scene(files: &GameFiles, name: &str) -> Result<Self> {
        let file = files.file(name)?;
        let at = Pointer { file: file.clone(), file_name: name.into(), path: 0 };
        let mut hierarchy = Self::default();
        hierarchy.owners.push(HashMap::new());
        for &path in &file.order {
            if matches!(file.class(path), Some(TRANSFORM | RECT_TRANSFORM)) {
                let transform = Pointer { path, ..at.clone() };
                if components::transform(transform.read()?)?.parent.is_null() {
                    hierarchy.add(files, &transform, None, 0)?;
                }
            }
        }
        Ok(hierarchy)
    }

    pub fn prefab(files: &GameFiles, object: &Pointer) -> Result<Self> {
        let first = components::game_object(object.read()?)?.components.first().copied().unwrap_or_default();
        let Some(transform) = files.follow(object, first)? else { return fail("prefab without a transform") };
        let mut hierarchy = Self::default();
        hierarchy.owners.push(HashMap::new());
        hierarchy.add(files, &transform, None, 0)?;
        Ok(hierarchy)
    }

    pub fn branch(&self, files: &GameFiles, name: &str) -> Result<Self> {
        let is_it = |node: &&RawNode| {
            let above = std::iter::successors(Some(*node), |node| node.parent.map(|parent| &self.nodes[parent]));
            name.rsplit('/').zip(above).all(|(name, node)| name == node.object.name)
        };
        let Some(node) = self.nodes.iter().find(is_it) else {
            return fail(format!("no {name} in the scene"));
        };
        let mut branch = Self::default();
        branch.owners.push(HashMap::new());
        branch.add(files, &node.components[0].at, None, 0)?;
        Ok(branch)
    }

    pub fn extend(&mut self, other: Hierarchy) {
        let node_base = self.nodes.len();
        let instance_base = self.owners.len();
        for owners in other.owners {
            self.owners.push(owners.into_iter().map(|(key, node)| (key, node + node_base)).collect());
        }
        self.components.extend(other.components.into_iter().map(|(key, node)| (key, node + node_base)));
        self.instances.extend(other.instances.into_iter().map(|instance| instance + instance_base));
        for mut node in other.nodes {
            node.parent = node.parent.map(|parent| parent + node_base);
            node.children = node.children.into_iter().map(|child| child + node_base).collect();
            self.nodes.push(node);
        }
    }

    fn add(&mut self, files: &GameFiles, at: &Pointer, parent: Option<usize>, instance: usize) -> Result<usize> {
        let transform = components::transform(at.read()?)?;
        let Some(object_at) = files.follow(at, transform.object)? else { return fail("transform without an object") };
        let object = components::game_object(object_at.read()?)?;
        let index = self.nodes.len();
        self.owners[instance].insert(object_at.key(), index);
        self.components.insert(object_at.key(), index);
        let mut found = Vec::new();
        for component in &object.components {
            let Some(at) = files.follow(&object_at, *component)? else { continue };
            self.owners[instance].insert(at.key(), index);
            self.components.insert(at.key(), index);
            let class = at.class().unwrap_or_default();
            let script = (class == components::BEHAVIOUR).then(|| files.script_name(&at)).flatten();
            found.push(Component { at, class, script });
        }
        let children = transform.children.clone();
        self.nodes.push(RawNode { object, transform, parent, children: vec![], components: found });
        self.instances.push(instance);
        for child in children {
            if let Some(child) = files.follow(at, child)? {
                let child = self.add(files, &child, Some(index), instance)?;
                self.nodes[index].children.push(child);
            }
        }
        Ok(index)
    }

    pub fn owner(&self, files: &GameFiles, from: &Pointer, target: LocalPointer) -> Result<Option<usize>> {
        let Some(target) = files.follow(from, target)? else { return Ok(None) };
        let key = target.key();
        if let Some(&node) = self.components.get(&from.key()) {
            let instance = self.instances[node];
            let found = self.owners[instance].get(&key).copied();
            return Ok(found);
        }
        if self.owners.len() == 1 {
            let found = self.owners[0].get(&key).copied();
            return Ok(found);
        }
        Ok(None)
    }

    pub fn script(&self, node: usize, name: &str) -> Option<&Component> {
        self.nodes[node].components.iter().find(|component| component.script.as_deref() == Some(name))
    }

    pub fn find_script(&self, name: &str) -> Result<(usize, &Component)> {
        let found = (0..self.nodes.len()).find_map(|node| Some((node, self.script(node, name)?)));
        found.map_or_else(|| fail(format!("no {name} in the scene")), Ok)
    }

    pub fn active_descendants(&self, root: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut open = vec![root];
        while let Some(node) = open.pop() {
            if self.nodes[node].object.active {
                found.push(node);
                open.extend(self.nodes[node].children.iter().rev());
            }
        }
        found
    }

    pub fn child(&self, node: usize, name: &str) -> Option<usize> {
        self.nodes[node].children.iter().copied().find(|child| self.nodes[*child].object.name == name)
    }
}

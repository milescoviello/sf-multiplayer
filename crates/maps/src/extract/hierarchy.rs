use std::collections::HashMap;
use std::rc::Rc;

use super::components::{self, GameObject, RECT_TRANSFORM, TRANSFORM, Transform};
use crate::assets::Placed;
use crate::unity::{GameFiles, LocalPointer, Pointer, Result, fail};

#[derive(Clone)]
pub struct Component {
    pub at: Pointer,
    pub class: i32,
    pub script: Option<Rc<str>>,
}

impl Component {
    pub fn is_enabled(&self) -> Result<bool> {
        let mut data = self.at.read()?;
        data.pointer()?;
        data.script_bool()
    }
}

#[derive(Clone)]
pub struct RawNode {
    pub object: GameObject,
    pub transform: Transform,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub components: Vec<Component>,
}

#[derive(Default, Clone)]
pub struct Hierarchy {
    pub nodes: Vec<RawNode>,
    owners: Vec<HashMap<(Rc<str>, i64), usize>>,
    components: HashMap<(Rc<str>, i64), usize>,
    instances: Vec<usize>,
    made_later: MadeLater,
    pub above: Vec<Transform>,
}

pub type MadeLater = HashMap<(Rc<str>, i64), Vec<Pointer>>;

impl Hierarchy {
    pub fn nodes_with(&self, class: i32) -> impl Iterator<Item = usize> + '_ {
        let has_it = move |(_, raw): &(usize, &RawNode)| raw.components.iter().any(|part| part.class == class);
        self.nodes.iter().enumerate().filter(has_it).map(|(node, _)| node)
    }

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
        self.branch_with(files, name, MadeLater::new())
    }

    pub fn branch_with(&self, files: &GameFiles, name: &str, made_later: MadeLater) -> Result<Self> {
        let is_it = |node: &&RawNode| {
            let above = std::iter::successors(Some(*node), |node| node.parent.map(|parent| &self.nodes[parent]));
            name.rsplit('/').zip(above).all(|(name, node)| name == node.object.name)
        };
        let Some(node) = self.nodes.iter().find(is_it) else {
            return fail(format!("no {name} in the scene"));
        };
        let parent = |node: &&RawNode| node.parent.map(|parent| &self.nodes[parent]);
        let above = std::iter::successors(parent(&node), parent).map(|node| node.transform.clone()).collect();
        let mut branch = Self { owners: vec![HashMap::new()], made_later, above, ..Self::default() };
        branch.add(files, &node.components[0].at, None, 0)?;
        Ok(branch)
    }

    pub fn bare(&self, node: usize) -> Self {
        let node = RawNode { parent: None, children: vec![], components: vec![], ..self.nodes[node].clone() };
        Self { nodes: vec![node], owners: vec![HashMap::new()], instances: vec![0], ..Self::default() }
    }

    pub fn alone_with(&self, node: usize, classes: &[i32]) -> Self {
        let mut alone = self.bare(node);
        let own = self.nodes[node].components.iter().filter(|part| classes.contains(&part.class));
        alone.nodes[0].components.extend(own.cloned());
        alone
    }

    pub fn arranged(&self, placed: &[Placed]) -> Self {
        let mut keys = vec![vec![]; self.nodes.len()];
        for (key, node) in self.owners.iter().flatten() {
            keys[*node].push(key.clone());
        }
        let mut found = Self::default();
        for (index, own) in placed.iter().enumerate() {
            let source = own.of.map(|of| &self.nodes[of]);
            let above = source.and_then(|source| source.parent).zip(own.parent);
            let own_keys = || own.of.iter().flat_map(|of| &keys[*of]);
            let copy_above = above.filter(|(above, parent)| placed[*parent].of == Some(*above));
            let copy_above = copy_above.map(|(_, parent)| found.instances[parent]);
            let is_new_there = |instance: &usize| !own_keys().any(|key| found.owners[*instance].contains_key(key));
            let instance = copy_above.filter(is_new_there).unwrap_or_else(|| {
                found.owners.push(HashMap::new());
                found.owners.len() - 1
            });
            for key in own_keys() {
                found.owners[instance].insert(key.clone(), index);
                found.components.entry(key.clone()).or_insert(index);
            }
            found.instances.push(instance);
            if let Some(parent) = own.parent {
                found.nodes[parent].children.push(index);
            }
            found.nodes.push(own.node(source));
        }
        found
    }

    pub fn hang(&mut self, other: Hierarchy, under: usize) -> usize {
        let top = self.nodes.len();
        self.extend(other);
        self.nodes[top].parent = Some(under);
        self.nodes[under].children.push(top);
        top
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
        self.components.entry(object_at.key()).or_insert(index);
        let mut found = Vec::new();
        for component in &object.components {
            let Some(at) = files.follow(&object_at, *component)? else { continue };
            self.owners[instance].insert(at.key(), index);
            self.components.entry(at.key()).or_insert(index);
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
        for copied in self.made_later.get(&at.key()).cloned().unwrap_or_default() {
            self.owners.push(HashMap::new());
            let copy = self.add(files, &copied, Some(index), self.owners.len() - 1)?;
            self.nodes[index].children.push(copy);
        }
        Ok(index)
    }

    pub fn contains(&self, pointer: &Pointer) -> bool {
        self.components.contains_key(&pointer.key())
    }

    pub fn node_of(&self, pointer: &Pointer) -> Option<usize> {
        self.components.get(&pointer.key()).copied()
    }

    pub fn with_references(&self, files: &GameFiles) -> Result<Hierarchy> {
        let mut result = self.clone();
        for node in &self.nodes {
            for component in &node.components {
                let Some(script) = files.script_name(&component.at) else { continue };
                let mut reader = component.at.read()?;
                match script.as_ref() {
                    "BossTimer" => {
                        reader.bytes(32)?;
                        for _ in 0..4 {
                            let target = reader.pointer()?;
                            result.add_reference(files, &component.at, target)?;
                        }
                    }
                    "FollowTransform" => {
                        reader.bytes(32)?;
                        let target = reader.pointer()?;
                        result.add_reference(files, &component.at, target)?;
                    }
                    _ => {}
                }
            }
        }
        Ok(result)
    }

    fn add_reference(&mut self, files: &GameFiles, from: &Pointer, target: LocalPointer) -> Result<()> {
        let Some(target) = files.follow(from, target)? else { return Ok(()) };
        let object = match target.class() {
            Some(1) => Some(target.clone()),
            Some(4 | 114) => {
                let mut reader = target.read()?;
                let object = reader.pointer()?;
                files.follow(&target, object)?
            }
            _ => None,
        };
        if let Some(object) = object
            && !self.contains(&object)
        {
            self.extend(Hierarchy::prefab(files, &object)?);
        }
        Ok(())
    }

    pub fn owner(&self, files: &GameFiles, from: &Pointer, target: LocalPointer) -> Result<Option<usize>> {
        self.owner_in(self.node_of(from), files, from, target)
    }

    pub fn owner_beside(
        &self,
        node: usize,
        files: &GameFiles,
        from: &Pointer,
        target: LocalPointer,
    ) -> Result<Option<usize>> {
        self.owner_in(Some(node), files, from, target)
    }

    fn owner_in(
        &self,
        beside: Option<usize>,
        files: &GameFiles,
        from: &Pointer,
        target: LocalPointer,
    ) -> Result<Option<usize>> {
        let Some(target) = files.follow(from, target)? else { return Ok(None) };
        let key = target.key();
        let own = beside.and_then(|node| self.owners[self.instances[node]].get(&key));
        Ok(own.or_else(|| self.owners.iter().find_map(|owners| owners.get(&key))).copied())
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

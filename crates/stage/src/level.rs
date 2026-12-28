use std::collections::{BTreeMap, BTreeSet, HashMap};

use sf_maps::{Call, CallAction, Node, Part, Tree};
use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, ShapeId};

use crate::scripts::{Script, Touch, act_on_an_object};
use crate::{Added, Stage, is_active, is_under, local, object};

pub type Luck = Box<dyn FnMut(usize, [f32; 2]) -> f32 + Send>;

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub seconds: f32,
    pub unscaled_seconds: f32,
}

impl Frame {
    pub fn of(seconds: f32) -> Self {
        Self { seconds, unscaled_seconds: seconds }
    }
}

pub struct Level {
    pub tree: Tree,
    pub added: Added,
    pub people: BTreeMap<BodyId, usize>,
    place: Option<Transform>,
    scripts: Vec<(usize, Option<Script>)>,
    scripts_at: Vec<Vec<usize>>,
    has_been_on: Vec<bool>,
    touching: BTreeSet<(ShapeId, ShapeId)>,
    unscaled_seconds: f32,
    luck: Luck,
}

pub struct Moment<'a> {
    pub stage: &'a mut Stage,
    pub tree: &'a mut Tree,
    pub added: &'a mut Added,
    pub people: &'a BTreeMap<BodyId, usize>,
    pub place: Option<Transform>,
    pub node: usize,
    pub seconds: f32,
    pub unscaled_seconds: f32,
    pub asked: Vec<Call>,
    luck: &'a mut Luck,
}

impl Level {
    pub fn new(stage: &mut Stage, tree: &Tree, place: Option<Transform>, luck: Luck) -> Self {
        let nodes = tree.nodes.len();
        let mut level = Self {
            tree: tree.clone(),
            added: stage.load(tree, place),
            people: BTreeMap::new(),
            place,
            scripts: vec![],
            scripts_at: vec![vec![]; nodes],
            has_been_on: vec![false; nodes],
            touching: BTreeSet::new(),
            unscaled_seconds: 0.0,
            luck,
        };
        for root in (0..nodes).filter(|node| tree.nodes[*node].parent.is_none()) {
            level.start_the_scripts(stage, root, 0.0);
        }
        level.update(stage, Frame::of(0.0));
        level
    }

    pub fn step(&mut self, stage: &mut Stage) {
        stage.push();
        self.run(stage, 0.0, Script::before_the_step);
        stage.scene.step();
        self.follow_the_bodies(stage);
        self.tell_what_touched(stage);
    }

    fn follow_the_bodies(&mut self, stage: &Stage) {
        for node in 0..self.tree.nodes.len() {
            let Some(body) = self.added.bodies[node].map(|body| &stage.scene.bodies[body]) else { continue };
            if body.is_kinematic || body.sleep.asleep {
                continue;
            }
            let own = &self.tree.nodes[node];
            let parent = own.parent.map(|parent| object(&self.tree.nodes, self.place, parent as usize));
            let (pose, scale) = (body.pose(), local(own).scale);
            let there = parent.unwrap_or_else(Object::world).local(&pose, scale);
            let Quat { x, y, z, w } = there.rotation;
            let own = &mut self.tree.nodes[node];
            (own.position, own.rotation) = (there.position.to_array(), [x, y, z, w]);
        }
    }

    pub fn update(&mut self, stage: &mut Stage, Frame { seconds, unscaled_seconds }: Frame) {
        self.unscaled_seconds = unscaled_seconds;
        self.run(stage, seconds, Script::update);
        self.run(stage, seconds, Script::after_the_updates);
        self.run(stage, seconds, Script::late_update);
        self.run(stage, seconds, Script::end_of_frame);
    }

    fn start_the_scripts(&mut self, stage: &mut Stage, under: usize, seconds: f32) {
        for node in under..self.tree.nodes.len() {
            if !is_under(&self.tree.nodes, node, under) || !is_active(&self.tree.nodes, node) {
                continue;
            }
            if std::mem::replace(&mut self.has_been_on[node], true) {
                self.run_at(stage, node, seconds, Script::enabled);
                continue;
            }
            for part in self.tree.nodes[node].parts.clone() {
                let mut moment = self.moment(stage, node, seconds);
                let script = Script::of(&mut moment, &part);
                let asked = moment.asked;
                if let Some(script) = script {
                    self.scripts_at[node].push(self.scripts.len());
                    self.scripts.push((node, Some(script)));
                }
                self.act(stage, seconds, asked);
            }
        }
    }

    fn tell_what_touched(&mut self, stage: &mut Stage) {
        let touches: Vec<((ShapeId, ShapeId), Vec3)> =
            stage.scene.touches().into_iter().map(|(shapes, contacts)| (shapes, contacts[0].point)).collect();
        let before = std::mem::replace(&mut self.touching, touches.iter().map(|(shapes, _)| *shapes).collect());
        let nodes = self.nodes_of_shapes(stage);
        let step_seconds = stage.scene.settings.step_seconds;
        for ((one, other), at) in touches {
            let is_new = !before.contains(&(one, other));
            for (own, other) in [(one, other), (other, one)] {
                let Some(node) = nodes.get(&own).filter(|node| !self.scripts_at[**node].is_empty()) else { continue };
                let by = stage.scene.shapes[other].body;
                self.run_at(stage, *node, step_seconds, |script, moment| {
                    script.touched(moment, &Touch { by, at, is_new });
                });
            }
        }
    }

    fn nodes_of_shapes(&self, stage: &Stage) -> HashMap<ShapeId, usize> {
        let holders: HashMap<BodyId, usize> =
            self.added.bodies.iter().enumerate().filter_map(|(node, body)| Some(((*body)?, node))).collect();
        let shapes = self.added.colliders.iter().filter_map(|own| Some((own.solid?.0, own.node)));
        let told = |(shape, node): (ShapeId, usize)| {
            (shape, stage.scene.shapes[shape].body.and_then(|body| holders.get(&body).copied()).unwrap_or(node))
        };
        shapes.map(told).collect()
    }

    fn act(&mut self, stage: &mut Stage, seconds: f32, asked: Vec<Call>) {
        for Call { node, action } in asked {
            let node = node as usize;
            if let CallAction::SetActive { on } = action {
                self.set_active(stage, node, on, seconds);
                continue;
            }
            self.run_at(stage, node, seconds, |script, moment| script.called(action, moment));
            act_on_an_object(action, &mut self.moment(stage, node, seconds));
        }
    }

    fn set_active(&mut self, stage: &mut Stage, node: usize, on: bool, seconds: f32) {
        if self.tree.nodes[node].active == on {
            return;
        }
        if on {
            stage.set_active(&mut self.tree, self.place, &mut self.added, (node, on));
            self.start_the_scripts(stage, node, seconds);
            return;
        }
        for below in node..self.tree.nodes.len() {
            if is_under(&self.tree.nodes, below, node) {
                self.run_at(stage, below, seconds, Script::disabled);
            }
        }
        stage.set_active(&mut self.tree, self.place, &mut self.added, (node, on));
    }

    fn moment<'a>(&'a mut self, stage: &'a mut Stage, node: usize, seconds: f32) -> Moment<'a> {
        let Self { tree, added, people, place, unscaled_seconds, luck, .. } = self;
        let (place, unscaled_seconds) = (*place, *unscaled_seconds);
        Moment { stage, tree, added, people, place, node, seconds, unscaled_seconds, asked: vec![], luck }
    }

    fn run(&mut self, stage: &mut Stage, seconds: f32, act: impl Fn(&mut Script, &mut Moment)) {
        for index in 0..self.scripts.len() {
            self.run_one(stage, index, seconds, &act);
        }
    }

    fn run_at(&mut self, stage: &mut Stage, node: usize, seconds: f32, act: impl Fn(&mut Script, &mut Moment)) {
        for index in self.scripts_at[node].clone() {
            self.run_one(stage, index, seconds, &act);
        }
    }

    fn run_one(&mut self, stage: &mut Stage, index: usize, seconds: f32, act: &impl Fn(&mut Script, &mut Moment)) {
        let node = self.scripts[index].0;
        if !is_active(&self.tree.nodes, node) {
            return;
        }
        let Some(mut script) = self.scripts[index].1.take() else { return };
        let mut moment = self.moment(stage, node, seconds);
        act(&mut script, &mut moment);
        let asked = moment.asked;
        self.scripts[index].1 = Some(script);
        self.act(stage, seconds, asked);
    }
}

impl Moment<'_> {
    pub fn own(&self) -> &Node {
        &self.tree.nodes[self.node]
    }

    pub fn body(&self) -> Option<BodyId> {
        self.added.bodies[self.node]
    }

    pub fn object(&self) -> Object {
        self.object_of(self.node)
    }

    pub fn object_of(&self, node: usize) -> Object {
        object(&self.tree.nodes, self.place, node)
    }

    pub fn local(&self) -> Local {
        local(self.own())
    }

    pub fn write(&mut self, to: Local) {
        self.write_to(self.node, to);
    }

    fn write_to(&mut self, node: usize, to: Local) {
        self.stage.put(self.tree, self.place, self.added, (node, to));
        self.stage.stretch(self.tree, self.place, self.added, (node, to.scale));
    }

    pub fn position(&self, node: usize) -> Vec3 {
        self.object_of(node).place().position
    }

    pub fn set_position(&mut self, node: usize, to: Vec3) {
        let parent = self.tree.nodes[node].parent.map(|parent| self.object_of(parent as usize));
        let position = parent.map_or(to, |parent| parent.inverse_point(to));
        self.write_to(node, Local { position, ..local(&self.tree.nodes[node]) });
    }

    pub fn set_scale(&mut self, node: usize, scale: Vec3) {
        self.write_to(node, Local { scale, ..local(&self.tree.nodes[node]) });
    }

    pub fn set_active(&mut self, node: usize, on: bool) {
        self.asked.push(Call { node: node as sf_maps::NodeId, action: CallAction::SetActive { on } });
    }

    pub fn switch_colliders(&mut self, on: bool) {
        self.stage.switch_colliders(self.tree, self.place, self.added, (self.node, on));
    }

    pub fn draw(&mut self, between: [f32; 2]) -> f32 {
        (self.luck)(self.node, between)
    }

    pub fn stretch(&mut self) -> f32 {
        let range = self.own().parts.iter().find_map(|part| match part {
            Part::RandomValue { min, max } => Some([*min, *max]),
            _ => None,
        });
        range.map_or(1.0, |range| self.draw(range))
    }
}

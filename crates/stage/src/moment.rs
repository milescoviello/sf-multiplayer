use std::collections::BTreeMap;

use sf_maps::{Call, CallAction, Node, NodeId, Part, Tree};
use sf_physics::BodyId;
use sf_physics::math::{Quat, Vec3};
use sf_physics::unity::{Local, Object};

use crate::level::{Frame, Happening, Look, Luck};
use crate::people::People;
use crate::scripts::{RemoveAfterSeconds, Script};
use crate::{Added, Side, Stage, is_active, local, object};

pub struct Moment<'a> {
    pub stage: &'a mut Stage,
    pub tree: &'a mut Tree,
    pub added: &'a mut Added,
    pub people: &'a People,
    pub is_fight_on: bool,
    pub is_in_the_menu: bool,
    pub plays_here: &'a [usize],
    pub happened: &'a mut Vec<Happening>,
    pub(crate) falling_apart: &'a mut Vec<usize>,
    pub node: usize,
    pub seconds: f32,
    pub(crate) whole_frame: Frame,
    pub asked: Vec<Call>,
    pub distances_to_hit: &'a mut BTreeMap<usize, f32>,
    pub(crate) wobbles: &'a mut BTreeMap<usize, f32>,
    pub(crate) looks: &'a mut BTreeMap<usize, Look>,
    pub(crate) state1: Option<bool>,
    pub(crate) joining: Vec<(usize, Box<dyn Script>)>,
    pub(crate) drawn_when_awake: &'a BTreeMap<(usize, usize), f32>,
    pub(crate) place: usize,
    pub(crate) luck: &'a mut Luck,
}

impl Moment<'_> {
    pub fn is_online(&self) -> bool {
        self.stage.side.is_online()
    }

    pub fn is_guest(&self) -> bool {
        self.stage.side == Side::Guest
    }

    pub fn own(&self) -> &Node {
        &self.tree.nodes[self.node]
    }

    pub fn body(&self) -> Option<BodyId> {
        self.added.bodies[self.node]
    }

    pub fn is_active(&self) -> bool {
        is_active(&self.tree.nodes, self.node)
    }

    pub fn object(&self) -> Object {
        self.object_of(self.node)
    }

    pub fn object_of(&self, node: usize) -> Object {
        object(&self.tree.nodes, None, node)
    }

    pub fn local(&self) -> Local {
        local(self.own())
    }

    pub fn look(&mut self) -> &mut Look {
        self.look_of(self.node)
    }

    pub(crate) fn look_of(&mut self, node: usize) -> &mut Look {
        self.looks.entry(node).or_default()
    }

    pub fn write(&mut self, to: Local) {
        self.write_to(self.node, to);
    }

    pub(crate) fn write_to(&mut self, node: usize, to: Local) {
        self.stage.put(self.tree, None, self.added, (node, to));
        self.stage.stretch(self.tree, None, self.added, (node, to.scale));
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
        self.ask(node, CallAction::SetActive { on });
    }

    pub fn destroy(&mut self, node: usize) {
        self.ask(node, CallAction::Destroy);
    }

    fn ask(&mut self, node: usize, action: CallAction) {
        self.asked.push(Call { node: node as NodeId, action });
    }

    pub fn stage_body(&self, node: usize) -> Option<BodyId> {
        self.added.bodies[node]
    }

    pub fn remove_after(&mut self, node: usize, seconds: f32) {
        self.joining.push((node, Box::new(RemoveAfterSeconds { time: seconds })));
    }

    pub fn play_particles(&mut self, node: usize) {
        self.happened.push(Happening::PlayedParticles { node });
    }

    pub fn set_kinematic(&mut self, node: usize, on: bool) {
        self.stage.set_kinematic(self.tree, None, self.added, (node, on));
    }

    pub fn set_constant_force(&mut self, force: Vec3) {
        for part in &mut self.tree.nodes[self.node].parts {
            if let Part::ConstantForce(own) = part {
                own.force = force.to_array();
            }
        }
        if let Some(body) = self.body() {
            self.stage.set_constant_force(body, force);
        }
    }

    pub fn take_apart(&mut self) {
        self.falling_apart.push(self.node);
    }

    pub fn set_layer(&mut self, layer: u8) {
        self.stage.set_layer(self.tree, self.added, (self.node, layer));
    }

    pub fn below(&self, top: usize) -> Vec<usize> {
        let mut found = vec![];
        let mut open = vec![top];
        while let Some(node) = open.pop() {
            found.push(node);
            open.extend(self.children_of(node).into_iter().rev().filter(|child| self.tree.nodes[*child].active));
        }
        found
    }

    pub fn children_of(&self, node: usize) -> Vec<usize> {
        let is_child = |child: &usize| self.tree.nodes[*child].parent == Some(node as NodeId);
        let mut children: Vec<usize> = (0..self.tree.nodes.len()).filter(is_child).collect();
        children.sort_by_key(|child| self.added.ranks[*child]);
        children
    }

    pub fn all_below(&self, top: usize) -> Vec<usize> {
        let below = self.children_of(top).into_iter().flat_map(|child| self.all_below(child));
        std::iter::once(top).chain(below).collect()
    }

    pub fn free(&mut self, node: usize) {
        let there = Object::world().local(&self.object_of(node).place(), local(&self.tree.nodes[node]).scale);
        self.hang(node, None, there);
    }

    pub fn give_to(&mut self, node: usize, parent: usize, there: Local) {
        self.hang(node, Some(parent), there);
    }

    fn hang(&mut self, node: usize, parent: Option<usize>, there: Local) {
        let before = self.object_of(node).place();
        self.added.ranks[node] = self.added.ranks.iter().max().map_or(0, |last| last + 1);
        let own = &mut self.tree.nodes[node];
        let Quat { x, y, z, w } = there.rotation;
        own.parent = parent.map(|parent| parent as NodeId);
        (own.position, own.rotation, own.scale) = (there.position.to_array(), [x, y, z, w], there.scale.to_array());
        if let Some(body) = self.added.bodies[node] {
            match parent {
                Some(parent) => self.stage.scene.parents.insert(body, object(&self.tree.nodes, None, parent)),
                None => self.stage.scene.parents.remove(&body),
            };
        }
        if self.object_of(node).place() != before {
            self.stage.follow_a_new_parent(self.tree, self.added, node);
        }
    }

    pub fn switch_colliders(&mut self, on: bool) {
        self.stage.switch_colliders(self.tree, None, self.added, (self.node, on));
    }

    pub fn draw(&mut self, between: [f32; 2]) -> f32 {
        self.luck.draw(&mut self.stage.random, self.node, between)
    }

    pub fn draw_whole(&mut self, limits: [i32; 2]) -> f32 {
        self.luck.draw_whole(&mut self.stage.random, self.node, limits)
    }

    pub fn drawn_when_awake(&self) -> f32 {
        self.drawn_when_awake.get(&(self.node, self.place)).copied().unwrap_or_default()
    }

    pub fn random_value(&self) -> Option<f32> {
        let place = self.own().parts.iter().position(|part| matches!(part, Part::RandomValue { .. }))?;
        self.drawn_when_awake.get(&(self.node, place)).copied()
    }

    pub fn frame(&self) -> Frame {
        Frame { seconds: self.seconds, ..self.whole_frame }
    }

    pub fn set_state1(&mut self, on: bool) {
        self.state1 = Some(on);
    }
}

use sf_maps::{Collider, Node, Part, Tree};
use sf_physics::math::{Quat, Vec3};
use sf_physics::unity::Object;
use sf_physics::{Scene, ShapeId, Shown};

use crate::hierarchy::from_the_leaves;
use crate::level::{Frame, Level};
use crate::{Stage, is_under, local};

const MAP: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Hide { share_of_a_step: f32 },
    SlideIn,
    LetGo,
}

impl Level {
    /// The numbers of frames are those of the game at sixty frames a second.
    pub fn arrive(&mut self, stage: &mut Stage) {
        const FRAMES_BESIDE_THE_SCREEN: usize = 2;
        const FRAMES_HIDDEN: usize = 67;
        const FRAMES_SLIDING: usize = 62;
        if self.tree.nodes.is_empty() {
            return;
        }
        let frame = Frame::of(stage.scene.settings.step_seconds);
        for (frames, cue) in [
            (FRAMES_BESIDE_THE_SCREEN, Some(Cue::Hide { share_of_a_step: 0.5 })),
            (FRAMES_HIDDEN, Some(Cue::SlideIn)),
            (FRAMES_SLIDING, Some(Cue::LetGo)),
            (1, None),
        ] {
            for left in (0..frames).rev() {
                self.step(stage);
                self.cues.extend(cue.filter(|_| left == 0));
                self.update(stage, frame);
            }
            if cue == Some(Cue::SlideIn) {
                self.slides_to = Some(Vec3::ZERO);
            }
        }
    }

    pub(crate) fn slide(&mut self, stage: &mut Stage) {
        let has_just_slid = std::mem::take(&mut self.has_just_slid);
        let Some(position) = self.slides_to.take() else { return };
        if has_just_slid {
            self.stand_where_the_bodies_are(stage);
        }
        let now = local(&self.tree.nodes[MAP]);
        self.has_just_slid = position != now.position;
        stage.put(&mut self.tree, None, &self.added, (MAP, crate::Local { position, ..now }));
    }

    pub(crate) fn follow_the_cues(&mut self, stage: &mut Stage, seconds: f32) {
        for cue in std::mem::take(&mut self.cues) {
            match cue {
                Cue::Hide { share_of_a_step } => {
                    self.stop_between_two_steps(stage, share_of_a_step);
                    self.set_active(stage, MAP, false, seconds);
                }
                Cue::SlideIn => {
                    if !self.is_active(MAP) {
                        self.turn = stage.next_in_the_order_of_updates();
                        self.set_active(stage, MAP, true, seconds);
                    }
                    self.hold_everything(stage);
                    self.put_copies_in_the_place_of_what_is_tied(stage, seconds);
                }
                Cue::LetGo => {
                    for node in self.tied() {
                        self.set_active(stage, node, true, seconds);
                    }
                    self.let_go(stage);
                    self.take_the_copies_away(stage);
                }
            }
        }
    }

    /// A smoothed body is shown between its last two places, and where it is shown when the map goes is where it stays.
    fn stop_between_two_steps(&mut self, stage: &mut Stage, share: f32) {
        for node in 0..self.tree.nodes.len() {
            let Some(body) = self.added.bodies[node] else { continue };
            if let Some(there) = stage.scene.place_shown(body, Shown::BetweenSteps { share })
                && !stage.scene.bodies[body].is_kinematic
            {
                self.stand_at(node, &there);
            }
        }
    }

    /// The engine takes smoothed objects back to their bodies before a step, which rounds their places while they slide.
    fn stand_where_the_bodies_are(&mut self, stage: &Stage) {
        for node in 0..self.tree.nodes.len() {
            if let Some(body) = self.added.bodies[node].filter(|body| stage.scene.smooths(*body)) {
                self.stand_at(node, &stage.scene.bodies[body].pose());
            }
        }
    }

    pub fn show(&mut self, scene: &Scene, shown: Shown) {
        for node in 0..self.tree.nodes.len() {
            let there = self.added.bodies[node].and_then(|body| scene.place_shown(body, shown));
            if let Some(there) = there {
                self.stand_at(node, &there);
            }
        }
    }

    pub fn set_state1(&mut self, node: usize, is_on: bool) {
        for script in self.scripts_on(node) {
            script.set_state1(is_on);
        }
    }

    pub fn set_flag(&mut self, node: usize, is_on: bool) {
        for script in self.scripts_on(node) {
            script.set_flag(is_on);
        }
    }

    pub fn switch(&mut self, stage: &mut Stage, node: usize, is_on: bool) {
        self.set_active(stage, node, is_on, 0.0);
    }

    pub fn hold_everything(&mut self, stage: &mut Stage) {
        for node in self.in_the_order_of_the_file(|part| matches!(part, Part::Body(_))) {
            stage.set_kinematic(&mut self.tree, None, &mut self.added, (node, true));
        }
    }

    fn tied(&self) -> Vec<usize> {
        let is_tied = |node: &usize| self.tree.nodes[*node].parts.iter().any(|part| matches!(part, Part::Joint(_)));
        (0..self.tree.nodes.len()).filter(is_tied).collect()
    }

    /// While the map slides, the game puts a copy in the place of each tied object before it switches that off. A copy
    /// loses its body at the end of the frame, and only then its colliders take the numbers of fixed ones. What hangs from
    /// something that is off is copied too: its copy has no parent and is on until it hangs there as well, and then it
    /// loses its body at once.
    fn put_copies_in_the_place_of_what_is_tied(&mut self, stage: &mut Stage, seconds: f32) {
        let tied = self.tied();
        let copies: Vec<(usize, Tree)> = tied.into_iter().map(|node| (node, self.copy_of(node))).collect();
        let mut bodies = Vec::new();
        for (node, copy) in copies {
            let own = &self.tree.nodes[node];
            if own.active && own.parts.iter().any(|part| matches!(part, Part::Body(_))) {
                let body = stage.scene.add_a_passing_body();
                if self.is_active(node) {
                    bodies.push(body);
                } else {
                    stage.scene.remove_a_passing_body(body);
                    stage.scene.pass_shapes(&self.passing_colliders(node));
                }
            }
            let mut copy = Self::copied(stage, &copy, self.luck.clone());
            copy.distances_to_hit.clone_from(&self.distances_to_hit);
            stage.scene.put_the_numbers_off(copy.added.shapes());
            self.copies.insert(node, copy);
            self.fetch_the_places_of_who_it_holds(stage, node);
            self.set_active(stage, node, false, seconds);
        }
        for body in bodies {
            stage.scene.remove_a_passing_body(body);
        }
        for copy in self.copies.values_mut() {
            stage.scene.number_the_fixed(copy.added.shapes());
            copy.late_update(stage, seconds);
        }
    }

    /// A copy makes its colliders in the order of the file and loses them in that of the tree: for each that goes, when it
    /// came.
    fn passing_colliders(&self, top: usize) -> Vec<usize> {
        let nodes = &self.tree.nodes;
        let is_on = |node: &usize| {
            let parent = |node: &usize| nodes[*node].parent.map(|parent| parent as usize);
            std::iter::successors(Some(*node), parent).take_while(|node| *node != top).all(|node| nodes[node].active)
        };
        let order = |part: &Part| match part {
            Part::Collider(Collider { enabled: true, file_order, .. }) => Some(*file_order),
            _ => None,
        };
        let as_they_go: Vec<_> = from_the_leaves(nodes, &self.added.ranks, top)
            .into_iter()
            .filter(is_on)
            .flat_map(|node| nodes[node].parts.iter().filter_map(order))
            .collect();
        let mut as_they_come = as_they_go.clone();
        as_they_come.sort_unstable();
        as_they_go.iter().filter_map(|order| as_they_come.iter().position(|came| came == order)).collect()
    }

    /// The copy has the joints too until the end of the frame, and the engine takes both bodies of a new joint to where
    /// their objects are. One that was held in slow motion stands where its object was shown.
    fn fetch_the_places_of_who_it_holds(&self, stage: &mut Stage, tied: usize) {
        let nodes = &self.tree.nodes;
        let held = nodes[tied].parts.iter().filter_map(|part| match part {
            Part::Joint(joint) => Some(joint.connected? as usize),
            _ => None,
        });
        for node in held.filter(|node| self.is_active(*node) && !is_under(nodes, *node, tied)) {
            if let Some(body) = self.added.bodies[node] {
                stage.fetch_pose_from_transform(body, &self.object_of(node));
            }
        }
    }

    /// `Instantiate` makes the copy without a parent. It loses the scale of what is above it and stays as large as that
    /// when it is hung there.
    fn copy_of(&self, tied: usize) -> Tree {
        let is_kept: Vec<bool> =
            (0..self.tree.nodes.len()).map(|node| is_under(&self.tree.nodes, node, tied)).collect();
        let nodes = self.tree.nodes.iter().zip(&is_kept).map(|(own, is_kept)| match is_kept {
            true => own.clone(),
            false => Node { name: String::new(), parts: vec![], file_orders: vec![], ..*own },
        });
        let mut copy = Tree { name: self.tree.name.clone(), nodes: nodes.collect() };
        if let Some(parent) = self.tree.nodes[tied].parent {
            let own = Object::world().holding_at(&self.place_of(tied), local(&self.tree.nodes[tied]).scale);
            let there = self.object_of(parent as usize).taking_in(&own);
            let Quat { x, y, z, w } = there.rotation;
            let node = &mut copy.nodes[tied];
            (node.position, node.rotation) = (there.position.to_array(), [x, y, z, w]);
            node.scale = there.scale.to_array();
        }
        let parts = &mut copy.nodes[tied].parts;
        parts.retain(|part| !matches!(part, Part::Body(_) | Part::Joint(_) | Part::ConstantForce(_)));
        copy
    }

    pub fn nodes_that_show_each(&self) -> Vec<&[Node]> {
        let own = self.tree.nodes.as_slice();
        let mut shown: Vec<&[Node]> = Vec::with_capacity(own.len());
        for (node, Node { parent, .. }) in own.iter().enumerate() {
            let above = parent.map(|parent| shown[parent as usize]).filter(|above| !std::ptr::eq(*above, own));
            let copy = || self.copies.get(&node).map(|copy| copy.tree.nodes.as_slice());
            shown.push(above.or_else(copy).unwrap_or(own));
        }
        shown
    }

    pub fn nodes_that_show(&self, node: usize) -> &[Node] {
        &self.who_shows(node).tree.nodes
    }

    pub fn shapes_that_stand_still(&self) -> impl Iterator<Item = (ShapeId, usize)> {
        self.added.shapes_by_node().filter(|(_, node)| self.body_with(*node).is_none())
    }

    pub fn who_shows(&self, node: usize) -> &Self {
        let copy = self.copies.iter().find(|(tied, _)| is_under(&self.tree.nodes, node, **tied));
        copy.map_or(self, |(_, copy)| copy)
    }

    pub(crate) fn take_the_copies_away(&mut self, stage: &mut Stage) {
        for copy in std::mem::take(&mut self.copies).into_values().rev() {
            copy.leave(stage);
        }
    }

    fn let_go(&mut self, stage: &mut Stage) {
        let stays = |parts: &[Part]| {
            let first_piece = parts.iter().find_map(|part| match part {
                Part::Destructible(piece) => Some(!piece.simple && !piece.event),
                _ => None,
            });
            first_piece == Some(true) || parts.iter().any(|part| matches!(part, Part::StaysKinematic))
        };
        for node in 0..self.tree.nodes.len() {
            if !stays(&self.tree.nodes[node].parts) {
                stage.set_kinematic(&mut self.tree, None, &mut self.added, (node, false));
            }
        }
    }
}

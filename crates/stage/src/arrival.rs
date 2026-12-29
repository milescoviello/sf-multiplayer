use sf_maps::Part;
use sf_physics::math::{Quat, Transform, Vec3};

use crate::level::{Frame, Level};
use crate::{Stage, local};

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
                    self.set_active(stage, MAP, true, seconds);
                    self.hold_everything(stage);
                    self.put_copies_in_the_place_of_what_is_tied(stage, seconds);
                }
                Cue::LetGo => {
                    self.put_what_is_tied_back(stage, seconds);
                    self.let_go(stage);
                }
            }
        }
    }

    /// A smoothed body is shown between its last two places, and where it is shown when the map goes is where it stays.
    fn stop_between_two_steps(&mut self, stage: &mut Stage, share: f32) {
        for node in 0..self.tree.nodes.len() {
            let Some(body) = self.added.bodies[node].map(|body| &stage.scene.bodies[body]) else { continue };
            if let Some(before) = self.poses_before.get(node).copied().flatten()
                && self.is_smoothed(node)
                && !body.is_kinematic
            {
                let there = between(&before, &body.pose(), share);
                self.stand_at(node, &there);
            }
        }
    }

    /// The engine takes smoothed objects back to their bodies before a step, which rounds their places while they slide.
    fn stand_where_the_bodies_are(&mut self, stage: &Stage) {
        for node in (0..self.tree.nodes.len()).filter(|node| self.is_smoothed(*node)).collect::<Vec<_>>() {
            if let Some(body) = self.added.bodies[node] {
                self.stand_at(node, &stage.scene.bodies[body].pose());
            }
        }
    }

    fn is_smoothed(&self, node: usize) -> bool {
        self.tree.nodes[node].parts.iter().any(|part| matches!(part, Part::Body(own) if own.is_smoothed))
    }

    pub fn set_state1(&mut self, node: usize, is_on: bool) {
        for script in self.scripts_on(node) {
            script.set_state1(is_on);
        }
    }

    pub fn switch(&mut self, stage: &mut Stage, node: usize, is_on: bool) {
        self.set_active(stage, node, is_on, 0.0);
    }

    pub fn hold_everything(&mut self, stage: &mut Stage) {
        for node in 0..self.tree.nodes.len() {
            stage.set_kinematic(&mut self.tree, None, &mut self.added, (node, true));
        }
    }

    fn tied(&self) -> Vec<usize> {
        let is_tied = |node: &usize| self.tree.nodes[*node].parts.iter().any(|part| matches!(part, Part::Joint(_)));
        (0..self.tree.nodes.len()).filter(is_tied).collect()
    }

    /// While the map slides, the game puts a copy in the place of each tied object. A copy loses its body at the end of
    /// the frame and keeps its colliders. All of them take numbers, which decides those of the bodies that come back.
    fn put_copies_in_the_place_of_what_is_tied(&mut self, stage: &mut Stage, seconds: f32) {
        let mut bodies = Vec::new();
        let mut colliders = 0;
        for node in self.tied() {
            if let Some(body) = self.added.bodies[node] {
                bodies.push(stage.scene.take_a_number());
                colliders += stage.scene.shapes_of(body).count();
            }
            self.set_active(stage, node, false, seconds);
        }
        stage.scene.give_numbers_back(bodies);
        self.copies = (0..colliders).map(|_| stage.scene.take_a_number()).collect();
    }

    fn put_what_is_tied_back(&mut self, stage: &mut Stage, seconds: f32) {
        for node in self.tied() {
            self.set_active(stage, node, true, seconds);
        }
        stage.scene.give_numbers_back(std::mem::take(&mut self.copies));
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

fn between(from: &Transform, to: &Transform, share: f32) -> Transform {
    let turned = from.rotation + (to.rotation + from.rotation * -1.0) * share;
    let Quat { x, y, z, w } = turned;
    let length = turned.magnitude_squared().sqrt();
    let rotation = Quat { x: x / length, y: y / length, z: z / length, w: w / length };
    Transform { position: from.position * (1.0 - share) + to.position * share, rotation }
}

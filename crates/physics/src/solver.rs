use std::ops::Range;

use crate::constraint::{Constraint, FourConstraints};
use crate::four::{AT_ONCE, Motions, Places};
use crate::friction::Patch;
use crate::math::Vec3;
use crate::rows::{self, Drawn, FourRows, Masses};
use crate::scene::Key;

#[derive(Clone, Debug)]
pub(crate) struct Touch {
    pub(crate) keys: Vec<Key>,
    pub(crate) patches: Vec<Patch>,
}

#[derive(Clone, Debug)]
pub(crate) struct FourJoints {
    pub(crate) joints: [Option<usize>; AT_ONCE],
    pub(crate) places: Places,
    pub(crate) masses: Masses,
    pub(crate) is_batch: bool,
}

#[derive(Clone, Copy, Debug)]
enum Turn {
    Contact(usize),
    FourContacts(usize),
    FourJoints(usize),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Solver {
    order: Vec<Turn>,
    contacts: Vec<(Constraint, Touch)>,
    four_contacts: Vec<(FourConstraints, Places, Vec<Touch>)>,
    joints: Vec<(FourJoints, Range<usize>)>,
    rows: Vec<FourRows>,
}

impl Solver {
    pub(crate) fn clear(&mut self) {
        self.order.clear();
        self.contacts.clear();
        self.four_contacts.clear();
        self.joints.clear();
        self.rows.clear();
    }

    pub(crate) fn add_joints(&mut self, joints: FourJoints, drawn: &[Drawn; AT_ONCE], seconds: f32) {
        let start = self.rows.len();
        rows::prepare(drawn, &joints.masses, seconds, &mut self.rows);
        self.order.push(Turn::FourJoints(self.joints.len()));
        self.joints.push((joints, start..self.rows.len()));
    }

    pub(crate) fn add_contact(&mut self, constraint: Constraint, touch: Touch) {
        self.order.push(Turn::Contact(self.contacts.len()));
        self.contacts.push((constraint, touch));
    }

    pub(crate) fn add_four_contacts(&mut self, contacts: FourConstraints, places: Places, touches: Vec<Touch>) {
        self.order.push(Turn::FourContacts(self.four_contacts.len()));
        self.four_contacts.push((contacts, places, touches));
    }

    pub(crate) fn solve(&mut self, motions: &mut Motions, with_friction: bool) {
        for turn in &self.order {
            match *turn {
                Turn::Contact(index) => {
                    let (constraint, _) = &mut self.contacts[index];
                    motions.solve_alone(constraint.bodies, |a, b| constraint.solve(a, b, with_friction));
                }
                Turn::FourContacts(index) => {
                    let (constraints, places, _) = &mut self.four_contacts[index];
                    motions.solve_together(places, |a, b| constraints.solve(a, b, with_friction));
                }
                Turn::FourJoints(index) => {
                    let (FourJoints { places, masses, is_batch, .. }, rows) = &self.joints[index];
                    let rows = &mut self.rows[rows.clone()];
                    motions.solve_together(places, |a, b| rows::solve(rows, masses, a, b, *is_batch));
                }
            }
        }
    }

    pub(crate) fn drop_bias(&mut self) {
        self.contacts.iter_mut().for_each(|(constraint, _)| constraint.drop_bias());
        self.four_contacts.iter_mut().for_each(|(constraints, ..)| constraints.drop_bias());
        self.rows.iter_mut().for_each(FourRows::drop_bias);
    }

    pub(crate) fn pulls(&self) -> impl Iterator<Item = (usize, Vec3)> {
        self.joints.iter().flat_map(|(FourJoints { joints, .. }, rows)| {
            let rows = &self.rows[rows.clone()];
            let pull = |place| rows.iter().fold(Vec3::ZERO, |sum, row| sum + row.pull(place));
            joints.iter().enumerate().filter_map(move |(place, joint)| Some(((*joint)?, pull(place))))
        })
    }

    pub(crate) fn take_touches(&mut self) -> impl Iterator<Item = Touch> {
        let alone = self.contacts.drain(..).map(|(constraint, mut touch)| {
            for (patch, side) in touch.patches.iter_mut().zip(&constraint.sides) {
                patch.broken = side.broken;
            }
            touch
        });
        let together = self.four_contacts.drain(..).flat_map(|(constraints, _, mut touches)| {
            for (place, touch) in touches.iter_mut().enumerate() {
                for (patch, side) in touch.patches.iter_mut().zip(&constraints.sides) {
                    patch.broken = side.broken[place];
                }
            }
            touches
        });
        alone.chain(together)
    }
}

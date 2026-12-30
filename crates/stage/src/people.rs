use std::collections::BTreeMap;

use sf_physics::BodyId;

#[derive(Clone, Debug, Default)]
pub struct People {
    owners: BTreeMap<BodyId, usize>,
    rigs: BTreeMap<usize, Vec<BodyId>>,
}

impl People {
    pub fn owner_of(&self, rig: BodyId) -> Option<usize> {
        self.owners.get(&rig).copied()
    }

    pub fn rigs_of(&self, person: usize) -> &[BodyId] {
        self.rigs.get(&person).map_or(&[], Vec::as_slice)
    }
}

impl FromIterator<(BodyId, usize)> for People {
    fn from_iter<I: IntoIterator<Item = (BodyId, usize)>>(rigs_in_their_order: I) -> Self {
        let mut people = Self::default();
        for (rig, person) in rigs_in_their_order {
            people.owners.insert(rig, person);
            people.rigs.entry(person).or_default().push(rig);
        }
        people
    }
}

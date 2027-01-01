use crate::scene::{Key, Pair, Scene, Touched};

/// The engine reports the touches that go on from a list of their own, not by their numbers. A new touch counts from the
/// next step, and the last one fills the gap of one that ends. Unity lets it hold only touches that a script with an
/// `OnCollisionStay` hears of.
#[derive(Clone, Default)]
pub(crate) struct Lasting {
    pairs: Vec<Key>,
    counted: usize,
}

impl Lasting {
    pub(crate) fn count_all(&mut self) {
        self.counted = self.pairs.len();
    }

    pub(crate) fn add_for_the_next_step(&mut self, pair: Key) {
        self.pairs.push(pair);
    }

    pub(crate) fn add(&mut self, pair: Key) {
        self.pairs.push(pair);
        let last = self.pairs.len() - 1;
        self.pairs.swap(self.counted, last);
        self.counted += 1;
    }

    pub(crate) fn end(&mut self, pair: &Key) {
        let Some(mut place) = self.pairs.iter().position(|known| known == pair) else { return };
        if place < self.counted {
            self.counted -= 1;
            self.pairs.swap(place, self.counted);
            place = self.counted;
        }
        self.pairs.swap_remove(place);
    }

    pub(crate) fn counted(&self) -> &[Key] {
        &self.pairs[..self.counted]
    }

    pub(crate) fn all(&self) -> &[Key] {
        &self.pairs
    }
}

impl Scene {
    /// Unity reports new touches by the engine's pair numbers and then those that go on, but all that two bodies share
    /// comes at once, where the first of it comes. Only the first hit of a fist counts, and a foot stands on what it is told
    /// of last.
    pub(crate) fn note_touches(&mut self) {
        self.end_touches(|pair| pair.is_none_or(|pair| pair.id.is_none() && pair.id_until_now.is_none()));
        let told = self.pairs.iter_mut().filter(|(_, pair)| !pair.contacts.is_empty());
        let mut told: Vec<(usize, Key, bool)> = told
            .filter_map(|(key, pair)| Some((pair.id.or(pair.id_until_now.take())?, *key, pair.has_just_met)))
            .collect();
        told.sort_unstable();
        let (new, going_on): (Vec<_>, Vec<_>) = told.into_iter().partition(|(.., is_new)| *is_new);
        let mut known = self.lasting.counted().to_vec();
        known.sort_unstable();
        let is_heard = |(one, other): Key| [one, other].iter().any(|own| self.shapes[*own].hears_lasting_touches);
        let going_on = going_on.into_iter().map(|(_, key, _)| key);
        let waited = going_on.filter(|key| is_heard(*key) && known.binary_search(key).is_err()).collect::<Vec<_>>();
        let new: Vec<Key> = new.into_iter().map(|(_, key, _)| key).collect();
        let will_last: Vec<Key> = new.iter().copied().filter(|key| is_heard(*key)).collect();
        for key in waited {
            self.lasting.add(key);
        }
        for key in will_last {
            self.lasting.add_for_the_next_step(key);
        }
        self.end_touches(|pair| pair.is_none_or(|pair| pair.contacts.is_empty()));
        let mut touched = std::mem::take(&mut self.touched).into_iter();
        let told = self.by_two_owners(new.iter().chain(self.lasting.counted()));
        let told = told.into_iter().filter_map(|shapes| Some((shapes, self.pairs.get(&shapes)?)));
        let told = told.map(|(shapes, Pair { contacts, has_just_met, .. })| {
            let mut kept = touched.next().map(|before| before.contacts).unwrap_or_default();
            kept.clone_from(contacts);
            Touched { shapes, contacts: kept, is_new: *has_just_met }
        });
        self.touched = told.collect();
    }

    pub(crate) fn lasting_from_the_next_step(&mut self, (one, other): Key) {
        if [one, other].iter().any(|own| self.shapes[*own].hears_lasting_touches) {
            self.lasting.add_for_the_next_step((one, other));
        }
    }

    fn by_two_owners<'a>(&self, keys: impl Iterator<Item = &'a Key>) -> Vec<Key> {
        let owner = |shape: usize| self.shapes[shape].body.map_or(2 * shape + 1, |body| 2 * body);
        let with_owners = |(turn, key): (usize, &Key)| {
            let (one, other) = (owner(key.0), owner(key.1));
            ((one.min(other), one.max(other)), turn, *key)
        };
        let mut listed: Vec<_> = keys.enumerate().map(with_owners).collect();
        listed.sort_unstable();
        let shared = listed.chunk_by(|(one, ..), (other, ..)| one == other);
        let mut turns: Vec<(usize, usize, Key)> =
            shared.flat_map(|all| all.iter().map(|(_, turn, key)| (all[0].1, *turn, *key))).collect();
        turns.sort_unstable();
        turns.into_iter().map(|(.., key)| key).collect()
    }

    fn end_touches(&mut self, is_over: impl Fn(Option<&Pair>) -> bool) {
        let known = self.lasting.all().iter().map(|key| (self.pairs.get(key), *key));
        let over = known.filter(|(pair, _)| is_over(*pair)).map(|(pair, key)| (pair.and_then(|pair| pair.id), key));
        let mut over: Vec<(Option<usize>, Key)> = over.collect();
        over.sort_by_key(|(id, _)| *id);
        for (_, key) in over {
            self.lasting.end(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Lasting;

    #[test]
    fn a_gap_is_filled_by_the_last_touch_that_counts_already() {
        let mut lasting = Lasting::default();
        (0..4).for_each(|shape| lasting.add_for_the_next_step((shape, 9)));
        assert_eq!(lasting.counted(), []);
        lasting.count_all();
        lasting.add_for_the_next_step((4, 9));
        lasting.end(&(1, 9));
        assert_eq!(lasting.counted(), [(0, 9), (3, 9), (2, 9)]);
        lasting.add((5, 9));
        assert_eq!(lasting.all(), [(0, 9), (3, 9), (2, 9), (5, 9), (4, 9)]);
        lasting.end(&(4, 9));
        assert_eq!(lasting.all(), [(0, 9), (3, 9), (2, 9), (5, 9)]);
    }
}

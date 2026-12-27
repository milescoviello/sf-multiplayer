#[derive(Clone, Debug, Default)]
pub struct Ids {
    freed: Vec<usize>,
    next: usize,
}

impl Ids {
    pub fn take(&mut self) -> usize {
        self.freed.pop().unwrap_or_else(|| {
            self.next += 1;
            self.next - 1
        })
    }

    pub fn give_back(&mut self, id: usize) {
        self.freed.push(id);
    }
}

/// Which contacts share a batch changes the last bits, and the batches follow these ids, so they are kept and reused
/// exactly as the engine does it.
#[derive(Clone, Debug, Default)]
pub struct Groups {
    ids: Ids,
    of_body: Vec<usize>,
}

impl Groups {
    pub fn add_body(&mut self) {
        let id = self.ids.take();
        self.of_body.push(id);
    }

    pub fn of(&self, body: usize) -> usize {
        self.of_body[body]
    }

    pub fn join(&mut self, [a, b]: [usize; 2]) {
        let (kept, gone) = (self.of_body[a.min(b)], self.of_body[a.max(b)]);
        if kept != gone {
            self.of_body.iter_mut().filter(|group| **group == gone).for_each(|group| *group = kept);
            self.ids.give_back(gone);
        }
    }

    pub fn split(&mut self, [a, b]: [usize; 2], links: &[[usize; 2]]) {
        let (older, newer) = (a.min(b), a.max(b));
        if self.of_body[older] != self.of_body[newer] {
            return;
        }
        let leaving = self.linked_to(newer, links);
        if leaving[older] {
            return;
        }
        let id = self.ids.take();
        self.of_body.iter_mut().zip(leaving).filter(|(_, leaves)| *leaves).for_each(|(group, _)| *group = id);
    }

    fn linked_to(&self, start: usize, links: &[[usize; 2]]) -> Vec<bool> {
        let mut found = vec![false; self.of_body.len()];
        found[start] = true;
        let mut open = vec![start];
        while let Some(body) = open.pop() {
            for other in links.iter().filter_map(|[a, b]| match body {
                _ if *a == body => Some(*b),
                _ if *b == body => Some(*a),
                _ => None,
            }) {
                if !found[other] {
                    found[other] = true;
                    open.push(other);
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::Groups;

    #[test]
    fn a_group_keeps_the_older_bodys_id_and_the_last_freed_id_comes_back_first() {
        let mut groups = Groups::default();
        (0..4).for_each(|_| groups.add_body());
        groups.join([1, 0]);
        groups.join([2, 3]);
        assert_eq!(groups.of_body, [0, 0, 2, 2]);
        groups.split([0, 1], &[[2, 3]]);
        assert_eq!(groups.of_body, [0, 3, 2, 2]);
        groups.split([2, 3], &[]);
        assert_eq!(groups.of_body, [0, 3, 2, 1]);
    }

    #[test]
    fn a_chain_only_splits_where_nothing_else_holds_it() {
        let mut groups = Groups::default();
        (0..3).for_each(|_| groups.add_body());
        groups.join([0, 1]);
        groups.join([1, 2]);
        groups.split([0, 2], &[[0, 1], [1, 2]]);
        assert_eq!(groups.of_body, [0, 0, 0]);
        groups.split([0, 1], &[[1, 2]]);
        assert_eq!(groups.of_body, [0, 2, 2]);
    }
}

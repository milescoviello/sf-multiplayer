pub type Bodies = [Option<usize>; 2];

const IN_A_WORD: usize = u64::BITS as usize;
const IN_NO_ROUND: usize = usize::MAX;

#[derive(Clone, Debug, Default)]
pub struct Rounds {
    taken: Vec<Vec<u64>>,
    next: Vec<usize>,
    round_of: Vec<usize>,
    ends: Vec<usize>,
    order: Vec<usize>,
}

impl Rounds {
    /// No body appears twice in a round, so the engine can solve four contacts of one at once. The order of the rounds
    /// decides how a stack settles.
    pub fn sort(&mut self, constraints: &[Bodies], body_count: usize) {
        for taken in &mut self.taken {
            taken.clear();
            taken.resize(body_count, 0);
        }
        self.next.clear();
        self.next.resize(body_count, 0);
        self.round_of.clear();
        self.round_of.resize(constraints.len(), IN_NO_ROUND);
        for (index, bodies) in constraints.iter().enumerate() {
            if let [Some(a), Some(b)] = *bodies {
                let round = self.first_free_for(a, b);
                self.round_of[index] = round;
                for body in [a, b] {
                    self.next[body] = self.next[body].max(round + 1);
                }
            }
        }
        for (index, bodies) in constraints.iter().enumerate() {
            if let [Some(body), None] | [None, Some(body)] = *bodies {
                self.round_of[index] = self.next[body];
                self.next[body] += 1;
            }
        }
        self.count();
        self.level(constraints);
    }

    pub fn iter(&self) -> impl Iterator<Item = &[usize]> {
        (0..self.ends.len()).map(|round| &self.order[self.start_of(round)..self.ends[round]])
    }

    fn first_free_for(&mut self, a: usize, b: usize) -> usize {
        let free = |taken: &Vec<u64>| !(taken[a] | taken[b]);
        let word = self.taken.iter().position(|taken| free(taken) != 0).unwrap_or(self.taken.len());
        if word == self.taken.len() {
            self.taken.push(vec![0; self.next.len()]);
        }
        let taken = &mut self.taken[word];
        let bit = free(taken).trailing_zeros();
        for body in [a, b] {
            taken[body] |= 1 << bit;
        }
        word * IN_A_WORD + bit as usize
    }

    fn count(&mut self) {
        let placed = || self.round_of.iter().filter(|round| **round != IN_NO_ROUND);
        self.ends.clear();
        self.ends.resize(placed().max().map_or(0, |last| last + 1), 0);
        for round in placed() {
            self.ends[*round] += 1;
        }
        let mut start = 0;
        for end in &mut self.ends {
            start += std::mem::replace(end, start);
        }
        self.order.clear();
        self.order.resize(start, 0);
        for (index, round) in self.round_of.iter().enumerate().filter(|(_, round)| **round != IN_NO_ROUND) {
            self.order[self.ends[*round]] = index;
            self.ends[*round] += 1;
        }
    }

    fn start_of(&self, round: usize) -> usize {
        if round == 0 { 0 } else { self.ends[round - 1] }
    }

    fn level(&mut self, constraints: &[Bodies]) {
        let average = self.order.len().checked_div(self.ends.len()).unwrap_or_default();
        for round in (1..self.ends.len()).rev() {
            if self.ends[round] - self.ends[round - 1] >= average {
                continue;
            }
            let own = &self.order[self.ends[round - 1]..self.ends[round]];
            let mut busy: Vec<usize> = own.iter().flat_map(|index| constraints[*index]).flatten().collect();
            for from in (0..round).rev() {
                for at in (self.start_of(from)..self.ends[from]).rev() {
                    if self.ends[round] - self.ends[round - 1] >= average {
                        break;
                    }
                    let moved = self.order[at];
                    let bodies = constraints[moved].iter().flatten();
                    if bodies.clone().any(|body| busy.contains(body)) {
                        continue;
                    }
                    busy.extend(bodies);
                    let mut gap = at;
                    for end in &mut self.ends[from..round] {
                        *end -= 1;
                        self.order[gap] = self.order[*end];
                        gap = *end;
                    }
                    self.order[gap] = moved;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bodies, Rounds};

    fn in_rounds(constraints: &[Bodies], body_count: usize) -> Vec<Vec<usize>> {
        let mut rounds = Rounds::default();
        rounds.sort(constraints, body_count);
        rounds.iter().map(<[usize]>::to_vec).collect()
    }

    #[test]
    fn a_stack_alternates_and_the_floor_waits_for_its_body() {
        let stack = [[Some(0), Some(1)], [Some(1), Some(2)], [Some(2), Some(3)], [Some(0), None]];
        assert_eq!(in_rounds(&stack, 4), [vec![0, 2], vec![1, 3]]);
    }

    #[test]
    fn a_short_round_takes_from_the_end_of_the_one_before() {
        let floor = |body: usize| [Some(body), None];
        let six = [floor(0), [Some(0), Some(1)], floor(1), floor(2), floor(3), floor(4)];
        assert_eq!(in_rounds(&six, 5), [vec![1, 3, 4], vec![5, 0, 2]]);
        let nine = [&six[..], &[floor(5), floor(6), floor(7)]].concat();
        assert_eq!(in_rounds(&nine, 8), [vec![1, 3, 4, 5, 6], vec![7, 8, 0, 2]]);
    }

    #[test]
    fn a_body_that_touches_more_than_a_word_of_others_gets_a_round_for_each() {
        const OTHERS: usize = 70;
        let all: Vec<Bodies> = (1..=OTHERS).map(|other| [Some(0), Some(other)]).collect();
        assert_eq!(in_rounds(&all, OTHERS + 1), (0..OTHERS).map(|index| vec![index]).collect::<Vec<_>>());
    }
}

pub type Bodies = [Option<usize>; 2];

/// No body appears twice in a round, so the engine can solve four contacts of one at once. The order of the rounds
/// decides how a stack settles.
pub fn in_rounds(constraints: &[Bodies], body_count: usize) -> Vec<Vec<usize>> {
    let mut taken: Vec<Vec<bool>> = vec![vec![]; body_count];
    let mut rounds: Vec<Vec<usize>> = Vec::new();
    let mut last_round = vec![0; body_count];
    let mut fixed = Vec::new();
    for (index, bodies) in constraints.iter().enumerate() {
        let [Some(a), Some(b)] = *bodies else {
            fixed.push(index);
            continue;
        };
        let is_free = |round: usize| [a, b].iter().all(|body| !taken[*body].get(round).copied().unwrap_or(false));
        let most = taken[a].len().max(taken[b].len());
        let round = (0..most).find(|round| is_free(*round)).unwrap_or(most);
        for body in [a, b] {
            if taken[body].len() <= round {
                taken[body].resize(round + 1, false);
            }
            taken[body][round] = true;
            last_round[body] = last_round[body].max(round + 1);
        }
        place(&mut rounds, round, index);
    }
    fixed_after(&mut rounds, constraints, fixed, last_round);
    rounds
}

fn fixed_after(rounds: &mut Vec<Vec<usize>>, constraints: &[Bodies], fixed: Vec<usize>, mut next: Vec<usize>) {
    for index in fixed {
        if let Some(body) = constraints[index].iter().flatten().next() {
            place(rounds, next[*body], index);
            next[*body] += 1;
        }
    }
}

fn place(rounds: &mut Vec<Vec<usize>>, round: usize, index: usize) {
    if rounds.len() <= round {
        rounds.resize(round + 1, vec![]);
    }
    rounds[round].push(index);
}

#[cfg(test)]
mod tests {
    use super::in_rounds;

    #[test]
    fn a_stack_alternates_and_the_floor_waits_for_its_body() {
        let stack = [[Some(0), None], [Some(0), Some(1)], [Some(1), Some(2)], [Some(2), Some(3)]];
        assert_eq!(in_rounds(&stack, 4), [vec![1, 3], vec![2, 0]]);
    }
}

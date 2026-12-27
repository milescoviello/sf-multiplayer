pub type Bodies = [Option<usize>; 2];

/// No body appears twice in a round, so the engine can solve four contacts of one at once. The order of the rounds
/// decides how a stack settles.
pub fn in_rounds(constraints: &[Bodies], joints: usize, body_count: usize) -> Vec<Vec<usize>> {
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
    for round in &mut rounds {
        round.sort_by_key(|index| match *index {
            joint if joint < joints => (0, joint),
            contact => (1 + usize::from(constraints[contact].contains(&None)), contact),
        });
    }
    levelled(&rounds, constraints)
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

fn levelled(rounds: &[Vec<usize>], constraints: &[Bodies]) -> Vec<Vec<usize>> {
    let mut order = rounds.concat();
    let mut ends: Vec<usize> =
        rounds.iter().scan(0, |end, round| Some(*end + round.len()).inspect(|new| *end = *new)).collect();
    let average = order.len().checked_div(rounds.len()).unwrap_or_default();
    let start_of = |ends: &[usize], round: usize| if round == 0 { 0 } else { ends[round - 1] };
    for round in (1..rounds.len()).rev() {
        let mut busy: Vec<usize> =
            order[ends[round - 1]..ends[round]].iter().flat_map(|index| constraints[*index]).flatten().collect();
        let earlier =
            (0..round).rev().flat_map(|from| (start_of(&ends, from)..ends[from]).rev().map(move |at| (from, at)));
        for (from, at) in earlier.collect::<Vec<_>>() {
            if ends[round] - ends[round - 1] >= average {
                break;
            }
            let moved = order[at];
            let bodies = constraints[moved].iter().flatten();
            if bodies.clone().any(|body| busy.contains(body)) {
                continue;
            }
            busy.extend(bodies);
            let mut gap = at;
            for end in &mut ends[from..round] {
                *end -= 1;
                order[gap] = order[*end];
                gap = *end;
            }
            order[gap] = moved;
        }
    }
    (0..rounds.len()).map(|round| order[start_of(&ends, round)..ends[round]].to_vec()).collect()
}

#[cfg(test)]
mod tests {
    use super::in_rounds;

    #[test]
    fn a_stack_alternates_and_the_floor_waits_for_its_body() {
        let stack = [[Some(0), None], [Some(0), Some(1)], [Some(1), Some(2)], [Some(2), Some(3)]];
        assert_eq!(in_rounds(&stack, 0, 4), [vec![1, 3], vec![2, 0]]);
    }

    #[test]
    fn a_short_round_takes_from_the_end_of_the_one_before() {
        let floor = |body: usize| [Some(body), None];
        let six = [floor(0), [Some(0), Some(1)], floor(1), floor(2), floor(3), floor(4)];
        assert_eq!(in_rounds(&six, 0, 5), [vec![1, 3, 4], vec![5, 0, 2]]);
        let nine = [&six[..], &[floor(5), floor(6), floor(7)]].concat();
        assert_eq!(in_rounds(&nine, 0, 8), [vec![1, 3, 4, 5, 6], vec![7, 8, 0, 2]]);
    }
}

use sf_maps::Node;

pub(crate) fn leaves_first(nodes: &[Node], ranks: &[usize], node: usize) -> Vec<usize> {
    let above = |node: &usize| nodes[*node].parent.map(|parent| parent as usize);
    let mut path: Vec<usize> = std::iter::successors(Some(node), above).map(|node| ranks[node]).collect();
    path.reverse();
    path.push(usize::MAX);
    path
}

pub(crate) fn from_the_leaves(nodes: &[Node], ranks: &[usize], top: usize) -> Vec<usize> {
    let (mut is_below, mut first, mut next) =
        (vec![false; nodes.len()], vec![None; nodes.len()], vec![None; nodes.len()]);
    is_below[top] = true;
    for (node, own) in nodes.iter().enumerate().skip(top + 1) {
        if let Some(parent) = own.parent.map(|parent| parent as usize).filter(|parent| is_below[*parent]) {
            is_below[node] = true;
            next[node] = first[parent].replace(node);
        }
    }
    let (mut found, mut open) = (Vec::new(), vec![top]);
    while let Some(node) = open.pop() {
        found.push(node);
        let known = open.len();
        open.extend(std::iter::successors(first[node], |child| next[*child]));
        open[known..].sort_unstable_by_key(|child| (ranks[*child], *child));
    }
    found.reverse();
    found
}

pub(crate) fn is_active(nodes: &[Node], node: usize) -> bool {
    nodes[node].active && nodes[node].parent.is_none_or(|parent| is_active(nodes, parent as usize))
}

pub(crate) fn is_under(nodes: &[Node], node: usize, top: usize) -> bool {
    let parent = |node: &usize| nodes[*node].parent.map(|parent| parent as usize);
    std::iter::successors(Some(node), parent).any(|node| node == top)
}

#[cfg(test)]
mod tests {
    use sf_maps::Node;

    use super::{from_the_leaves, is_under, leaves_first};
    use crate::dice::Dice;

    fn node(parent: Option<usize>) -> Node {
        Node {
            name: String::new(),
            parent: parent.map(|parent| parent as u32),
            active: true,
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts: vec![],
            file_orders: vec![],
        }
    }

    #[test]
    fn what_hangs_deeper_comes_first_and_neighbours_by_their_rank() {
        let mut dice = Dice::begin("from_the_leaves");
        for _ in 0..200 {
            let count = 2 + dice.roll(40);
            let parent = |dice: &mut Dice, own: u32| (own > 0 && !dice.one_in(9)).then(|| dice.roll(own) as usize);
            let nodes: Vec<Node> = (0..count).map(|own| node(parent(&mut dice, own))).collect();
            let mut ranks: Vec<usize> = (0..nodes.len()).collect();
            (1..count).for_each(|own| ranks.swap(own as usize, dice.roll(own + 1) as usize));
            let top = dice.roll(count) as usize;
            let mut by_their_paths: Vec<usize> = (top..nodes.len()).filter(|own| is_under(&nodes, *own, top)).collect();
            by_their_paths.sort_by_key(|own| leaves_first(&nodes, &ranks, *own));
            assert_eq!(from_the_leaves(&nodes, &ranks, top), by_their_paths);
        }
    }
}

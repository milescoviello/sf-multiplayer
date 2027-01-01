use sf_maps::{Node, Part};

fn is_under(nodes: &[Node], node: usize, top: usize) -> bool {
    let parent = |node: &usize| nodes[*node].parent.map(|parent| parent as usize);
    std::iter::successors(Some(node), parent).any(|node| node == top)
}

pub fn awake(nodes: &[Node], own: usize) -> Option<usize> {
    let is_a_weapon = |node: &usize| nodes[*node].parts.iter().any(|part| matches!(part, Part::WeaponPickup { .. }));
    (own..nodes.len()).filter(is_a_weapon).find(|node| is_under(nodes, *node, own))
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part};

    use super::awake;
    use crate::answers::compare;

    fn node(parent: Option<u32>, active: bool, parts: Vec<Part>) -> Node {
        let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        Node {
            name: String::new(),
            parent,
            active,
            layer: 0,
            position: [0.0; 3],
            rotation,
            scale,
            parts,
            file_orders: vec![],
        }
    }

    fn weapon(fly_up_after: f32) -> Part {
        let (id, up_force, cant_be_pickled_up_for) = (1, 1.0, 1.0);
        Part::WeaponPickup {
            id,
            up_force,
            fly_up_after,
            cant_be_pickled_up_for,
            unending: false,
            send_the_movement_ability: None,
        }
    }

    #[test]
    fn a_weapon_that_is_switched_off_is_known_to_everyone_as_in_the_game() {
        compare("InitWeaponPickUpOnAwake", |dice, answers| {
            dice.roll(1_000_000);
            let mut nodes = vec![node(None, true, vec![])];
            for _ in 0..=dice.roll(4) {
                let parent = dice.roll(nodes.len() as u32);
                let is_last = parent as usize == nodes.len() - 1;
                let parent = if is_last { parent } else { 0 };
                let active = dice.chance();
                let parts = if dice.chance() { vec![weapon(dice.of(&[5.0, f32::INFINITY]))] } else { vec![] };
                nodes.push(node(Some(parent), active, parts));
            }
            match awake(&nodes, 0) {
                Some(weapon) if nodes[weapon].parts.iter().any(Part::is_ground_weapon) => {
                    answers.say(format_args!("registers {weapon}"));
                }
                Some(_) => {}
                None => answers.say("it fails"),
            }
        });
    }
}

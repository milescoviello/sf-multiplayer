use sf_maps::{Node, NodeId, Part};

use crate::level::Happening;
use crate::moment::Moment;

pub struct EnableObjectsPerPlayer;

impl EnableObjectsPerPlayer {
    pub fn start(objects: &[NodeId], moment: &mut Moment) {
        for object in objects {
            moment.set_active(*object as usize, false);
        }
        let count = i32::try_from(objects.len()).unwrap_or(i32::MAX);
        let chosen: Vec<usize> = (0..3).map(|_| moment.draw_whole([0, count]) as usize).collect();
        if moment.stage.side.makes_shared_things() {
            for place in &chosen {
                moment.set_active(objects[*place] as usize, true);
            }
        }
        moment.happened.push(Happening::Choose { node: moment.node, chosen });
    }

    pub fn recieve_map_info(own: &Node, chosen: &[u8]) -> Vec<usize> {
        let objects = own.parts.iter().find_map(|part| match part {
            Part::RandomObjects { nodes } => Some(nodes),
            _ => None,
        });
        let objects = objects.into_iter();
        objects.flat_map(|all| chosen.iter().filter_map(|at| Some(*all.get(usize::from(*at))? as usize))).collect()
    }
}

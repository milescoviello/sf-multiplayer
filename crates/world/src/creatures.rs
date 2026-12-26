use glam::{EulerRot, Quat, Vec2};
use sf_maps::Part;
use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, channel};

use crate::behaviour::{SnakeMind, accelerate};
use crate::scene::NodeId;
use crate::world::{Event, World};

const NOBODY: u8 = u8::MAX;
const FARTHEST_SIGHT: f32 = 100.0;
const BORED_AFTER: f32 = 1.0;
const TELLS_EVERY: f32 = 0.5;

impl World {
    /// The game hatches them when the map loads; by the start of the fight every client has loaded the map as well.
    pub(crate) fn hatch_snakes(&mut self) {
        let Some(map) = self.map else { return };
        let pack = self.pack.clone();
        for (node, parts) in pack.maps[map].tree.nodes.iter().map(|node| &node.parts).enumerate() {
            for part in parts {
                let Part::SnakeSpawner { spawns } = part else { continue };
                let nest = self.scene.place(node);
                for spawn in spawns {
                    let [x, y, z] = spawn.rotation.map(f32::to_radians);
                    let rotation = nest.rotation * Quat::from_euler(EulerRot::YXZ, y, x, z);
                    self.spawn(spawn.spawnable, nest.point(spawn.position.into()), rotation, true);
                }
            }
        }
    }

    pub(crate) fn guide_snake(&mut self, root: NodeId, mind: &mut SnakeMind, seconds: f32) {
        const WAKES_AFTER: f32 = 0.5;
        mind.age += seconds;
        if mind.age < WAKES_AFTER {
            return;
        }
        let head = mind.snake.head.map_or(root, |head| mind.first + head as usize);
        let (place, _) = self.scene.pose(head);
        if mind.chased > BORED_AFTER {
            (mind.chased, mind.target) = (0.0, None);
            self.tell_target(mind, NOBODY);
        }
        for (index, segment) in mind.snake.segments.iter().enumerate() {
            let phase = (self.clock + mind.offset) * -15.0 * mind.pace + index as f32;
            let lift = (phase.cos() - 0.3) * seconds * 3000.0 - mind.snake.gravity;
            accelerate(&mut self.scene, mind.first + *segment as usize, Vec2::Y * lift * seconds);
        }
        if let Some(target) = mind.target.and_then(|slot| self.player_place(slot)) {
            mind.chased += seconds;
            let sideways = (target.x - place.x).signum();
            let climbing = if target.y > place.y { 0.5 } else { 0.0 };
            let pull = Vec2::new(sideways, climbing) * mind.snake.speed * seconds;
            accelerate(&mut self.scene, head, pull * seconds);
            return;
        }
        let wander = ((self.clock + mind.offset) * -mind.pace).cos() * 4000.0;
        accelerate(&mut self.scene, head, Vec2::X * wander * seconds * seconds);
        let may_tell = self.clock - mind.told_at >= TELLS_EVERY;
        if may_tell && let Some((slot, _)) = self.nearest_player(place, mind.snake.sight.min(FARTHEST_SIGHT)) {
            self.tell_target(mind, slot);
            mind.target = Some(slot);
        }
    }

    fn tell_target(&mut self, mind: &mut SnakeMind, slot: u8) {
        let Some(object) = mind.object.filter(|_| self.clock - mind.told_at >= TELLS_EVERY) else { return };
        mind.told_at = self.clock;
        let mut body = Writer::with_capacity(3);
        body.u16(object).u8(slot);
        self.events.push(Event { kind: MsgType::OBJECT_UPDATE, channel: channel::OBJECT_UPDATE, body: body.finish() });
    }

    pub(crate) fn pull_in(&mut self, node: NodeId, seconds: f32) {
        let place = self.scene.place(node);
        let (size, center) = (place.scale.x, crate::outline::flat(place.position));
        let mut torn = Vec::new();
        for index in 0..self.scene.nodes.len() {
            if !self.scene.nodes[index].own_body || self.scene.nodes[index].gone {
                continue;
            }
            let Some(body) = self.scene.body_mut(index) else { continue };
            let away = body.center_of_mass() - center;
            let near = away.length() < size * 4.0 + 1.0;
            let is_piece = self.pieces.values().any(|piece| piece.is_at(index));
            let pull = if is_piece && near { 5.0 } else { 1.0 };
            if is_piece && near {
                torn.push((index, -away.normalize_or_zero()));
            }
            let Some(body) = self.scene.body_mut(index).filter(|body| body.is_dynamic()) else { continue };
            let reach = size * 30.0 * pull;
            let share = (1.0 - away.length() / reach).max(0.0);
            let speed = -away.normalize_or_zero() * 500.0 * seconds * pull * (1.0 + size) * share * seconds;
            body.set_linvel((body.linvel() + speed) * 0.9, true);
        }
        for (node, toward) in torn {
            self.tear(node, toward);
        }
    }
}

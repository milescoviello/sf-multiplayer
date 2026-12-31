use sf_maps::SnakeSpawn;
use sf_physics::math::Transform;
use sf_physics::script::turn_turn;
use sf_physics::unity::{euler_degrees, from_euler_degrees, stored_rotation};

use crate::level::Happening;
use crate::moment::Moment;
use crate::vector;

pub struct SnakeSpawner;

impl SnakeSpawner {
    pub fn start(spawns: &[SnakeSpawn], moment: &mut Moment) {
        let own = moment.object();
        let Transform { position, rotation } = own.place();
        let spawns = if moment.is_guest() { &[] } else { spawns };
        for spawn in spawns {
            let turned = turn_turn(rotation, from_euler_degrees(spawn.rotation));
            let place = if moment.is_online() {
                Transform {
                    position: own.point(vector(spawn.position)),
                    rotation: stored_rotation(from_euler_degrees(euler_degrees(turned).to_array())),
                }
            } else {
                Transform { position: position + vector(spawn.position), rotation: stored_rotation(turned) }
            };
            moment.happened.push(Happening::Spawn {
                spawnable: spawn.spawnable,
                place,
                degrees: euler_degrees(turned),
                is_shared: true,
                removed_off_screen: false,
            });
        }
        moment.destroy(moment.node);
    }
}

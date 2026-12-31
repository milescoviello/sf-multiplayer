use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::from_euler_degrees;
use sf_runtime::single_to_string;

use crate::scene::{Ray, Scene, Thing};

const FRACTOR: f32 = 1.0;
const FURTHEST: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Right,
    Left,
    Up,
    Down,
}

impl Direction {
    const ALL: [Self; 4] = [Self::Right, Self::Left, Self::Up, Self::Down];

    fn along(self) -> Vec3 {
        match self {
            Self::Right => vec3(0.0, 0.0, 1.0),
            Self::Left => vec3(0.0, 0.0, -1.0),
            Self::Up => vec3(0.0, 1.0, 0.0),
            Self::Down => vec3(0.0, -1.0, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SpikeRotateFromNormal {
    is_using: bool,
}

impl SpikeRotateFromNormal {
    pub fn begin(&mut self) {
        self.is_using = true;
    }

    pub fn exit(thing: Thing, scene: &mut impl Scene) {
        scene.destroy_the_special_behaviour(thing);
    }

    pub fn update(self, thing: Thing, scene: &mut impl Scene) {
        if self.is_using {
            Self::do_ray_casts(thing, scene);
        }
    }

    fn do_ray_casts(thing: Thing, scene: &mut impl Scene) {
        let position = scene.position(thing);
        let mut closest = (f32::INFINITY, Direction::Right);
        for direction in Direction::ALL {
            let along = direction.along();
            let ray = Ray { origin: position - along * FRACTOR, direction: along };
            let Some(hit) = scene.raycast(ray) else { continue };
            let is_a_spike = scene.name(scene.root(hit.thing)).to_lowercase().contains("spike");
            if hit.distance < closest.0 && !is_a_spike {
                closest = (hit.distance, direction);
            }
        }
        let (distance, direction) = closest;
        if distance <= FURTHEST {
            Self::rotate_towards(thing, direction, scene);
            scene.info(format!("ClosestDirection: {direction:?} Dis: {}", single_to_string(distance)));
        }
    }

    fn rotate_towards(thing: Thing, direction: Direction, scene: &mut impl Scene) {
        scene.set_rotation(thing, from_euler_degrees(Self::get_rotation_for_direction(direction).to_array()));
    }

    pub fn get_rotation_for_direction(direction: Direction) -> Vec3 {
        let across = match direction {
            Direction::Right => 180.0,
            Direction::Left => 0.0,
            Direction::Up => 90.0,
            Direction::Down => 270.0,
        };
        vec3(across, 0.0, 0.0)
    }
}

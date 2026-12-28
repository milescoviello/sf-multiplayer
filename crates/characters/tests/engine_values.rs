use std::collections::BTreeMap;
use std::path::PathBuf;

use sf_maps::{Curve, Key};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script;
use sf_physics::unity::{self, Local, Object, stored_rotation};

const UNIT: Vec3 = vec3(1.0, 1.0, 1.0);

struct Given<'a>(&'a [f32]);

impl Given<'_> {
    fn number(&mut self) -> f32 {
        let (first, rest) = self.0.split_first().expect("a number");
        self.0 = rest;
        *first
    }

    fn vector(&mut self) -> Vec3 {
        vec3(self.number(), self.number(), self.number())
    }

    fn turn(&mut self) -> Quat {
        Quat { x: self.number(), y: self.number(), z: self.number(), w: self.number() }
    }

    fn local(&mut self) -> Local {
        Local { position: self.vector(), rotation: self.turn(), scale: self.vector() }
    }

    fn alone(&mut self) -> Object {
        Object::new(self.local(), [])
    }

    fn child(&mut self) -> Object {
        let parent = self.local();
        Object::new(self.local(), [parent])
    }

    fn curve(&mut self) -> Curve {
        let mut keys = Vec::new();
        while !self.0.is_empty() {
            let (time, value) = (self.number(), self.number());
            keys.push(Key { time, value, slope_in: self.number(), slope_out: self.number() });
        }
        Curve { keys }
    }
}

fn turned_only(turn: Quat) -> Object {
    Object::new(Local { position: Vec3::ZERO, rotation: turn, scale: UNIT }, [])
}

fn ours(name: &str, given: &mut Given) -> Option<Vec<f32>> {
    let turn = |q: Quat| vec![q.x, q.y, q.z, q.w];
    let vector = |v: Vec3| v.to_array().to_vec();
    Some(match name {
        "cos" => vec![script::cos(given.number())],
        "pow" => vec![script::power(given.number(), given.number())],
        "lerp" | "color_lerp" => vec![script::lerp(given.number(), given.number(), given.number())],
        "length" => vec![script::length(given.vector())],
        "direction" => vector(script::direction(given.vector())),
        "angle" => vec![script::angle_degrees(given.vector(), given.vector())],
        "dot" => vec![script::dot(given.vector(), given.vector())],
        "cross" => vector(script::cross(given.vector(), given.vector())),
        "distance" => vec![script::distance(given.vector(), given.vector())],
        "vector_lerp" => vector(script::lerp_vector(given.vector(), given.vector(), given.number())),
        "reflect" => vector(script::reflect(given.vector(), given.vector())),
        "turn_turn" => turn(script::turn_turn(given.turn(), given.turn())),
        "turn_vector" => vector(script::turn_vector(given.turn(), given.vector())),
        "euler" => turn(unity::from_euler_degrees(given.vector().to_array())),
        "euler_angles" => vector(unity::euler_degrees(given.turn())),
        "look_along" => turn(unity::look_along(given.vector())),
        "look_with_up" => turn(unity::look_with_up(given.vector(), given.vector())),
        "turn_lerp" => turn(unity::lerp(given.turn(), given.turn(), given.number())),
        "turn_slerp" => turn(unity::slerp(given.turn(), given.turn(), given.number())),
        "angle_axis" => {
            let degrees = given.number();
            turn(unity::around(given.vector(), degrees))
        }
        "rotate_towards" => {
            vector(unity::turned_toward(given.vector(), given.vector(), given.number(), given.number()))
        }
        "rotate" => {
            let own = given.turn();
            turn(stored_rotation(script::turn_turn(own, unity::from_euler_degrees(given.vector().to_array()))))
        }
        "put_rotation" => {
            let (own, scale, wanted) = (given.turn(), given.vector(), given.turn());
            let parent = Object::new(Local { position: Vec3::ZERO, rotation: own, scale }, []);
            turn(parent.local(&Transform { position: Vec3::ZERO, rotation: wanted }, UNIT).rotation)
        }
        "stored_turn" => turn(stored_rotation(given.turn())),
        "to_local_alone" | "put_position" => vector(given.alone().inverse_point(given.vector())),
        "to_world_alone" => vector(given.alone().point(given.vector())),
        "position" => vector(given.child().place().position),
        "rotation" => turn(given.child().place().rotation),
        "lossy_scale" => vector(given.child().scale()),
        "to_local" => vector(given.child().inverse_point(given.vector())),
        "to_world" => vector(given.child().point(given.vector())),
        "direction_to_local_alone" => vector(turned_only(given.turn()).turned_back(given.vector())),
        "direction_to_world_alone" => vector(turned_only(given.turn()).turned(given.vector())),
        "direction_to_local" => vector(given.child().turned_back(given.vector())),
        "direction_to_world" => vector(given.child().turned(given.vector())),
        "up" => vector(script::turn_vector(given.turn(), vec3(0.0, 1.0, 0.0))),
        "right" => vector(script::turn_vector(given.turn(), vec3(1.0, 0.0, 0.0))),
        "forward" => vector(script::turn_vector(given.turn(), vec3(0.0, 0.0, 1.0))),
        "curve" => {
            let time = given.number();
            vec![sf_maps::evaluate(&given.curve(), time)]
        }
        _ => return None,
    })
}

fn bits(words: &str) -> Vec<f32> {
    words.split_whitespace().map(|word| f32::from_bits(u32::from_str_radix(word, 16).expect("bits"))).collect()
}

#[test]
fn the_engines_functions_give_the_games_bits() {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/engine_values.txt");
    let file = std::env::var_os("SF_VALUES").map_or(own, PathBuf::from);
    let mut found: BTreeMap<String, (usize, usize, String)> = BTreeMap::new();
    for line in std::fs::read_to_string(file).expect("values").lines() {
        let (name, rest) = line.split_once(' ').expect("a name");
        let (given, wanted) = rest.split_once('>').expect("an answer");
        let (given, wanted) = (bits(given), bits(wanted));
        let (alike, all, first) = found.entry(name.to_owned()).or_default();
        *all += 1;
        let Some(answer) = ours(name, &mut Given(&given)) else { continue };
        if answer == wanted {
            *alike += 1;
        } else if first.is_empty() {
            *first = format!("{given:?} gives {answer:?} for {wanted:?}");
        }
    }
    let wrong = found.iter().filter(|(_, (alike, all, _))| alike != all);
    let told: Vec<String> =
        wrong.map(|(name, (alike, all, first))| format!("{name}: {alike} of {all}; {first}")).collect();
    assert!(told.is_empty(), "\n{}", told.join("\n"));
}

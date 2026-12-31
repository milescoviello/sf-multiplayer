use std::collections::BTreeMap;
use std::path::PathBuf;

use sf_maps::{Body, Collider, Curve, Key, Node, Part, PhysicsSettings, Shape, Surface, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script;
use sf_physics::unity::{self, Local, Object, stored_rotation};
use sf_stage::Stage;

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

const GUN: usize = 1;

fn gun(given: &mut Given) -> (Tree, usize) {
    let node =
        |parent: Option<u32>, Local { position, rotation: Quat { x, y, z, w }, scale }: Local, part: Option<Part>| {
            let (position, rotation, scale) = (position.to_array(), [x, y, z, w], scale.to_array());
            Node {
                name: String::new(),
                parent,
                active: true,
                layer: 0,
                position,
                rotation,
                scale,
                parts: part.into_iter().collect(),
                file_orders: vec![],
            }
        };
    let body = Body {
        file_order: 0,
        mass: 5.0,
        drag: 0.0,
        angular_drag: 0.05,
        gravity: true,
        kinematic: false,
        is_smoothed: false,
        collides_continuously: false,
        constraints: 0,
    };
    let still = Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: UNIT };
    let mut nodes = vec![node(None, still, None), node(Some(0), still, Some(Part::Body(body)))];
    let cube = |trigger: bool| {
        let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
        let surface = Surface::default();
        Some(Part::Collider(Collider { file_order: 0, shape, trigger, enabled: true, surface, hazard: None }))
    };
    while !given.0.is_empty() {
        nodes.push(node(Some(GUN as u32), given.local(), cube(false)));
    }
    let zone = nodes.len();
    nodes.push(Node { active: false, ..node(Some(GUN as u32), still, cube(true)) });
    (Tree { name: String::new(), nodes }, zone)
}

#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Until {
    SwitchedOn,
    Put,
    ZoneOn,
    ZoneTurned,
    ZoneOff,
}

fn held(given: &mut Given, until: Until) -> Vec<f32> {
    let root = Transform { position: vec3(0.0, 8.0, 0.0), rotation: Quat::IDENTITY };
    let there = (until >= Until::Put).then(|| Local { position: given.vector(), rotation: given.turn(), scale: UNIT });
    let (mut gun, zone) = gun(given);
    let mut stage = Stage::new(&PhysicsSettings::default());
    let mut added = stage.switch_on(&gun, root);
    if let Some(there) = there {
        stage.put(&mut gun, root, &added, (GUN, there));
    }
    if until >= Until::ZoneOn {
        stage.switch_triggers(&gun, root, &mut added, zone, true);
    }
    if until >= Until::ZoneTurned {
        stage.move_colliders(&gun, root, &added, zone);
    }
    if until >= Until::ZoneOff {
        stage.switch_triggers(&gun, root, &mut added, zone, false);
    }
    let body = &stage.scene.bodies[added.bodies[GUN].expect("a body")];
    let bits = |place: Transform| {
        let Quat { x, y, z, w } = place.rotation;
        place.position.to_array().into_iter().chain([x, y, z, w])
    };
    bits(body.pose()).chain(bits(body.center_in_body)).collect()
}

fn ours(name: &str, given: &mut Given) -> Option<Vec<f32>> {
    let turn = |q: Quat| vec![q.x, q.y, q.z, q.w];
    let vector = |v: Vec3| v.to_array().to_vec();
    Some(match name {
        "cos" => vec![script::cos(given.number())],
        "gun_switched_on" => held(given, Until::SwitchedOn),
        "gun_put" => held(given, Until::Put),
        "gun_zone_on" => held(given, Until::ZoneOn),
        "gun_zone_turned" => held(given, Until::ZoneTurned),
        "gun_zone_off" => held(given, Until::ZoneOff),
        "length" => vec![script::length(given.vector())],
        "direction" => vector(script::direction(given.vector())),
        "angle" => vec![script::angle_degrees(given.vector(), given.vector())],
        "lerp" => vec![script::lerp(given.number(), given.number(), given.number())],
        "dot" => vec![script::dot(given.vector(), given.vector())],
        "cross" => vector(script::cross(given.vector(), given.vector())),
        "distance" => vec![script::distance(given.vector(), given.vector())],
        "turn_turn" => turn(script::turn_turn(given.turn(), given.turn())),
        "turn_vector" => vector(script::turn_vector(given.turn(), given.vector())),
        "euler" => turn(unity::from_euler_degrees(given.vector().to_array())),
        "euler_angles" => vector(unity::euler_degrees(given.turn())),
        "look_along" => turn(unity::look_along(given.vector())),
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
        "moved_to_parent" => {
            let child = given.child();
            let Local { position, rotation, scale } = given.alone().taking_in(&child);
            [vector(position), turn(rotation), vector(scale)].concat()
        }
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

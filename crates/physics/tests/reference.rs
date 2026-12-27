use std::collections::HashMap;
use std::path::Path;

use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::{Body, BodyId, Locks, Scene, Settings};

struct Recording {
    facts: HashMap<String, Vec<f32>>,
    steps: Vec<HashMap<String, [u32; 13]>>,
}

fn float(word: &str) -> f32 {
    f32::from_bits(u32::from_str_radix(word, 16).expect("8 hex digits"))
}

fn floats(words: &[&str]) -> Vec<f32> {
    let bits = words.iter().filter(|word| word.len() == 8).filter_map(|word| u32::from_str_radix(word, 16).ok());
    bits.map(f32::from_bits).collect()
}

fn recording(path: &Path) -> Recording {
    let text = std::fs::read_to_string(path).expect("a recording");
    let mut found = Recording { facts: HashMap::new(), steps: vec![] };
    for line in text.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        match words[..] {
            [] | ["engine" | "contact", ..] => {}
            ["settings", ref rest @ ..] => {
                found.facts.insert("settings".into(), floats(rest));
            }
            ["body", name, ref rest @ ..] => {
                found.facts.insert(name.into(), floats(rest));
            }
            ["step", _] => found.steps.push(HashMap::new()),
            [name, ref numbers @ ..] => {
                let bits: Vec<u32> = numbers[..13].iter().map(|word| float(word).to_bits()).collect();
                let step = found.steps.last_mut().expect("a step line first");
                step.insert(name.into(), bits.try_into().expect("13 numbers"));
            }
        }
    }
    found
}

fn state(body: &Body) -> [u32; 13] {
    let Transform { rotation: q, position: p } = body.pose();
    let (v, w) = (body.velocity, body.spin);
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, v.x, v.y, v.z, w.x, w.y, w.z].map(f32::to_bits)
}

fn build(scene_file: &Path, recorded: &Recording) -> (Scene, HashMap<String, BodyId>) {
    let settings = &recorded.facts["settings"];
    let gravity = vec3(settings[1], settings[2], settings[3]);
    let mut scene = Scene::new(Settings { step_seconds: settings[0], gravity, ..Settings::default() });
    let mut names = HashMap::new();
    for line in std::fs::read_to_string(scene_file).expect("a scene").lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |index: usize| words[index].parse::<f32>().expect("a number");
        match words[0] {
            "body" if words[2] != "static" => {
                let facts = &recorded.facts[words[1]];
                let center = Transform {
                    position: vec3(facts[1], facts[2], facts[3]),
                    rotation: Quat { x: facts[7], y: facts[8], z: facts[9], w: facts[10] },
                };
                let mut body = Body {
                    center_to_world: Transform::IDENTITY,
                    center_in_body: center,
                    velocity: Vec3::ZERO,
                    spin: Vec3::ZERO,
                    inverse_mass: 1.0 / number(10),
                    inverse_inertia: vec3(facts[4], facts[5], facts[6]).map(|inertia| 1.0 / inertia),
                    drag: number(11),
                    spin_drag: number(12),
                    top_spin: facts[11],
                    locks: Locks::default(),
                    gravity: true,
                };
                body.set_pose(&Transform {
                    position: vec3(number(3), number(4), number(5)),
                    rotation: Quat { x: number(6), y: number(7), z: number(8), w: number(9) },
                });
                names.insert(words[1].to_owned(), scene.add(body));
            }
            "velocity" => {
                let body = &mut scene.bodies[names[words[1]]];
                body.velocity = vec3(number(2), number(3), number(4));
                body.spin = vec3(number(5), number(6), number(7));
            }
            _ => {}
        }
    }
    (scene, names)
}

fn compare(name: &str) -> Result<usize, String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let recorded = recording(&folder.join("recordings").join(format!("{name}.steps")));
    let (mut scene, names) = build(&folder.join("scenes").join(format!("{name}.scene")), &recorded);
    let fields = "px py pz qx qy qz qw vx vy vz wx wy wz".split(' ').collect::<Vec<_>>();
    for (step, wanted) in recorded.steps.iter().enumerate() {
        for (body, wanted) in wanted {
            let got = state(&scene.bodies[names[body]]);
            if let Some(at) = (0..13).find(|at| got[*at] != wanted[*at]) {
                let (got_value, wanted_value) = (f32::from_bits(got[at]), f32::from_bits(wanted[at]));
                let apart = i64::from(got[at].cast_signed()) - i64::from(wanted[at].cast_signed());
                let field = fields[at];
                return Err(format!(
                    "{name}: step {step}, {body}.{field}: {got_value:e}, the game has {wanted_value:e} ({apart} bits)"
                ));
            }
        }
        scene.step();
    }
    Ok(recorded.steps.len() - 1)
}

#[test]
fn bodies_fly_as_in_the_game() {
    for name in ["fall-free", "fall-damped-spin"] {
        assert_eq!(compare(name), Ok(60));
    }
}

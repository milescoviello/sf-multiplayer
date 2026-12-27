mod build;

use std::collections::HashMap;
use std::path::Path;

use sf_physics::Body;
use sf_physics::math::{Transform, vec3};
use sf_physics::unity::{Local, in_world, unit};

use build::{Facts, Line, build};

struct Recording {
    facts: Facts,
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
            ["joint", name, _, ref rest @ ..] => {
                found.facts.insert(format!("joint {name}"), floats(rest));
            }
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

fn compare(name: &str) -> Result<(), String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let recorded = recording(&folder.join("recordings").join(format!("{name}.steps")));
    let (mut scene, names) = build(&folder.join("scenes").join(format!("{name}.scene")), &recorded.facts);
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
    Ok(())
}

fn all_exact(scenes: &[&str]) {
    let wrong: Vec<String> = scenes.iter().filter_map(|scene| compare(scene).err()).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn bodies_fly_as_in_the_game() {
    all_exact(&["fall-free", "fall-damped-spin"]);
}

#[test]
fn crates_land_slide_and_sleep_as_in_the_game() {
    all_exact(&[
        "box-drop-flat",
        "box-drop-tilted",
        "box-slope",
        "drop-bouncy",
        "drop-smooth",
        "drop-smooth-tilted",
        "floor-five-tilted",
        "floor-four-rough",
        "floor-four-smooth",
    ]);
}

#[test]
fn crates_push_each_other_as_in_the_game() {
    all_exact(&[
        "air-touch-four-pairs",
        "air-touch-offset",
        "air-touch-rough",
        "air-touch-smooth",
        "batch-offset",
        "batch-offset-rough",
        "batch-rough",
        "box-stack-ten",
        "box-stack-two",
        "stack-five",
    ]);
}

#[test]
fn a_ball_bounces_and_rolls_as_in_the_game() {
    all_exact(&["sphere-bounce"]);
}

#[test]
fn joints_hold_as_in_the_game() {
    all_exact(&[
        "joint-ball",
        "joint-chain",
        "joint-drive",
        "joint-drive-hinge",
        "joint-fixed",
        "joint-hinge",
        "joint-limited",
        "joint-loose",
    ]);
}

#[test]
fn nested_objects_start_where_unity_puts_them() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let recorded = recording(&folder.join("recordings/nested.steps"));
    let scene = std::fs::read_to_string(folder.join("scenes/nested.scene")).expect("a scene");
    let (mut places, mut parents) = (HashMap::new(), HashMap::new());
    for line in scene.lines().map(Line::new) {
        let name = line.word(1);
        match line.word(0) {
            "parent" => {
                let place = Local { position: line.vector(2), rotation: unit(line.rotation(5)), scale: line.vector(9) };
                places.insert(name, place);
            }
            "body" => {
                let scale = vec3(1.0, 1.0, 1.0);
                places.insert(name, Local { position: line.vector(3), rotation: unit(line.rotation(6)), scale });
            }
            "inside" => {
                parents.insert(name, line.word(2));
            }
            _ => {}
        }
    }
    for (body, wanted) in &recorded.steps[0] {
        let above = std::iter::successors(parents.get(body.as_str()), |parent| parents.get(*parent));
        let Transform { position: p, rotation: q } =
            in_world(&places[body.as_str()], above.map(|parent| places[parent]));
        let got = [p.x, p.y, p.z, q.x, q.y, q.z, q.w].map(f32::to_bits);
        assert_eq!(
            got.map(f32::from_bits),
            wanted[..7].iter().map(|bits| f32::from_bits(*bits)).collect::<Vec<_>>()[..],
            "{body}"
        );
    }
}

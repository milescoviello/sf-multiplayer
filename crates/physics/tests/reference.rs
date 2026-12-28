mod build;

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Anchors, Local, Object, joint_frames};
use sf_physics::{Body, Push};

use build::{Facts, build};

struct Recording {
    facts: Facts,
    steps: Vec<HashMap<String, [u32; 13]>>,
    inside: Vec<BTreeSet<(String, String)>>,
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
    let mut found = Recording { facts: HashMap::new(), steps: vec![], inside: vec![] };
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
            ["step", _] => {
                found.steps.push(HashMap::new());
                found.inside.push(BTreeSet::new());
            }
            ["inside", zone, body] => {
                found.inside.last_mut().expect("a step line first").insert((zone.into(), body.into()));
            }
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

fn compare(folder: &Path, name: &str) -> Result<(), String> {
    let recorded = recording(&folder.join("recordings").join(format!("{name}.steps")));
    let mut built = build(&folder.join("scenes").join(format!("{name}.scene")), &recorded.facts);
    let fields = "px py pz qx qy qz qw vx vy vz wx wy wz".split(' ').collect::<Vec<_>>();
    for (body, id) in &built.names {
        let Transform { position: p, rotation: q } = built.scene.bodies[*id].center_in_body;
        let i = built.scene.bodies[*id].inverse_inertia.map(|part| if part == 0.0 { 0.0 } else { 1.0 / part });
        let got = [p.x, p.y, p.z, i.x, i.y, i.z, q.x, q.y, q.z, q.w];
        let wanted = &recorded.facts[body][1..11];
        if !got.iter().zip(wanted).all(|(got, wanted)| (got + 0.0).to_bits() == (wanted + 0.0).to_bits()) {
            return Err(format!("{name}: the weight of {body} is {got:?}, the game has {wanted:?}"));
        }
    }
    for (step, wanted) in recorded.steps.iter().enumerate() {
        for (body, wanted) in wanted {
            let got = state(&built.scene.bodies[built.names[body]]);
            if let Some(at) = (0..13).find(|at| got[*at] != wanted[*at]) {
                let (got_value, wanted_value) = (f32::from_bits(got[at]), f32::from_bits(wanted[at]));
                let apart = i64::from(got[at].cast_signed()) - i64::from(wanted[at].cast_signed());
                let field = fields[at];
                return Err(format!(
                    "{name}: step {step}, {body}.{field}: {got_value:e}, the game has {wanted_value:e} ({apart} bits)"
                ));
            }
        }
        built.after(step);
        let scene = &mut built.scene;
        for (body, forces) in &built.forces {
            let turned = scene.bodies[*body].pose().rotation.rotate(forces[1]);
            for force in [forces[0], turned].into_iter().filter(|force| *force != Vec3::ZERO) {
                scene.bodies[*body].shove(force, Push::Force);
            }
        }
        let zones = std::mem::take(&mut built.zones);
        let inside: Vec<_> = zones
            .iter()
            .flat_map(|(name, zone)| scene.shapes_inside(zone).into_iter().map(move |shape| (name, zone, shape)))
            .collect();
        scene.step();
        let still = inside.into_iter().filter(|(_, zone, shape)| scene.still_meets(zone, *shape));
        let name_of = |shape: usize| {
            let own = built.names.iter().find(|(_, body)| Some(**body) == scene.shapes[shape].body);
            own.map(|(name, _)| name.clone()).unwrap_or_default()
        };
        let found: BTreeSet<_> = still.map(|(zone, _, shape)| (zone.clone(), name_of(shape))).collect();
        if let Some(wanted) = recorded.inside.get(step + 1).filter(|wanted| **wanted != found) {
            return Err(format!("{name}: in step {} are {found:?}, the game has {wanted:?}", step + 1));
        }
        built.zones = zones;
    }
    Ok(())
}

fn wrong_in(folder: &Path) -> String {
    let names = std::fs::read_dir(folder.join("recordings")).expect("recordings").map(|entry| {
        let path = entry.expect("a recording").path();
        path.file_stem().and_then(|name| name.to_str()).expect("a name").to_owned()
    });
    let mut wrong: Vec<String> = names.filter_map(|name| compare(folder, &name).err()).collect();
    wrong.sort();
    wrong.join("\n")
}

#[test]
fn every_recorded_scene_moves_as_in_the_game() {
    let wrong = wrong_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"));
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
#[ignore = "needs a folder with scenes and recordings in SF_RECORDINGS"]
fn own_recordings_move_as_in_the_game() {
    let folder = std::env::var("SF_RECORDINGS").expect("SF_RECORDINGS");
    let wrong = wrong_in(Path::new(&folder));
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn a_joint_with_swapped_axes_is_held_as_in_the_game() {
    let (axis, secondary) = (vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0));
    let upright = Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
    let anchors = Anchors { own: Vec3::ZERO, connected: None, axis, secondary };
    let [own, there] = joint_frames(&Object::new(upright, []), None, &anchors);
    let q = own.rotation;
    assert_eq!([q.x, q.y, q.z, q.w], [-0.5, -0.5, -0.5, 0.5]);
    assert_eq!(own, there);
}

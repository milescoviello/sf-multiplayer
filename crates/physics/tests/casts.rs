#[allow(dead_code)]
mod build;

use std::path::Path;

use sf_physics::Cast;
use sf_physics::casts::{Hit, direction};
use sf_physics::math::{Vec3, vec3};

use build::{Facts, Line, build};

const CASTS_PER_SCENE: usize = 480;

fn numbers(words: &[&str]) -> Vec<f32> {
    let bits = words.iter().filter_map(|word| u32::from_str_radix(word, 16).ok().filter(|_| word.len() == 8));
    bits.map(f32::from_bits).collect()
}

fn hit(words: &[f32]) -> Hit {
    let vector = |at: usize| vec3(words[at], words[at + 1], words[at + 2]);
    Hit { distance: words[0], point: vector(1), normal: vector(4) }
}

fn bits(hit: &Hit) -> [u32; 7] {
    let (p, n) = (hit.point + Vec3::ZERO, hit.normal + Vec3::ZERO);
    [hit.distance, p.x, p.y, p.z, n.x, n.y, n.z].map(f32::to_bits)
}

fn compare(name: &str) -> Vec<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/casts");
    let recording = std::fs::read_to_string(folder.join(format!("{name}.steps"))).expect("a recording");
    let mut facts = Facts::new();
    let mut answers = Vec::new();
    for words in recording.lines().map(|line| line.split(' ').collect::<Vec<_>>()) {
        match words[..] {
            ["settings", ref rest @ ..] => {
                facts.insert("settings".into(), numbers(rest));
            }
            ["ray" | "thick-ray", .., "miss"] => answers.push(None),
            ["ray" | "thick-ray", "along", _, _, _, _, ref rest @ ..] => answers.push(Some(hit(&numbers(rest)))),
            _ => {}
        }
    }
    let scene_file = folder.join(format!("{name}.scene"));
    let mut scene = build(&scene_file, &facts).scene;
    let text = std::fs::read_to_string(&scene_file).expect("a scene");
    let steps = text.lines().find_map(|line| line.strip_prefix("steps ")).and_then(|steps| steps.parse().ok());
    (0..steps.unwrap_or(0)).for_each(|_| scene.step());
    let casts: Vec<Line> = text.lines().filter(|line| line.contains("ray ")).map(Line::new).collect();
    assert_eq!((casts.len(), answers.len()), (CASTS_PER_SCENE, CASTS_PER_SCENE), "{name}");
    let cast_objects: Vec<Cast> = casts
        .iter()
        .map(|line| {
            let radius = if line.word(0) == "ray" { 0.0 } else { line.number(8) };
            Cast { from: line.vector(1), along: direction(line.vector(4)), reach: line.number(7), radius }
        })
        .collect();
    let mut batched = Vec::new();
    scene.nearest_many(&cast_objects, |_| true, |_, hit| batched.push(hit));
    assert_eq!(batched.len(), cast_objects.len());
    let mut wrong = Vec::new();
    for (index, (line, wanted)) in casts.iter().zip(&answers).enumerate() {
        let got = scene.nearest(&cast_objects[index], |_| true);
        let batch = batched[index];
        assert_eq!(got.as_ref().map(|(id, _)| *id), batch.as_ref().map(|(id, _)| *id), "{name} {index}");
        if got.as_ref().map(|(_, hit)| bits(hit)) != wanted.as_ref().map(bits) {
            wrong.push(format!("{name} {index} {}: {got:?}, the game has {wanted:?}", line.word(0)));
        }
        if batch.as_ref().map(|(_, hit)| bits(hit)) != wanted.as_ref().map(bits) {
            wrong.push(format!("{name} {index} batch: {batch:?}, the game has {wanted:?}"));
        }
    }
    wrong
}

#[test]
fn every_recorded_cast_hits_as_in_the_game() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/casts");
    let files = std::fs::read_dir(folder).expect("recordings").map(|entry| entry.expect("a file").path());
    let names = files.filter(|path| path.extension().is_some_and(|end| end == "steps"));
    let wrong: Vec<String> =
        names.flat_map(|path| compare(path.file_stem().and_then(|name| name.to_str()).expect("a name"))).collect();
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

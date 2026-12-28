use std::collections::HashMap;
use std::path::Path;

use sf_maps::{GameMap, Part, PhysicsSettings};
use sf_stage::{Frame, Level, Luck, Stage};
use sf_world::GameFiles;

type State = [f32; 13];

const FRAME_SECONDS: f32 = 1.0 / 60.0;

struct Recording {
    names: Vec<(String, bool)>,
    steps: Vec<HashMap<String, State>>,
}

fn float(word: &str) -> f32 {
    u32::from_str_radix(word, 16).map_or(f32::NAN, f32::from_bits)
}

fn recording(path: &Path) -> std::io::Result<Recording> {
    let mut found = Recording { names: vec![], steps: vec![] };
    for line in std::fs::read_to_string(path)?.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            [] | ["engine" | "settings" | "contact" | "joint", ..] => {}
            ["body", name, .., kind] => found.names.push((name.into(), kind == "dynamic")),
            ["step", _] => found.steps.push(HashMap::new()),
            [name, ref numbers @ ..] if numbers.len() > 13 => {
                let state: Vec<f32> = numbers[..13].iter().map(|word| float(word)).collect();
                if let (Some(step), Ok(state)) = (found.steps.last_mut(), state.try_into()) {
                    step.insert(name.into(), state);
                }
            }
            _ => {}
        }
    }
    Ok(found)
}

struct Outcome {
    bodies: usize,
    exact_steps: usize,
    steps: usize,
    first: String,
    furthest: f32,
    left_out: usize,
}

fn compare(map: &GameMap, settings: &PhysicsSettings, recorded: &Recording) -> Result<Outcome, String> {
    let mut stage = Stage::new(settings);
    let mut level = Level::new(&mut stage, &map.tree, Luck::of(|_, [_, most]| most));
    let bodies = level.added.bodies.clone();
    let nodes = map.tree.nodes.iter().enumerate();
    let active = |mut node: usize| loop {
        let own = &map.tree.nodes[node];
        match own.parent {
            _ if !own.active => return false,
            None => return true,
            Some(parent) => node = parent as usize,
        }
    };
    let holders: Vec<usize> = nodes
        .filter(|(node, own)| own.parts.iter().any(|part| matches!(part, Part::Body(_))) && active(*node))
        .map(|(node, _)| node)
        .collect();
    if holders.len() != recorded.names.len() {
        return Err(format!("{} bodies, the game has {}", holders.len(), recorded.names.len()));
    }
    let mut pairs = Vec::new();
    for (node, (name, dynamic)) in holders.iter().zip(&recorded.names) {
        if !name.ends_with(&map.tree.nodes[*node].name.replace(' ', "_")) {
            return Err(format!("{name} is {}", map.tree.nodes[*node].name));
        }
        if let (true, Some(body)) = (*dynamic, bodies[*node]) {
            pairs.push((name, body));
        }
    }
    let mut outcome = Outcome {
        bodies: pairs.len(),
        exact_steps: 0,
        steps: recorded.steps.len(),
        first: String::new(),
        furthest: 0.0,
        left_out: stage.left_out.len(),
    };
    for (step, wanted) in recorded.steps.iter().enumerate() {
        for (name, body) in &pairs {
            let Some(wanted) = wanted.get(*name) else { continue };
            let body = &stage.scene.bodies[*body];
            let (p, q) = (body.pose().position, body.pose().rotation);
            let (v, w) = (body.velocity, body.spin);
            let got = [p.x, p.y, p.z, q.x, q.y, q.z, q.w, v.x, v.y, v.z, w.x, w.y, w.z];
            let apart = (0..3).map(|axis| (got[axis] - wanted[axis]).abs()).fold(0.0, f32::max);
            outcome.furthest = outcome.furthest.max(apart);
            let differs = (0..13).find(|at| (got[*at] + 0.0).to_bits() != (wanted[*at] + 0.0).to_bits());
            if let (Some(at), true) = (differs, outcome.first.is_empty()) {
                let field = ["px", "py", "pz", "qx", "qy", "qz", "qw", "vx", "vy", "vz", "wx", "wy", "wz"][at];
                outcome.first = format!("{name}.{field} {:e} for {:e}", got[at], wanted[at]);
            }
        }
        if outcome.first.is_empty() {
            outcome.exact_steps = step + 1;
        }
        // A step is recorded before the frame's scripts run, and the first one was recorded before any frame.
        if step > 0 {
            level.update(&mut stage, Frame::of(FRAME_SECONDS));
        }
        level.step(&mut stage);
    }
    Ok(outcome)
}

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [pack, recordings, only @ ..] = &arguments[..] else {
        return Err("compare_maps PACK RECORDINGS [MAP]".into());
    };
    let GameFiles { pack, .. } = GameFiles::read(pack.as_ref())?;
    let mut exact = 0;
    for map in pack.maps.iter().filter(|map| only.is_empty() || only.contains(&map.name)) {
        let file = Path::new(recordings).join(format!("{}.steps", map.name.to_lowercase()));
        let recorded = recording(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        match compare(map, &pack.physics, &recorded) {
            Ok(Outcome { bodies, exact_steps, steps, first, furthest, left_out }) => {
                exact += usize::from(exact_steps == steps);
                println!(
                    "{:<10} {bodies:>4} bodies, exact for {exact_steps:>3} of {steps}, {furthest:.4} m off, {left_out} left out {first}",
                    map.name
                );
            }
            Err(why) => println!("{:<10} {why}", map.name),
        }
    }
    println!("{exact} maps match from start to end");
    Ok(())
}

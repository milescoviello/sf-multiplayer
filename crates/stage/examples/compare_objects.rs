use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use sf_maps::{GameMap, Node, Part, PhysicsSettings};
use sf_stage::{Frame, Level, Luck, Stage};

const FRAME_SECONDS: f32 = 1.0 / 60.0;
const FIELDS: [&str; 11] = ["on", "px", "py", "pz", "qx", "qy", "qz", "qw", "sx", "sy", "sz"];

type State = [u32; 11];

struct Step {
    frames: Vec<Frame>,
    changes: BTreeMap<usize, State>,
}

#[derive(Default)]
struct Recording {
    objects: Vec<(Option<usize>, String)>,
    steps: Vec<Step>,
    drawn: HashMap<(usize, String), f32>,
}

fn recording(path: &Path) -> Result<Recording, Box<dyn std::error::Error>> {
    let mut found = Recording::default();
    for line in std::fs::read_to_string(path)?.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["object", _, above, name] => {
                let own_name = name.split_once('-').filter(|(number, _)| is_number_of_a_body(number));
                found.objects.push((above.parse().ok(), own_name.map_or(name, |(_, rest)| rest).to_owned()));
            }
            ["drawn", object, script, value] => {
                found.drawn.insert((object.parse()?, script.into()), f32::from_bits(u32::from_str_radix(value, 16)?));
            }
            ["step", _] => {
                let frames = if found.steps.len() > 1 { vec![Frame::of(FRAME_SECONDS)] } else { vec![] };
                found.steps.push(Step { frames, changes: BTreeMap::new() });
            }
            ["frames", ref unscaled @ ..] => {
                let frame = |word: &&str| {
                    let unscaled_seconds = f32::from_bits(u32::from_str_radix(word, 16)?);
                    Ok::<Frame, std::num::ParseIntError>(Frame { seconds: FRAME_SECONDS, unscaled_seconds })
                };
                found.steps.last_mut().ok_or("frames before the first step")?.frames =
                    unscaled.iter().map(frame).collect::<Result<_, _>>()?;
            }
            ["o", object, on, ref numbers @ ..] => {
                let mut state = [u32::from(on == "on"); 11];
                for (part, word) in state[1..].iter_mut().zip(numbers) {
                    *part = bits(f32::from_bits(u32::from_str_radix(word, 16)?));
                }
                found.steps.last_mut().ok_or("an object before the first step")?.changes.insert(object.parse()?, state);
            }
            _ => {}
        }
    }
    Ok(found)
}

fn is_number_of_a_body(word: &str) -> bool {
    word.strip_prefix('b').is_some_and(|number| number.parse::<usize>().is_ok())
}

fn matched(nodes: &[Node], Recording { objects, steps, .. }: &Recording) -> Vec<Option<usize>> {
    let mut free: HashMap<(Option<usize>, String), Vec<usize>> = HashMap::new();
    for (index, (above, name)) in objects.iter().enumerate().rev() {
        free.entry((*above, name.clone())).or_default().push(index);
    }
    let mut found: Vec<Option<usize>> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let above = node.parent.map(|parent| found[parent as usize]);
        let is_lost = above == Some(None);
        let key = (above.flatten(), node.name.replace(' ', "_"));
        let alike = free.get_mut(&key).filter(|_| !is_lost);
        found.push(alike.and_then(|alike| {
            let wanted = state(node);
            let is_it = |object: &usize| steps[0].changes.get(object).is_some_and(|own| own[1..] == wanted[1..]);
            let place = alike.iter().rposition(is_it).or(alike.len().checked_sub(1))?;
            Some(alike.remove(place))
        }));
    }
    found
}

fn state(node: &Node) -> State {
    let ([px, py, pz], [qx, qy, qz, qw], [sx, sy, sz]) = (node.position, node.rotation, node.scale);
    let mut state = [u32::from(node.active); 11];
    for (part, number) in state[1..].iter_mut().zip([px, py, pz, qx, qy, qz, qw, sx, sy, sz]) {
        *part = bits(number);
    }
    state
}

fn bits(number: f32) -> u32 {
    (number + 0.0).to_bits()
}

/// The recorder seeds the game's generator with the number of the level, so a script's draws are a stretch of its row.
fn row_of_draws(seed: u32) -> Vec<f32> {
    const STEPS: u32 = 0x7f_ffff;
    let next = |before: &u32| Some(before.wrapping_mul(1_812_433_253).wrapping_add(1));
    let mut state: Vec<u32> = std::iter::successors(Some(seed), next).take(4).collect();
    let mut draw = || {
        let mixed = state[0] ^ (state[0] << 11);
        let new = state[3] ^ (state[3] >> 19) ^ mixed ^ (mixed >> 8);
        state.remove(0);
        state.push(new);
        (new & STEPS) as f32 * 1.192_093e-7
    };
    (0..20_000).map(|_| draw()).collect()
}

fn between([low, high]: [f32; 2], drawn: f32) -> f32 {
    low * drawn + (1.0 - drawn) * high
}

fn luck(map: &GameMap, objects: &[Option<usize>], recorded: &Recording) -> Luck {
    let drawn = |node: usize, script: &str| recorded.drawn.get(&(objects[node]?, script.to_owned())).copied();
    let (mut left, mut shares): (HashMap<usize, Vec<f32>>, HashMap<usize, Vec<f32>>) = Default::default();
    let row = row_of_draws(map.scene);
    for (node, own) in map.tree.nodes.iter().enumerate() {
        for part in &own.parts {
            if let (Part::CodeAnimation(motion), Some(duration)) = (part, drawn(node, "CodeAnimation")) {
                let stretch = drawn(node, "RandomValue");
                left.insert(node, vec![duration - motion.duration * stretch.unwrap_or(1.0)]);
                left.entry(node).or_default().extend(stretch);
            }
            if let (Part::RandomVariation { scale, .. }, Some(object)) = (part, objects[node]) {
                let grown = f32::from_bits(recorded.steps[0].changes[&object][8]) / own.scale[0];
                let fits = |drawn: &f32| (between([1.0 - scale, 1.0 + scale], *drawn) - grown).abs() < 1e-6;
                let first = row.iter().position(fits).unwrap_or_default();
                shares.insert(node, row[first..first + 4].iter().rev().copied().collect());
            }
            if let Part::RandomObjects { nodes } = part {
                let is_on =
                    |node: u32| objects[node as usize].is_some_and(|object| recorded.steps[0].changes[&object][0] == 1);
                let chosen = (0..nodes.len()).filter(|place| is_on(nodes[*place])).map(|place| place as f32 + 0.5);
                left.insert(node, chosen.cycle().take(3).collect());
            }
        }
    }
    Box::new(move |node, limits| match shares.get_mut(&node).and_then(Vec::pop) {
        Some(share) => between(limits, share),
        None => left.get_mut(&node).and_then(Vec::pop).unwrap_or(limits[1]),
    })
}

fn compare(map: &GameMap, settings: &PhysicsSettings, recorded: &Recording) -> String {
    let mut stage = Stage::new(settings);
    let objects = matched(&map.tree.nodes, recorded);
    let mut level = Level::new(&mut stage, &map.tree, None, luck(map, &objects, recorded));
    let mut now: HashMap<usize, State> = HashMap::new();
    let (mut moving, mut wrong) = (BTreeSet::new(), BTreeMap::new());
    for (index, step) in recorded.steps.iter().enumerate() {
        if index > 0 {
            step.frames.iter().for_each(|frame| level.update(&mut stage, *frame));
            level.step(&mut stage);
        }
        for (node, object) in objects.iter().enumerate() {
            let Some(object) = object else { continue };
            if level.added.bodies[node].is_some_and(|body| !stage.scene.bodies[body].is_kinematic) {
                continue;
            }
            if let Some(change) = step.changes.get(object)
                && now.insert(node, *change).is_some()
            {
                moving.insert(node);
            }
            let Some(wanted) = now.get(&node) else { continue };
            let got = state(&level.tree.nodes[node]);
            if let Some(at) = (0..11).find(|at| got[*at] != wanted[*at]) {
                wrong.entry(node).or_insert_with(|| {
                    let name = &map.tree.nodes[node].name;
                    let [got, wanted] = [got[at], wanted[at]].map(f32::from_bits);
                    format!("{name} ({node}) step {index} {} {got:e} for {wanted:e}", FIELDS[at])
                });
            }
        }
    }
    let left_out = objects.iter().filter(|object| object.is_none()).count();
    let first = wrong.values().next().cloned().unwrap_or_default();
    format!("{:<10} {:>3} move, {:>3} wrong, {left_out} not found {first}", map.name, moving.len(), wrong.len())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [pack, recordings, only @ ..] = &arguments[..] else {
        return Err("compare_objects PACK RECORDINGS [MAP...]".into());
    };
    let pack = sf_maps::load(pack.as_ref())?;
    for map in pack.maps.iter().filter(|map| only.is_empty() || only.contains(&map.name)) {
        let file = Path::new(recordings).join(format!("{}.steps", map.name.to_lowercase()));
        match recording(&file) {
            Ok(recorded) => println!("{}", compare(map, &pack.physics, &recorded)),
            Err(why) => println!("{:<10} {}: {why}", map.name, file.display()),
        }
    }
    Ok(())
}

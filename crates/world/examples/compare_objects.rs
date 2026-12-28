use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use sf_characters::{Brawl, MAP, Moment, News, Thing};
use sf_maps::{Body, Collider, GameMap, Node, Part, Shape, Surface, Tree};
use sf_physics::math::{Quat, Transform, vec3};
use sf_stage::{Cue, Frame, Happening, Level, Luck, Stage};
use sf_world::GameFiles;

const FIELDS: [&str; 11] = ["on", "px", "py", "pz", "qx", "qy", "qz", "qw", "sx", "sy", "sz"];

type State = [u32; 11];

#[derive(Clone, Copy)]
enum Sight {
    Frame(Frame),
    Map(Cue),
    Fight,
}

struct Step {
    seen: Vec<Sight>,
    changes: BTreeMap<usize, State>,
}

#[derive(Default)]
struct Recording {
    objects: Vec<(Option<usize>, String)>,
    there_from_the_start: usize,
    steps: Vec<Step>,
    drawn: HashMap<(usize, String), f32>,
}

fn recording(path: &Path) -> Result<Recording, Box<dyn std::error::Error>> {
    let mut found = Recording::default();
    let mut told_share = 0.0;
    let number = |word: &str| Ok::<f32, std::num::ParseIntError>(f32::from_bits(u32::from_str_radix(word, 16)?));
    for line in std::fs::read_to_string(path)?.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let sight = match words[..] {
            ["frame", scaled, unscaled, share] => {
                told_share = number(share)?;
                Some(Sight::Frame(Frame { seconds: number(scaled)?, unscaled_seconds: number(unscaled)? }))
            }
            ["map", "off"] => Some(Sight::Map(Cue::Hide { share_of_a_step: told_share })),
            ["map", "on"] => Some(Sight::Map(Cue::SlideIn)),
            ["map", "free"] => Some(Sight::Map(Cue::LetGo)),
            ["fight"] => Some(Sight::Fight),
            _ => None,
        };
        if let Some(step) = found.steps.last_mut() {
            step.seen.extend(sight);
        }
        match words[..] {
            ["object", _, above, name] => {
                let own_name = name.split_once('-').filter(|(number, _)| is_number_of_a_body(number));
                found.objects.push((above.parse().ok(), own_name.map_or(name, |(_, rest)| rest).to_owned()));
            }
            ["drawn", object, script, value] => {
                found.drawn.insert((object.parse()?, script.into()), f32::from_bits(u32::from_str_radix(value, 16)?));
            }
            ["step", number] => {
                if number == "1" {
                    found.there_from_the_start = found.objects.len();
                }
                found.steps.push(Step { seen: vec![], changes: BTreeMap::new() });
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
    for at in 2..found.steps.len() {
        let [before, last, hidden] = [&found.steps[at - 2], &found.steps[at - 1], &found.steps[at]];
        let is_hidden = hidden.seen.iter().position(|sight| matches!(sight, Sight::Map(Cue::Hide { .. })));
        if let Some(place) = is_hidden
            && let Sight::Map(Cue::Hide { share_of_a_step: told }) = hidden.seen[place]
        {
            let share_of_a_step = find_the_share(told, [before, last, hidden]);
            found.steps[at].seen[place] = Sight::Map(Cue::Hide { share_of_a_step });
        }
    }
    Ok(found)
}

/// Unity counts time in doubles and tells it in floats, so the exact share is searched for around the told one.
fn find_the_share(told: f32, [before, last, hidden]: [&Step; 3]) -> f32 {
    const FARTHEST: i32 = 3000;
    let part = |step: &Step, object: &usize, part: usize| step.changes.get(object).map(|own| f32::from_bits(own[part]));
    let heights = hidden.changes.keys().flat_map(|object| [(*object, 1), (*object, 2)]);
    let moved: Vec<[f32; 3]> = heights
        .filter_map(|(object, axis)| {
            Some([part(before, &object, axis)?, part(last, &object, axis)?, part(hidden, &object, axis)?])
        })
        .collect();
    let shares = (0..FARTHEST).flat_map(|away| [away, -away]);
    let shares = shares.map(|away| f32::from_bits(told.to_bits().wrapping_add_signed(away)));
    let fits = |share: &f32| {
        moved.iter().filter(|[from, to, shown]| bits(from * (1.0 - share) + to * share) == bits(*shown)).count()
    };
    shares.max_by_key(|share| fits(share)).unwrap_or(told)
}

fn is_number_of_a_body(word: &str) -> bool {
    word.strip_prefix('b').is_some_and(|number| number.parse::<usize>().is_ok())
}

fn matched(nodes: &[Node], Recording { objects, there_from_the_start, steps, .. }: &Recording) -> Vec<Option<usize>> {
    let mut free: HashMap<(Option<usize>, String), Vec<usize>> = HashMap::new();
    for (index, (above, name)) in objects[..*there_from_the_start].iter().enumerate().rev() {
        free.entry((*above, name.clone())).or_default().push(index);
    }
    let mut found: Vec<Option<usize>> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let above = holder(nodes, node).map(|parent| found[parent]);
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

fn holder(nodes: &[Node], node: &Node) -> Option<usize> {
    let above = std::iter::successors(node.parent, |above| nodes[*above as usize].parent);
    let gathers = |own: &Node| own.parts.iter().any(|part| matches!(part, Part::GathersWhatIsBelow));
    let group = above.map(|above| above as usize).find(|above| gathers(&nodes[*above]));
    group.filter(|_| node.active).or(node.parent.map(|parent| parent as usize))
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
    Luck::of(move |node, limits| match shares.get_mut(&node).and_then(Vec::pop) {
        Some(share) => between(limits, share),
        None => left.get_mut(&node).and_then(Vec::pop).unwrap_or(limits[1]),
    })
}

fn thrown_in(scene: &Path) -> Option<(Tree, [f32; 3])> {
    let text = std::fs::read_to_string(scene).ok()?;
    let numbers = |words: &[&str]| words.iter().filter_map(|word| word.parse().ok()).collect::<Vec<f32>>();
    let mut thing = None;
    let mut velocity = [0.0; 3];
    for words in text.lines().map(|line| line.split_whitespace().collect::<Vec<_>>()) {
        match words[..] {
            ["body", name, "dynamic", ref rest @ ..] => {
                let [x, y, z, .., mass, drag, angular_drag, constraints] = numbers(rest)[..] else { return None };
                let constraints = constraints as u8;
                let (gravity, kinematic, is_smoothed, file_order) = (true, false, false, 0);
                let body = Body { file_order, mass, drag, angular_drag, gravity, kinematic, is_smoothed, constraints };
                thing = Some(Node {
                    name: name.into(),
                    parent: None,
                    active: true,
                    layer: 0,
                    position: [x, y, z],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0; 3],
                    parts: vec![Part::Body(body)],
                });
            }
            ["box", _, _, ref rest @ ..] => {
                let [cx, cy, cz, x, y, z] = numbers(rest)[..] else { return None };
                let shape = Shape::Box { center: [cx, cy, cz], size: [x, y, z] };
                let (trigger, enabled, hazard, file_order) = (false, true, None, 0);
                let collider = Collider { file_order, shape, trigger, enabled, surface: Surface::default(), hazard };
                thing.as_mut()?.parts.push(Part::Collider(collider));
            }
            ["velocity", _, ref rest @ ..] => velocity.copy_from_slice(&numbers(rest)[..3]),
            _ => {}
        }
    }
    Some((Tree { name: "Thrown in".into(), nodes: vec![thing?] }, velocity))
}

struct Compared {
    now: HashMap<usize, State>,
    moving: BTreeSet<String>,
    wrong: BTreeMap<String, String>,
    alike: Option<usize>,
}

struct Outcome {
    alike: usize,
    steps: usize,
    details: String,
}

impl Compared {
    fn note(&mut self, name: String, step: usize, got: &State, wanted: &State) {
        let are_off = got[0] == 0 && wanted[0] == 0;
        if let Some(at) = (0..11).find(|at| !are_off && got[*at] != wanted[*at]) {
            self.alike.get_or_insert(step);
            self.wrong.entry(name).or_insert_with(|| {
                let [got, wanted] = [got[at], wanted[at]].map(f32::from_bits);
                format!("step {step} {} {got:e} for {wanted:e}", FIELDS[at])
            });
        }
    }
}

struct ThrownIn {
    things: Vec<(Thing, usize)>,
    left: HashMap<String, Vec<usize>>,
}

impl ThrownIn {
    fn of(Recording { objects, there_from_the_start, .. }: &Recording) -> Self {
        let mut left: HashMap<String, Vec<usize>> = HashMap::new();
        for (object, (above, name)) in objects.iter().enumerate().skip(*there_from_the_start).rev() {
            if above.is_none() {
                left.entry(name.clone()).or_default().push(object);
            }
        }
        Self { things: vec![], left }
    }

    fn meet(&mut self, thing: Thing, name: &str) {
        let copy = format!("{}(Clone)", name.replace(' ', "_"));
        self.things.extend(self.left.get_mut(&copy).and_then(Vec::pop).map(|object| (thing, object)));
    }
}

fn place_of(thing: Thing, brawl: &Brawl, stage: &Stage) -> Option<Transform> {
    match thing {
        Thing::Level(level) => Some(brawl.levels.get(&level)?.place_of(0)),
        Thing::Device(device) => {
            let device = brawl.devices.get(&device)?;
            Some(device.place(brawl.device_tree(device.source)?, 0, &stage.scene))
        }
        Thing::Loose(body) => brawl.loose.contains_key(&body).then(|| stage.scene.bodies[body].pose()),
    }
}

fn compare(map: &GameMap, files: &GameFiles, recorded: &Recording, scene: &Path) -> Outcome {
    let mut stage = Stage::new(&files.pack.physics);
    let mut brawl = Brawl::new(files.anatomy.clone());
    brawl.is_fight_on = false;
    let objects = matched(&map.tree.nodes, recorded);
    let level = Level::new(&mut stage, &map.tree, luck(map, &objects, recorded));
    brawl.levels.insert(MAP, level);
    if let Some((tree, [x, y, z])) = thrown_in(scene) {
        for body in stage.add(&tree, None).into_iter().flatten() {
            stage.scene.bodies[body].velocity = vec3(x, y, z);
        }
    }
    let mut found = Compared { now: HashMap::new(), moving: BTreeSet::new(), wrong: BTreeMap::new(), alike: None };
    let mut thrown_in = ThrownIn::of(recorded);
    let mut gone = BTreeSet::new();
    for (index, step) in recorded.steps.iter().enumerate() {
        if index > 0 {
            play(&mut brawl, &mut stage, step, objects[0]);
        }
        for news in brawl.news.drain(..) {
            match news {
                News::Happened { level: MAP, what: Happening::Gone { node } } => {
                    gone.insert(node);
                }
                News::Spawned { thing, spawnable, .. } => {
                    thrown_in.meet(thing, &files.anatomy.makes.spawnables[spawnable].name);
                }
                News::Happened { .. } => {}
            }
        }
        let nodes = &brawl.levels[&MAP].tree.nodes;
        for (node, object) in objects.iter().enumerate().filter_map(|(node, object)| Some((node, (*object)?))) {
            if nodes[node].parts.iter().any(|part| matches!(part, Part::PlacedByTheCamera)) {
                continue;
            }
            let name = || format!("{} ({node})", map.tree.nodes[node].name);
            if let Some(change) = step.changes.get(&object)
                && found.now.insert(object, *change).is_some()
            {
                found.moving.insert(name());
            }
            let Some(wanted) = found.now.get(&object).copied() else { continue };
            let mut above = std::iter::successors(Some(node), |node| nodes[*node].parent.map(|parent| parent as usize));
            let got = if above.any(|node| gone.contains(&node)) { State::default() } else { state(&nodes[node]) };
            found.note(name(), index, &got, &wanted);
        }
        for (thing, object) in &thrown_in.things {
            found.now.extend(step.changes.get(object).map(|change| (*object, *change)));
            let Some(mut wanted) = found.now.get(object).copied() else { continue };
            let name = format!("{} ({object})", recorded.objects[*object].1);
            found.moving.insert(name.clone());
            wanted[8..].fill(0);
            let got = place_of(*thing, &brawl, &stage).map_or(State::default(), |place| {
                let Quat { x, y, z, w } = place.rotation;
                let mut got = [1; 11];
                got[1..4].copy_from_slice(&place.position.to_array().map(bits));
                got[4..8].copy_from_slice(&[x, y, z, w].map(bits));
                got[8..].fill(0);
                got
            });
            found.note(name, index, &got, &wanted);
        }
    }
    let left_out = objects.iter().filter(|object| object.is_none()).count();
    let wrong: Vec<String> = found.wrong.iter().map(|(name, wrong)| format!("\n      {name} {wrong}")).collect();
    let details = format!("{} move, {} wrong, {left_out} not found{}", found.moving.len(), wrong.len(), wrong.concat());
    let steps = recorded.steps.len();
    let alike = if left_out == 0 { found.alike.unwrap_or(steps) } else { 0 };
    Outcome { alike, steps, details }
}

fn play(brawl: &mut Brawl, stage: &mut Stage, step: &Step, root: Option<usize>) {
    for (at, sight) in step.seen.iter().enumerate() {
        match sight {
            Sight::Frame(Frame { seconds, unscaled_seconds }) => {
                let cues = step.seen[at + 1..].iter().map_while(|sight| match sight {
                    Sight::Map(cue) => Some(*cue),
                    _ => None,
                });
                brawl.levels.entry(MAP).and_modify(|map| map.cues.extend(cues));
                brawl.every_frame(stage, Moment { seconds: *seconds, real_seconds: *unscaled_seconds });
            }
            Sight::Map(_) => {}
            Sight::Fight => brawl.is_fight_on = true,
        }
    }
    let place = root.and_then(|root| step.changes.get(&root));
    let place = place.map(|root| vec3(f32::from_bits(root[1]), f32::from_bits(root[2]), f32::from_bits(root[3])));
    brawl.levels.entry(MAP).and_modify(|map| map.slides_to = place);
    brawl.step(stage);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let with_details = arguments.iter().any(|word| word == "--details");
    let arguments: Vec<String> = arguments.into_iter().filter(|word| word != "--details").collect();
    let [data, recordings, only @ ..] = &arguments[..] else {
        return Err("compare_objects GAME_DATA RECORDINGS [--details] [MAP...]".into());
    };
    let game = GameFiles::read(data.as_ref())?;
    let mut scripts: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(recordings)?.map(|entry| Ok(entry?.path())).collect::<Result<_, std::io::Error>>()?;
    files.sort();
    for file in files.iter().filter(|file| file.extension().is_some_and(|extension| extension == "steps")) {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let is_it = |map: &&GameMap| map.name.to_lowercase() == name.split('-').next().unwrap_or_default();
        let Some(map) = game.pack.maps.iter().find(is_it) else { continue };
        if only.is_empty() || only.contains(&map.name) {
            let Outcome { alike, steps, details } =
                compare(map, &game, &recording(file)?, &file.with_extension("scene"));
            println!("maps/{name} {alike} {steps}");
            if with_details {
                println!("    {details}");
            }
            let own = sf_maps::scripts_of_level(data.as_ref(), map.scene)?;
            for script in own.into_iter().flat_map(|(_, scripts)| scripts).collect::<BTreeSet<_>>() {
                let [exact, all] = scripts.entry(script).or_default();
                (*exact, *all) = (*exact + usize::from(alike == steps), *all + 1);
            }
        }
    }
    for (script, [exact, all]) in scripts.into_iter().filter(|_| only.is_empty()) {
        println!("scripts/{script} {exact} {all}");
    }
    Ok(())
}

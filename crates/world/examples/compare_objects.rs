use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};

use sf_characters::{Brawl, MAP, Moment, News, Thing};
use sf_maps::{AnimationType, Body, Collider, GameMap, Node, Part, Shape, Surface, Tree, evaluate};
use sf_physics::Settings;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::stored_rotation;
use sf_stage::{Cue, Frame, Happening, Level, Luck, Stage};
use sf_world::GameFiles;

/// The engine frees their places only in the next step, so the bodies of the recorder come behind them.
const BODIES_OF_THE_MENU: usize = 5;
const FIELDS: [&str; 11] = ["on", "px", "py", "pz", "qx", "qy", "qz", "qw", "sx", "sy", "sz"];

type State = [u32; 11];

#[derive(Clone, Copy)]
enum Sight {
    Frame(Frame, Option<f32>),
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
    fillers: usize,
    steps: Vec<Step>,
    drawn: HashMap<(usize, String), f32>,
    first_speeds: HashMap<usize, FirstSpeed>,
    snakes: HashMap<usize, [f32; 3]>,
}

#[derive(Clone, Copy)]
struct FirstSpeed {
    up: f32,
    around_x: f32,
}

fn recording(path: &Path) -> Result<Recording, Box<dyn std::error::Error>> {
    let mut found = Recording::default();
    let mut told_share = 0.0;
    let mut bodies: HashMap<String, usize> = HashMap::new();
    let number = |word: &str| Ok::<f32, std::num::ParseIntError>(f32::from_bits(u32::from_str_radix(word, 16)?));
    for line in std::fs::read_to_string(path)?.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let sight = match words[..] {
            ["settings", .., "fillers", count] => {
                found.fillers = count.parse()?;
                continue;
            }
            ["frame", scaled, unscaled, share, ref time @ ..] => {
                let time = time.first().map(|time| number(time)).transpose()?;
                told_share = number(share)?;
                Some(Sight::Frame(Frame { unscaled_seconds: number(unscaled)?, ..Frame::of(number(scaled)?) }, time))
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
                bodies.insert(name.into(), found.objects.len());
                found.objects.push((above.parse().ok(), own_name.map_or(name, |(_, rest)| rest).to_owned()));
            }
            [name, _, _, _, _, _, _, _, _, up, _, around_x, _, _, _] if bodies.contains_key(name) => {
                let speed = FirstSpeed { up: number(up)?, around_x: number(around_x)? };
                if speed.up != 0.0 {
                    found.first_speeds.entry(bodies[name]).or_insert(speed);
                }
            }
            ["drawn", object, script, value] => {
                found.drawn.insert((object.parse()?, script.into()), f32::from_bits(u32::from_str_radix(value, 16)?));
            }
            ["snake", object, offset, speed, pace] => {
                found.snakes.insert(object.parse()?, [number(offset)?, number(speed)?, number(pace)?]);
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

fn draws_of_a_fall(FirstSpeed { up, around_x }: FirstSpeed, body: &Body, settings: &Settings) -> Vec<f32> {
    let speed_after_a_step =
        |lift: f32| (lift + settings.gravity.y * settings.step_seconds) * (1.0 - body.drag * settings.step_seconds);
    let about = up - settings.gravity.y * settings.step_seconds;
    let near = (-4..=4).map(|away| f32::from_bits(about.to_bits().wrapping_add_signed(away)));
    let lift = near.into_iter().find(|lift| bits(speed_after_a_step(*lift)) == bits(up)).unwrap_or(about);
    vec![lift, around_x.round() + 0.5]
}

fn luck(
    map: &GameMap,
    objects: &[Option<usize>],
    recorded: &Recording,
    of_spawners: HashMap<usize, Vec<f32>>,
    settings: &Settings,
) -> Luck {
    let drawn = |node: usize, script: &str| recorded.drawn.get(&(objects[node]?, script.to_owned())).copied();
    let (mut left, mut shares): (HashMap<usize, Vec<f32>>, HashMap<usize, Vec<f32>>) = Default::default();
    let row = row_of_draws(map.scene);
    for (node, own) in map.tree.nodes.iter().enumerate() {
        for part in &own.parts {
            if let (Part::CodeAnimation(motion), Some(duration)) = (part, drawn(node, "CodeAnimation")) {
                let stretch = drawn(node, "RandomValue");
                left.entry(node).or_default().push(duration - motion.duration * stretch.unwrap_or(1.0));
                left.entry(node).or_default().extend(stretch);
            }
            if let (Part::RandomVariation { scale, .. }, Some(object)) = (part, objects[node]) {
                shares.insert(node, draws_of_a_variation(&row, *scale, own, &recorded.steps[0].changes[&object]));
            }
            if let (Part::Body(body), Some(object)) = (part, objects[node])
                && own.parts.iter().any(|part| matches!(part, Part::FallingRock))
                && let Some(speed) = recorded.first_speeds.get(&object)
            {
                left.entry(node).or_default().splice(0..0, draws_of_a_fall(*speed, body, settings));
            }
            if let Part::RandomObjects { nodes } = part {
                let is_on =
                    |node: u32| objects[node as usize].is_some_and(|object| recorded.steps[0].changes[&object][0] == 1);
                let chosen = (0..nodes.len()).filter(|place| is_on(nodes[*place])).map(|place| place as f32 + 0.5);
                left.insert(node, chosen.cycle().take(3).collect());
            }
        }
    }
    left.extend(of_spawners);
    Luck::of(move |node, limits| match shares.get_mut(&node).and_then(Vec::pop) {
        Some(share) => between(limits, share),
        None => left.get_mut(&node).and_then(Vec::pop).unwrap_or(limits[1]),
    })
}

struct Clock {
    step: usize,
    seconds: f32,
    is_fight_on: bool,
    is_map_on: bool,
}

struct Appearance {
    object: usize,
    step: usize,
    name: String,
    at: Vec3,
}

/// The recording doesn't tell what the spawners drew, but it shows in which frame and where their things appear.
struct Appearances {
    clock: Vec<Clock>,
    things: Vec<Appearance>,
}

struct Spot {
    node: usize,
    name: String,
    at: Vec3,
    spread: [f32; 3],
}

impl Spot {
    fn is_away_by(&self, at: Vec3) -> f32 {
        let [x, y, z] = (at - self.at).to_array();
        let [dx, dy, dz] = self.spread;
        vec3((x.abs() - dx).max(0.0), (y.abs() - dy).max(0.0), (z.abs() - dz).max(0.0)).magnitude()
    }
}

#[derive(Default)]
struct Draws {
    of_spawners: HashMap<usize, Vec<f32>>,
    of_things: VecDeque<Luck>,
}

fn place_in([_, x, y, z, ..]: &State) -> Vec3 {
    vec3(f32::from_bits(*x), f32::from_bits(*y), f32::from_bits(*z))
}

impl Appearances {
    fn of(recorded: &Recording) -> Self {
        let mut clock = Vec::new();
        let (mut is_fight_on, mut is_map_on) = (false, true);
        for (step, own) in recorded.steps.iter().enumerate() {
            for sight in &own.seen {
                match sight {
                    Sight::Frame(Frame { seconds, .. }, _) => {
                        clock.push(Clock { step, seconds: *seconds, is_fight_on, is_map_on });
                    }
                    Sight::Fight => is_fight_on = true,
                    Sight::Map(Cue::Hide { .. }) => is_map_on = false,
                    Sight::Map(Cue::SlideIn) => is_map_on = true,
                    Sight::Map(_) => {}
                }
            }
        }
        let new = recorded.objects.iter().enumerate().skip(recorded.there_from_the_start);
        let things = new.filter(|(_, (above, _))| above.is_none()).filter_map(|(object, (_, name))| {
            let step = recorded.steps.iter().position(|step| step.changes.contains_key(&object))?;
            let at = place_in(&recorded.steps[step].changes[&object]);
            Some(Appearance { object, step, name: name.clone(), at })
        });
        Self { things: things.collect(), clock }
    }

    fn waits(&self, starts_after: f32, every: f32, needs_the_fight: bool, own: &[&Appearance]) -> Vec<f32> {
        let mut before = starts_after;
        let goes_on = |own: &&Clock| own.is_map_on && (own.is_fight_on || !needs_the_fight);
        let has_waited = |own: &&Clock| {
            before -= own.seconds;
            before <= 0.0
        };
        let counted: Vec<&Clock> = self.clock.iter().filter(goes_on).filter(has_waited).collect();
        let mut from = 0;
        let waits = own.iter().map(|thing| {
            let to = counted.iter().position(|own| own.step == thing.step).unwrap_or(from);
            let passed: f32 = counted[from.min(to)..=to].iter().map(|own| own.seconds).sum();
            from = to + 1;
            passed - counted[to].seconds / 2.0 - every
        });
        waits.collect()
    }
}

fn spots_of(files: &GameFiles, map: &GameMap, recorded: &Recording) -> Vec<Spot> {
    let level = Level::new(&mut Stage::new(&files.pack.physics), &map.tree, Luck::of(|_, [least, _]| least));
    let root = recorded.steps.iter().rev().find_map(|step| step.changes.get(&0)).map_or(Vec3::ZERO, place_in);
    let place = |node: usize| level.place_of(node).position - level.place_of(0).position + root;
    let copy = |spawnable: u16| {
        let made = &files.anatomy.makes.spawnables[usize::from(spawnable)];
        format!("{}(Clone)", made.name.replace(' ', "_"))
    };
    let mut found = Vec::new();
    for (node, part) in
        map.tree.nodes.iter().enumerate().flat_map(|(node, own)| own.parts.iter().map(move |part| (node, part)))
    {
        found.extend(match part {
            Part::ObjectSpawner { spawnable, .. } => {
                Some(Spot { node, name: copy(*spawnable), at: place(node), spread: [0.0; 3] })
            }
            Part::AreaSpawner(own) => {
                let at = if own.at_node { place(node) } else { Vec3::from_array(own.center) };
                Some(Spot { node, name: copy(own.spawnable), at, spread: own.spread })
            }
            _ => None,
        });
    }
    found
}

fn draws_of(files: &GameFiles, map: &GameMap, recorded: &Recording) -> Draws {
    const LONGEST: f32 = 0.0;
    let (seen, spots, row) = (Appearances::of(recorded), spots_of(files, map, recorded), row_of_draws(map.scene));
    let maker = |thing: &Appearance| {
        let alike = spots.iter().filter(|spot| spot.name == thing.name);
        alike.min_by(|one, other| one.is_away_by(thing.at).total_cmp(&other.is_away_by(thing.at))).map(|spot| spot.node)
    };
    let mut sizes = BTreeMap::new();
    let mut found = Draws::default();
    for spot in &spots {
        let own: Vec<&Appearance> = seen.things.iter().filter(|thing| maker(thing) == Some(spot.node)).collect();
        let mut draws = Vec::new();
        for part in &map.tree.nodes[spot.node].parts {
            match part {
                Part::ObjectSpawner { start_delay, rate, .. } => draws = seen.waits(*start_delay, *rate, false, &own),
                Part::AreaSpawner(area) => {
                    const WARM_UP_SECONDS: f32 = 1.5;
                    let waits = seen.waits(WARM_UP_SECONDS, area.cooldown, !area.always, &own);
                    let mut first = 0;
                    for (index, thing) in own.iter().enumerate() {
                        first = where_it_fits(&row, first, spot, thing.at);
                        let spread =
                            [0, 1, 2].map(|axis| between([-spot.spread[axis], spot.spread[axis]], row[first + axis]));
                        draws.push(waits.get(index + 1).copied().unwrap_or(f32::MAX));
                        draws.extend(spread);
                        sizes.insert(thing.object, row[first + 3]);
                    }
                }
                _ => {}
            }
        }
        found.of_spawners.insert(spot.node, draws.into_iter().rev().collect());
    }
    for thing in seen.things.iter().filter(|thing| maker(thing).is_some()) {
        let is_it = |tree: &&Tree| format!("{}(Clone)", tree.name.replace(' ', "_")) == thing.name;
        let nodes = files.anatomy.makes.spawnables.iter().find(is_it).map_or(&[][..], |tree| &tree.nodes);
        if let Some(stats) = recorded.snakes.get(&thing.object) {
            found.of_things.push_back(luck_of_a_snake(nodes, *stats));
            continue;
        }
        let mut shares: HashMap<usize, Vec<f32>> =
            sizes.get(&thing.object).map(|size| (0, vec![*size])).into_iter().collect();
        for (node, object) in matched_below(nodes, recorded, thing.object) {
            for part in &nodes[node].parts {
                let shown = &recorded.steps[thing.step].changes[&object];
                match part {
                    Part::RandomVariation { scale, .. } => {
                        shares.insert(node, draws_of_a_variation(&row, *scale, &nodes[node], shown));
                    }
                    Part::CodeAnimation(_) => shares.entry(node).or_default().insert(0, LONGEST),
                    Part::RandomValue { min, max } => {
                        let sizes = first_sizes(recorded, object);
                        let stretch = draw_of_a_stretch(&row, [*min, *max], &nodes[node], &sizes);
                        shares.entry(node).or_default().insert(0, stretch.unwrap_or(LONGEST));
                    }
                    _ => {}
                }
            }
        }
        found.of_things.push_back(Luck::of(move |node, limits| {
            shares.get_mut(&node).and_then(Vec::pop).map_or(limits[1], |share| between(limits, share))
        }));
    }
    found
}

fn luck_of_a_snake(nodes: &[Node], [offset, speed, pace]: [f32; 3]) -> Luck {
    const FARTHEST: i32 = 8;
    let own = nodes.iter().flat_map(|node| &node.parts).find_map(|part| match part {
        Part::Snake(snake) => Some(snake.speed),
        _ => None,
    });
    let own = own.unwrap_or(speed);
    let near = |away: i32| f32::from_bits((speed / own).to_bits().wrapping_add_signed(away));
    let share =
        (-FARTHEST..=FARTHEST).map(near).find(|share| (own * share).to_bits() == speed.to_bits()).unwrap_or(1.0);
    let mut left = vec![pace, share, offset];
    Luck::of(move |_, [least, _]| left.pop().unwrap_or(least))
}

fn draws_of_a_variation(row: &[f32], scale: f32, own: &Node, seen: &State) -> Vec<f32> {
    const DRAWS: usize = 4;
    let grown = f32::from_bits(seen[8]) / own.scale[0];
    let away = |first: &usize| (between([1.0 - scale, 1.0 + scale], row[*first]) - grown).abs();
    let first = (0..row.len() - DRAWS).min_by(|one, other| away(one).total_cmp(&away(other))).unwrap_or_default();
    row[first..first + DRAWS].iter().rev().copied().collect()
}

fn first_sizes(recorded: &Recording, object: usize) -> Vec<f32> {
    const ENOUGH: usize = 6;
    let sizes = recorded.steps.iter().filter_map(|step| Some(f32::from_bits(step.changes.get(&object)?[8])));
    let sizes: Vec<f32> = sizes.collect();
    let still = sizes.iter().take_while(|size| size.to_bits() == sizes[0].to_bits()).count();
    sizes.into_iter().skip(still).take(ENOUGH).collect()
}

/// An animation that something starts moves twice in its first frame, once with the time of the step.
fn draw_of_a_stretch(row: &[f32], range: [f32; 2], own: &Node, sizes: &[f32]) -> Option<f32> {
    const STEP_SECONDS: f32 = 0.01666;
    const FRAME_SECONDS: f32 = 1.0 / 60.0;
    let motion = own.parts.iter().find_map(|part| match part {
        Part::CodeAnimation(motion) if motion.animates == AnimationType::Scale => Some(motion),
        _ => None,
    })?;
    let away = |share: &f32| {
        let duration = motion.duration * between(range, *share);
        let off = sizes.iter().enumerate().map(|(frame, size)| {
            let age = STEP_SECONDS + frame as f32 * FRAME_SECONDS;
            (evaluate(&motion.curve, age / duration) * motion.multiplier * own.scale[0] - size).abs()
        });
        off.sum::<f32>()
    };
    row.iter().copied().min_by(|one, other| away(one).total_cmp(&away(other)))
}

fn matched_below(nodes: &[Node], recorded: &Recording, top: usize) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        let above =
            node.parent.map(|parent| found.iter().find(|(own, _)| *own == parent as usize).map(|(_, object)| *object));
        let object = match above {
            None => Some(top),
            Some(above) => recorded.objects.iter().enumerate().position(|(object, (own_above, name))| {
                above.is_some()
                    && *own_above == above
                    && *name == node.name.replace(' ', "_")
                    && !found.iter().any(|(_, used)| *used == object)
            }),
        };
        found.extend(object.map(|object| (index, object)));
    }
    found
}

/// A thing falls a little before it is seen for the first time, so how far it is aside counts most.
fn where_it_fits(row: &[f32], after: usize, spot: &Spot, at: Vec3) -> usize {
    const FARTHEST: usize = 200;
    const WEIGHT_ASIDE: f32 = 1000.0;
    let away = |first: &usize| {
        let [_, y, z] = [0, 1, 2].map(|axis| between([-spot.spread[axis], spot.spread[axis]], row[first + axis]));
        (y - (at - spot.at).y).abs() + (z - (at - spot.at).z).abs() * WEIGHT_ASIDE
    };
    (after..after + FARTHEST).min_by(|one, other| away(one).total_cmp(&away(other))).unwrap_or(after)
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
                let body = Body {
                    file_order,
                    mass,
                    drag,
                    angular_drag,
                    gravity,
                    kinematic,
                    is_smoothed,
                    collides_continuously: false,
                    constraints,
                };
                thing = Some(Node {
                    name: name.into(),
                    parent: None,
                    active: true,
                    layer: 0,
                    position: [x, y, z],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0; 3],
                    parts: vec![Part::Body(body)],
                    file_orders: vec![],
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
    parts: Vec<(u64, usize, usize)>,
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
        Self { things: vec![], parts: vec![], left }
    }

    fn meet(&mut self, thing: Thing, tree: &Tree, recorded: &Recording) {
        let copy = format!("{}(Clone)", tree.name.replace(' ', "_"));
        let Some(object) = self.left.get_mut(&copy).and_then(Vec::pop) else { return };
        self.things.push((thing, object));
        if let Thing::Device(device) = thing {
            let below = matched_below(&tree.nodes, recorded, object).into_iter().skip(1);
            self.parts.extend(below.map(|(node, object)| (device, node, object)));
        }
    }
}

fn place_of(thing: Thing, brawl: &Brawl, stage: &Stage) -> Option<Transform> {
    match thing {
        Thing::Level(level) => Some(brawl.levels.get(&level)?.place_of(0)),
        Thing::Device(device) => Some(brawl.devices.get(&device)?.root()),
        Thing::Loose(body) => brawl.loose.contains_key(&body).then(|| {
            let Transform { position, rotation } = stage.scene.bodies[body].pose();
            Transform { position, rotation: stored_rotation(rotation) }
        }),
    }
}

/// The recorder keeps a held body of its own in the scene, and the engine numbers it like any other.
fn what_the_recorder_adds() -> Tree {
    let (mass, drag, angular_drag) = (1.0, 0.0, 0.05);
    let (gravity, kinematic, is_smoothed, constraints, file_order) = (true, true, false, 0, 0);
    let body = Body {
        file_order,
        mass,
        drag,
        angular_drag,
        gravity,
        kinematic,
        is_smoothed,
        collides_continuously: false,
        constraints,
    };
    let (position, rotation, scale) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    let parts = vec![Part::Body(body)];
    let node = Node {
        name: "stand-ins".into(),
        parent: None,
        active: true,
        layer: 0,
        position,
        rotation,
        scale,
        parts,
        file_orders: vec![],
    };
    Tree { name: "stand-ins".into(), nodes: vec![node] }
}

fn compare(map: &GameMap, files: &GameFiles, recorded: &Recording, scene: &Path) -> Outcome {
    let mut stage = Stage::new(&files.pack.physics);
    let mut brawl = Brawl::new(files.anatomy.clone());
    brawl.is_fight_on = false;
    let objects = matched(&map.tree.nodes, recorded);
    stage.scene.count_bodies_elsewhere_behind(BODIES_OF_THE_MENU, recorded.fillers);
    stage.add(&what_the_recorder_adds(), None);
    let Draws { of_spawners, of_things } = draws_of(files, map, recorded);
    brawl.lucks = of_things;
    let luck = luck(map, &objects, recorded, of_spawners, &stage.scene.settings);
    let mut level = Level::new(&mut stage, &map.tree, luck);
    level.update(&mut stage, Frame::of(0.0));
    brawl.levels.insert(MAP, level);
    if let Some((tree, [x, y, z])) = thrown_in(scene) {
        for body in stage.add(&tree, None).into_iter().flatten() {
            stage.scene.bodies[body].velocity = vec3(x, y, z);
        }
    }
    brawl.levels.entry(MAP).and_modify(|map| map.is_in_the_menu = true);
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
                    thrown_in.meet(thing, &files.anatomy.makes.spawnables[spawnable], recorded);
                }
                News::AsksForASpawn { .. }
                | News::Happened { .. }
                | News::OfADevice { .. }
                | News::OfAShot { .. }
                | News::BossWeaponIsGone { .. } => {}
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
            let size = match thing {
                Thing::Level(level) => brawl.levels.get(level).map(|level| level.tree.nodes[0].scale),
                _ => None,
            };
            if size.is_none() {
                wanted[8..].fill(0);
            }
            let got = place_of(*thing, &brawl, &stage).map_or(State::default(), |place| {
                let ([x, y, z], Quat { x: qx, y: qy, z: qz, w: qw }) = (place.position.to_array(), place.rotation);
                let [sx, sy, sz] = size.unwrap_or_default();
                let mut got = [1; 11];
                got[1..].copy_from_slice(&[x, y, z, qx, qy, qz, qw, sx, sy, sz].map(bits));
                got
            });
            found.note(name, index, &got, &wanted);
        }
        for (device, node, object) in &thrown_in.parts {
            found.now.extend(step.changes.get(object).map(|change| (*object, *change)));
            let Some(wanted) = found.now.get(object).copied() else { continue };
            let Some(device) = brawl.devices.get(device) else { continue };
            let got = state(&device.level.tree.nodes[*node]);
            found.note(format!("{} ({object})", recorded.objects[*object].1), index, &got, &wanted);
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
            Sight::Frame(Frame { seconds, unscaled_seconds, .. }, time) => {
                if let Some(time) = time {
                    brawl.clock = f64::from(*time) - f64::from(*seconds);
                }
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

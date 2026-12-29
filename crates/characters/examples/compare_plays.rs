use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sf_characters::{
    Anatomy, Brawl, BulletState, Damage, Fighter, HealthHandler, Input, Limb, Moment, SetMovementAbility,
};
use sf_maps::draw::{Art, ShakingCamera};
use sf_maps::{Collider, Node, Part, PhysicsSettings, Shape, Surface, Tree};
use sf_physics::Sleep;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_stage::Stage;

const SHAPES_OF_THE_RECORDER: usize = 400;
const NUMBERS: usize = 13;
const NEGATIVE_ZERO: u32 = 0x8000_0000;
const CAMERA: &str = "ScreenShakeBase/ScreenShakeBase";
const MENU_AND_MODS: [&str; 2] = ["GameManagement/", "BepInEx_Manager/"];
const WHERE_PLAYERS_ARE_MADE: Vec3 = vec3(0.0, 8.0, 0.0);

#[derive(Default)]
struct Play {
    grounds: Tree,
    players: Vec<Vec3>,
    acts: Vec<(u32, usize, Vec<String>)>,
}

#[derive(Default)]
struct Step {
    bodies: BTreeMap<(usize, String), [f32; NUMBERS]>,
    frames: Vec<(Moment, Option<f32>)>,
    things: Vec<(String, [f32; NUMBERS])>,
    bullets: Vec<[u32; 5]>,
    fighters: Vec<Vec<f32>>,
}

struct Outcome {
    steps: usize,
    alike: usize,
    off: Vec<usize>,
    furthest: f32,
    first: String,
}

fn number(word: &str) -> f32 {
    word.parse().unwrap_or(f32::NAN)
}

fn bits(word: &str) -> f32 {
    u32::from_str_radix(word, 16).map_or(f32::NAN, f32::from_bits)
}

fn play(path: &Path) -> std::io::Result<Play> {
    let mut found = Play { grounds: Tree { name: "Grounds".into(), nodes: vec![] }, ..Play::default() };
    for line in std::fs::read_to_string(path)?.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["ground", ref place @ ..] => {
                let place: Vec<f32> = place.iter().map(|word| number(word)).collect();
                found.grounds.nodes.push(ground(&place));
            }
            ["player", _] => found.players.push(vec3(0.0, 8.0, 0.0)),
            ["player", _, y, z] => found.players.push(vec3(0.0, number(y), number(z))),
            ["at", frame, player, ref act @ ..] => {
                let act = act.iter().map(ToString::to_string).collect();
                found.acts.push((frame.parse().unwrap_or(0), player.parse().unwrap_or(0), act));
            }
            _ => {}
        }
    }
    Ok(found)
}

fn ground(place: &[f32]) -> Node {
    let collider = Collider {
        file_order: 0,
        shape: Shape::Box { center: [0.0; 3], size: [1.0; 3] },
        trigger: false,
        enabled: true,
        surface: Surface::default(),
        hazard: None,
    };
    Node {
        name: "ground".into(),
        parent: None,
        active: true,
        layer: 0,
        position: [place[0], place[1], place[2]],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [place[3], place[4], place[5]],
        parts: vec![Part::Collider(collider)],
        file_orders: vec![],
    }
}

fn recording(path: &Path) -> std::io::Result<Vec<Step>> {
    let mut steps: Vec<Step> = Vec::new();
    let mut player = 0;
    for line in std::fs::read_to_string(path)?.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(step) = steps.last_mut().filter(|_| words[0] != "step") else {
            if words[0] == "step" {
                steps.push(Step::default());
            }
            continue;
        };
        match words[..] {
            ["info", index, is_grounded, left_side_forward, pace_state, ref numbers @ ..] => {
                player = index.parse().unwrap_or(0);
                let states = [is_grounded, left_side_forward, pace_state].map(number).into_iter();
                step.fighters.push(states.chain(numbers.iter().map(|word| bits(word))).collect());
            }
            ["fight", _, health, is_blocking, since_block_start, block_force, weapon, ref numbers @ ..] => {
                let states =
                    [bits(health), number(is_blocking), bits(since_block_start), bits(block_force), number(weapon)];
                let own = step.fighters.last_mut().into_iter();
                own.for_each(|own| own.extend(states.into_iter().chain(numbers.iter().map(|word| bits(word)))));
            }
            ["frame", _, seconds, ref real @ ..] => {
                let seconds = bits(seconds);
                let real_seconds = real.first().map_or(seconds, |real| bits(real));
                step.frames.push((Moment { seconds, real_seconds }, real.get(1).map(|clock| bits(clock))));
            }
            ["shot", _, x, y, z, _, up, across, ..] => {
                step.bullets.push([x, y, z, up, across].map(|word| u32::from_str_radix(word, 16).unwrap_or(0)));
            }
            ["blast", ..] | [] => {}
            ["thing", name, root, ref numbers @ ..] => {
                let state: Vec<f32> = numbers.iter().map(|word| bits(word)).collect();
                if let Ok(state) = state.try_into() {
                    step.things.push((format!("{root}/{name}"), state));
                }
            }
            [name, ref numbers @ ..] => {
                let state: Vec<f32> = numbers.iter().take(NUMBERS).map(|word| bits(word)).collect();
                if let Ok(state) = state.try_into() {
                    step.bodies.insert((player, name.into()), state);
                }
            }
        }
    }
    Ok(steps)
}

fn act(input: &mut Input, words: &[String]) {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["move", x, y] => input.movement = [number(x), number(y)],
        ["aim", x, y] => input.aim = [number(x), number(y)],
        ["press", "jump"] => input.jump_pressed = true,
        ["press", "punch"] => (input.punch_pressed, input.punch_held) = (true, true),
        ["release", "punch"] => input.punch_held = false,
        ["press", "throw"] => input.throw_pressed = true,
        [way, "block"] => input.block_held = way == "press",
        _ => {}
    }
}

fn held_body(fighter: &Fighter, index: usize) -> Option<usize> {
    fighter.held.as_ref()?.bodies.get(index).copied()
}

fn act_on_a_player(brawl: &mut Brawl, stage: &mut Stage, player: usize, words: &[String]) {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    match words[..] {
        ["hurt", damage, ref by @ ..] => {
            let damager = by.first().and_then(|by| by.parse().ok());
            HealthHandler::take_damage(brawl, stage, player, Damage { damager, ..Damage::by_nobody(number(damage)) });
        }
        ["fly", ability] => {
            brawl.seats = brawl.fighters.len();
            SetMovementAbility::set_ability(brawl, player, number(ability) as usize);
        }
        _ => {}
    }
}

/// Whatever else the recorder does counts from the next frame.
fn take(brawl: &mut Brawl, play: &Play, frame: u32) {
    for (at, player, words) in &play.acts {
        if let [what, weapon] = &words[..]
            && *at == frame
            && what == "take"
        {
            brawl.fighters[*player].take(number(weapon) as usize);
        }
    }
}

fn state(stage: &Stage, body: usize) -> [f32; NUMBERS] {
    let body = &stage.scene.bodies[body];
    let Transform { position: p, rotation: q } = body.pose();
    let (v, s) = (body.velocity, body.spin);
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, v.x, v.y, v.z, s.x, s.y, s.z]
}

fn turned_like(mut now: [f32; NUMBERS], recorded: &[f32; NUMBERS]) -> [f32; NUMBERS] {
    let is_opposite = (3..7).map(|part| now[part] * recorded[part]).sum::<f32>() < 0.0;
    if is_opposite {
        now[3..7].iter_mut().for_each(|part| *part = -*part);
    }
    now
}

fn put(stage: &mut Stage, body: usize, now: &[f32; NUMBERS], recorded: &[f32; NUMBERS]) {
    let [x, y, z, qx, qy, qz, qw, vx, vy, vz, sx, sy, sz] = *recorded;
    let body = &mut stage.scene.bodies[body];
    if now[..7] != recorded[..7] {
        body.set_pose(&Transform { position: vec3(x, y, z), rotation: Quat { x: qx, y: qy, z: qz, w: qw } });
    }
    (body.velocity, body.spin) = (vec3(vx, vy, vz), vec3(sx, sy, sz));
}

fn named<'a>(bodies: impl Iterator<Item = (&'a str, usize)>, root: usize, name: &str) -> Option<usize> {
    let mut bodies = bodies.map(|(own, body)| (own.replace(' ', "_"), body)).collect::<Vec<_>>();
    let top = bodies.iter_mut().find(|(_, body)| *body == root)?;
    top.0 += "(Clone)";
    let above = top.0.clone();
    bodies.into_iter().find(|(own, _)| format!("{above}/{own}") == name).map(|(_, body)| body)
}

fn made_body(brawl: &Brawl, stage: &Stage, name: &str, recorded: &[f32; NUMBERS]) -> Option<usize> {
    let mut found = Vec::new();
    for device in brawl.devices.values() {
        let nodes = &brawl.device_tree(device.source)?.nodes;
        let root = format!("{}(Clone)", nodes[0].name.replace(' ', "_"));
        for (node, body) in nodes.iter().zip(device.bodies()) {
            let own = if node.parent.is_none() { root.clone() } else { node.name.replace(' ', "_") };
            found.extend(body.filter(|_| format!("{root}/{own}") == name));
        }
    }
    for loose in brawl.loose.values() {
        found.extend(named(loose.bodies(), loose.body, name));
    }
    for (body, empty) in &brawl.empties {
        found.extend(named(empty.bodies(), *body, name));
    }
    found.extend(brawl.camera.filter(|_| name == CAMERA).map(|camera| camera.ball));
    let away = |body: &usize| {
        let at = stage.scene.bodies[*body].pose().position;
        (at - vec3(recorded[0], recorded[1], recorded[2])).magnitude()
    };
    found.into_iter().min_by(|one, other| away(one).total_cmp(&away(other)))
}

fn bullet_astray(brawl: &Brawl, step: &Step) -> Option<String> {
    let here = brawl.volleys.iter().flat_map(|volley| &volley.bullets).filter(|own| own.state != BulletState::Gone);
    let mut here: Vec<[u32; 5]> = here
        .map(|own| [own.at.x, own.at.y, own.at.z, own.toward().y, own.toward().z].map(|part| (part + 0.0).to_bits()))
        .collect();
    let mut recorded = step.bullets.clone();
    recorded.iter_mut().flatten().filter(|part| **part == NEGATIVE_ZERO).for_each(|part| *part = 0);
    here.sort_unstable();
    recorded.sort_unstable();
    let show = |bullet: Option<&[u32; 5]>| format!("{:?}", bullet.map(|own| own.map(f32::from_bits)));
    (here != recorded).then(|| {
        let own = here.iter().find(|own| !recorded.contains(own));
        let other = recorded.iter().find(|other| !here.contains(other));
        format!("{} bullets for {}, {} for {}", here.len(), recorded.len(), show(own), show(other))
    })
}

fn state_of(fighter: &Fighter) -> [f32; 21] {
    let Fighter { info, health_handler, block_handler, fighting, aim, .. } = fighter;
    let whole = |is: bool| f32::from(u8::from(is));
    let (at, forward) = (aim.at(), aim.forward);
    [
        whole(info.is_grounded),
        whole(info.left_side_forward),
        info.pace_state as f32,
        info.since_grounded,
        info.since_fallen,
        info.since_jumped,
        info.shortest_distance_from_head_to_ground,
        fighter.standing.gravity,
        health_handler.health,
        whole(block_handler.is_blocking),
        block_handler.since_block_start,
        block_handler.block_force,
        fighter.held.as_ref().map_or(0.0, |held| held.weapon as f32 + 1.0),
        fighting.counter,
        fighting.since_punch,
        at.x,
        at.y,
        at.z,
        forward.x,
        forward.y,
        forward.z,
    ]
}

const STATES: [&str; 21] = [
    "isGrounded",
    "leftSideForward",
    "paceState",
    "sinceGrounded",
    "sinceFallen",
    "sinceJumped",
    "shortestDistanceFromHeadToGround",
    "gravity",
    "health",
    "isBlocking",
    "sinceBlockStart",
    "blockForce",
    "weapon",
    "counter",
    "sincePunch",
    "aim x",
    "aim y",
    "aim z",
    "forward x",
    "forward y",
    "forward z",
];

/// An open black hole shakes the camera by chance, and no recording can be compared with that.
fn is_shaken_by_chance(brawl: &Brawl) -> bool {
    brawl.devices.values().any(|device| device.hole.is_some())
}

/// In the game the camera has already swung in the menu when a play begins, and does not rest where it was made.
fn rest_the_camera(brawl: &Brawl, stage: &mut Stage, steps: &[Step]) {
    let things = steps.first().map(|step| &step.things);
    let recorded = things.and_then(|things| things.iter().find(|(name, _)| name == CAMERA));
    if let (Some(camera), Some((_, [x, y, z, qx, qy, qz, qw, ..]))) = (brawl.camera, recorded) {
        let rotation = Quat { x: *qx, y: *qy, z: *qz, w: *qw };
        stage.scene.place(camera.ball, &Transform { position: vec3(*x, *y, *z), rotation });
        stage.scene.bodies[camera.ball].sleep = Sleep::RESTING;
    }
}

fn compare(
    (anatomy, camera): (&Anatomy, &ShakingCamera),
    settings: &PhysicsSettings,
    play: &Play,
    steps: &[Step],
    is_followed: bool,
) -> Outcome {
    let mut stage = Stage::new(settings);
    stage.scene.settings.shapes_elsewhere = SHAPES_OF_THE_RECORDER;
    let mut brawl = Brawl::new(anatomy.clone());
    brawl.hang_the_camera(&mut stage, camera);
    rest_the_camera(&brawl, &mut stage, steps);
    stage.add(&play.grounds, None);
    for place in &play.players {
        brawl.join_from(&mut stage, WHERE_PLAYERS_ARE_MADE, *place);
    }
    let mut inputs = vec![Input::default(); play.players.len()];
    let mut outcome =
        Outcome { steps: steps.len(), alike: steps.len(), off: vec![], furthest: 0.0, first: String::new() };
    let mut frame = 0;
    for (index, step) in steps.iter().enumerate() {
        brawl.move_bodies(&mut stage);
        let mut furthest = (0.0, String::new());
        let players = step.bodies.iter().map(|((player, name), recorded)| {
            let fighter = &brawl.fighters[*player];
            let body = match Limb::named(name) {
                Some(limb) => Some(fighter.bodies[limb as usize]),
                None => name.strip_prefix("weapon").and_then(|index| held_body(fighter, index.parse().ok()?)),
            };
            (format!("{name} of {player}"), body, recorded)
        });
        let things = step
            .things
            .iter()
            .map(|(name, recorded)| (name.clone(), made_body(&brawl, &stage, name, recorded), recorded));
        for (name, body, recorded) in players.chain(things).collect::<Vec<_>>() {
            let Some(body) = body else {
                if !MENU_AND_MODS.iter().any(|outside| name.starts_with(outside)) {
                    furthest = (f32::INFINITY, format!("step {}: {name} is missing", index + 1));
                }
                continue;
            };
            let now = turned_like(state(&stage, body), recorded);
            if name == CAMERA && is_shaken_by_chance(&brawl) {
                put(&mut stage, body, &now, recorded);
                continue;
            }
            for (part, (now, recorded)) in now.iter().zip(recorded).enumerate() {
                let off = (now - recorded).abs();
                if off > furthest.0 {
                    let what = format!("step {}: {name}, number {part}: {now} for {recorded}", index + 1);
                    furthest = (off, what);
                }
            }
            if is_followed {
                put(&mut stage, body, &now, recorded);
            }
        }
        for (player, (fighter, recorded)) in brawl.fighters.iter().zip(&step.fighters).enumerate() {
            for (name, (now, recorded)) in STATES.iter().zip(state_of(fighter).iter().zip(recorded)) {
                let off = (now - recorded).abs();
                if off > furthest.0 {
                    furthest = (off, format!("step {}: {name} of {player}: {now} for {recorded}", index + 1));
                }
            }
        }
        if let Some(astray) = bullet_astray(&brawl, step) {
            furthest = (f32::INFINITY, format!("step {}: {astray}", index + 1));
        }
        if furthest.0 > 0.0 {
            outcome.off.push(index + 1);
        }
        if furthest.0 > 0.0 && outcome.first.is_empty() {
            (outcome.alike, outcome.first) = (index, furthest.1);
        }
        outcome.furthest = outcome.furthest.max(furthest.0);
        brawl.swing(&mut stage);
        for (moment, clock) in step.frames.iter().copied() {
            for (fighter, input) in brawl.fighters.iter_mut().zip(&inputs) {
                fighter.input = *input;
            }
            frame += 1;
            take(&mut brawl, play, frame);
            if let Some(clock) = clock {
                brawl.clock = f64::from(clock) - f64::from(moment.seconds);
            }
            brawl.every_frame(&mut stage, moment);
            brawl.devices.values_mut().filter_map(|device| device.snake.as_mut()).for_each(sf_characters::Mind::calm);
            for input in &mut inputs {
                (input.jump_pressed, input.punch_pressed, input.throw_pressed) = (false, false, false);
            }
            for (at, player, words) in &play.acts {
                if *at == frame {
                    act(&mut inputs[*player], words);
                    act_on_a_player(&mut brawl, &mut stage, *player, words);
                }
            }
        }
    }
    outcome
}

fn plays_in(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "play") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn told(
    file: &Path,
    world: (&Anatomy, &ShakingCamera),
    settings: &PhysicsSettings,
    with_details: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    let steps = recording(&file.with_extension("steps"))?;
    let play = play(file)?;
    let folder = file.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
    let name = format!("{folder}/{}", file.file_stem().unwrap_or_default().to_string_lossy());
    let outcome = compare(world, settings, &play, &steps, false);
    let mut text = format!("{name} {} {}\n", outcome.alike, outcome.steps);
    if with_details {
        let followed = compare(world, settings, &play, &steps, true);
        for (how, Outcome { off, furthest, first, .. }) in [("alone", outcome), ("step by step", followed)] {
            writeln!(text, "    {how}: {} steps off, at most {furthest:e}; {first}", off.len())?;
        }
    }
    Ok(text)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "usage: compare_plays GAME_DATA [--details] FOLDER...";
    let words: Vec<String> = std::env::args().skip(1).collect();
    let with_details = words.iter().any(|word| word == "--details");
    let paths: Vec<PathBuf> = words.iter().filter(|word| *word != "--details").map(PathBuf::from).collect();
    let [data, folders @ ..] = &paths[..] else { return Err(USAGE.into()) };
    let mut art = Art::open(data)?;
    let (shots, (makes, pictures), camera) = (art.shots()?, art.makes()?, art.shaking_camera()?);
    let anatomy = Anatomy::read(&sf_maps::character(data)?)?.with_shots(&shots).with_makes(makes);
    let anatomy = anatomy.with_drops(sf_maps::dropped_weapons(data)?);
    let mut anatomy = anatomy.with_bursts(&pictures.effects);
    for armament in Arc::make_mut(&mut anatomy.armory) {
        armament.settings.spread = 0.0;
        armament.saw = None;
        if armament.settings.is_energy_based {
            armament.settings.shake = 0.0;
        }
    }
    let shots = Arc::make_mut(&mut anatomy.armory).iter_mut().filter_map(|armament| armament.shot.as_mut());
    for flight in shots.chain(Arc::make_mut(&mut anatomy.bursts)).flat_map(|shot| &mut shot.flights) {
        flight.settings.forward.spread = 0.0;
    }
    let settings = sf_maps::physics_settings(data)?;
    let mut files = Vec::new();
    for folder in folders {
        files.extend(plays_in(folder)?);
    }
    let workers = std::thread::available_parallelism()?.get().min(files.len()).max(1);
    let told = |file: &PathBuf| {
        told(file, (&anatomy, &camera), &settings, with_details).map_err(|error| format!("{}: {error}", file.display()))
    };
    let texts = std::thread::scope(|scope| {
        let work = files.chunks(files.len().div_ceil(workers).max(1));
        let running: Vec<_> =
            work.map(|files| scope.spawn(move || files.iter().map(told).collect::<Vec<_>>())).collect();
        running.into_iter().flat_map(|worker| worker.join().unwrap_or_default()).collect::<Vec<_>>()
    });
    for text in texts {
        print!("{}", text?);
    }
    Ok(())
}

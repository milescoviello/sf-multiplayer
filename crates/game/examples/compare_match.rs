use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sf_characters::{Input, Limb, MAP};
use sf_game::{Controls, Device, Game, Passed};
use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Transform, vec3};
use sf_world::GameFiles;

const FRAME_SECONDS: f32 = 1.0 / 60.0;
const FRAMES_IN_THE_ROOM_BEFORE: usize = 300;
const CLOSE_ENOUGH_IN_STEPS: f32 = 0.000_05;
const SHAPES_OF_THE_RECORDER: usize = 400;
const NUMBERS: usize = 13;
const SEED: i32 = 1;

type State = [f32; NUMBERS];

#[derive(Default)]
struct Script {
    acts: Vec<(usize, usize, Vec<String>)>,
}

#[derive(Default)]
struct Recording {
    clock: [f64; 2],
    frames: Vec<Frame>,
}

#[derive(Default)]
struct Frame {
    seconds: f32,
    unscaled_seconds: f32,
    limbs: HashMap<(usize, String), State>,
    loose_weapons: Vec<(String, State)>,
    draws: Vec<[u32; 4]>,
    manager: Vec<String>,
    stats: Vec<Vec<u32>>,
    parts: Vec<(String, bool, [f32; 7])>,
}

fn bits(word: &str) -> f32 {
    u32::from_str_radix(word, 16).map_or(f32::NAN, f32::from_bits)
}

fn long_bits(word: &str) -> f64 {
    u64::from_str_radix(word, 16).map_or(f64::NAN, f64::from_bits)
}

fn number(word: &str) -> f32 {
    word.parse().unwrap_or(f32::NAN)
}

fn all_bits<const N: usize>(words: &[&str]) -> Option<[f32; N]> {
    words.iter().take(N).map(|word| bits(word)).collect::<Vec<_>>().try_into().ok()
}

fn script(path: &Path) -> std::io::Result<Script> {
    let mut found = Script::default();
    for line in std::fs::read_to_string(path)?.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let ["at", frame, player, ref act @ ..] = words[..] {
            let act = act.iter().map(ToString::to_string).collect();
            found.acts.push((frame.parse().unwrap_or(0), player.parse().unwrap_or(0), act));
        }
    }
    Ok(found)
}

fn recording(path: &Path) -> std::io::Result<Recording> {
    let Recording { mut clock, mut frames } = Recording::default();
    let mut player = 0;
    for line in std::fs::read_to_string(path)?.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let last: Option<&mut Frame> = frames.last_mut();
        match (words.as_slice(), last) {
            (["clock", now, fixed], _) => clock = [now, fixed].map(|word| long_bits(word)),
            (["info", index, ..], _) => player = index.parse().unwrap_or(0),
            (["frame", _, seconds, unscaled, ..], _) => {
                let (seconds, unscaled_seconds) = (bits(seconds), bits(unscaled));
                frames.push(Frame { seconds, unscaled_seconds, ..Frame::default() });
            }
            (["draws", _, state @ ..], Some(frame)) => {
                let state = state.iter().filter_map(|word| word.parse::<i64>().ok()).map(|word| word as u32);
                frame.draws.extend(<[u32; 4]>::try_from(state.collect::<Vec<_>>()));
            }
            (["match", manager @ ..], Some(frame)) => {
                frame.manager = manager.iter().map(ToString::to_string).collect();
            }
            (["stats", stats @ ..], Some(frame)) => {
                frame.stats.push(stats.iter().filter_map(|word| word.parse().ok()).collect());
            }
            (["part", name, is_active, place @ ..], Some(frame)) => {
                frame.parts.extend(all_bits(place).map(|place| ((*name).to_owned(), *is_active == "1", place)));
            }
            (["thing", name, _, state @ ..], Some(frame)) => {
                let weapon = all_bits(state).filter(|_| name.starts_with("Gun"));
                frame.loose_weapons.extend(weapon.map(|state| ((*name).to_owned(), state)));
            }
            ([name, state @ ..], Some(frame)) => {
                frame.limbs.extend(all_bits(state).map(|state| ((player, (*name).to_owned()), state)));
            }
            _ => {}
        }
    }
    Ok(Recording { clock, frames })
}

fn state(game: &Game, body: usize) -> State {
    let body = &game.stage.scene.bodies[body];
    let Transform { position: p, rotation: q } = body.pose();
    let (v, s) = (body.velocity, body.spin);
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, v.x, v.y, v.z, s.x, s.y, s.z]
}

fn turned_like(mut now: State, recorded: &State) -> State {
    let is_opposite = (3..7).map(|part| now[part] * recorded[part]).sum::<f32>() < 0.0;
    if is_opposite {
        now[3..7].iter_mut().for_each(|part| *part = -*part);
    }
    now
}

fn act(input: &mut Input, words: &[&str]) {
    match words {
        ["move", x, y] => input.movement = [number(x), number(y)],
        ["aim", x, y] => input.aim = [number(x), number(y)],
        ["press", "jump"] => input.jump_pressed = true,
        ["press", "punch"] => (input.punch_pressed, input.punch_held) = (true, true),
        ["release", "punch"] => input.punch_held = false,
        ["press", "throw"] => input.throw_pressed = true,
        [way, "block"] => input.block_held = *way == "press",
        _ => {}
    }
}

fn manager_of(game: &Game) -> Vec<String> {
    let bits = |value: f32| format!("{:08x}", value.to_bits());
    let manager = &game.manager;
    vec![
        bits(game.time.manager_time),
        bits(game.time.time_scale),
        u8::from(manager.in_fight).to_string(),
        u8::from(manager.still_in_menu).to_string(),
        manager.last_map_number.to_string(),
        bits(manager.match_time),
        bits(manager.random_weapon_counter),
        bits(manager.maps_position().z),
        manager.players_alive.len().to_string(),
    ]
}

struct Comparison {
    first: Vec<(String, String)>,
    frames: [usize; 2],
    limbs: [usize; 2],
    weapons: [usize; 2],
    parts: [usize; 2],
}

impl Comparison {
    fn note(&mut self, what: &str, told: impl FnOnce() -> String) {
        if !self.first.iter().any(|(known, _)| known == what) {
            self.first.push((what.to_owned(), told()));
        }
    }
}

fn compare_limbs(game: &Game, frame: usize, limbs: &HashMap<(usize, String), State>, found: &mut Comparison) {
    let mut is_alike = true;
    for (limb, recorded) in limbs {
        let Some(body) = body_of(game, limb) else { continue };
        let ((player, name), now) = (limb, turned_like(state(game, body), recorded));
        let is_off = (0..NUMBERS).find(|part| (now[*part] - recorded[*part]).abs() > 0.0);
        if let Some(part) = is_off {
            is_alike = false;
            let told =
                || format!("frame {frame}: {name} of {player}, number {part}: {} for {}", now[part], recorded[part]);
            found.note("limbs", told);
        }
    }
    found.limbs[0] += usize::from(is_alike);
    found.limbs[1] += 1;
}

fn compare_weapons(game: &Game, frame: usize, recorded: &[(String, State)], found: &mut Comparison) {
    let own: Vec<State> = game.brawl.loose.keys().map(|body| state(game, *body)).collect();
    let is_there = |weapon: &State| {
        own.iter().any(|own| turned_like(*own, weapon).iter().zip(weapon).all(|(now, then)| (now - then).abs() <= 0.0))
    };
    let missing = recorded.iter().find(|(_, weapon)| !is_there(weapon));
    if let Some((name, weapon)) = missing {
        found.note("weapons", || format!("frame {frame}: {name} at {:?}, ours: {own:?}", &weapon[..7]));
    } else if own.len() != recorded.len() {
        found.note("weapons", || format!("frame {frame}: {} loose weapons for {}", own.len(), recorded.len()));
    }
    found.weapons[0] += usize::from(missing.is_none() && own.len() == recorded.len());
    found.weapons[1] += 1;
}

fn body_of(game: &Game, (player, name): &(usize, String)) -> Option<usize> {
    let (limb, own) = Limb::named(name).zip(game.controller_handler.players.get(*player))?;
    game.brawl.fighters[own.fighter].bodies.get(limb as usize).copied()
}

fn stand_as_recorded(game: &mut Game, limbs: &HashMap<(usize, String), State>) {
    for (limb, recorded) in limbs {
        let Some(body) = body_of(game, limb) else { continue };
        let [x, y, z, qx, qy, qz, qw, vx, vy, vz, sx, sy, sz] = *recorded;
        let now = state(game, body);
        let body = &mut game.stage.scene.bodies[body];
        if now[..7] != recorded[..7] {
            body.set_pose(&Transform { position: vec3(x, y, z), rotation: Quat { x: qx, y: qy, z: qz, w: qw } });
        }
        (body.velocity, body.spin) = (vec3(vx, vy, vz), vec3(sx, sy, sz));
    }
}

fn compare_frame(game: &Game, frame: usize, recorded: &Frame, found: &mut Comparison) {
    let now = manager_of(game);
    found.frames[1] += 1;
    if now == recorded.manager {
        found.frames[0] += 1;
    } else {
        found.note("manager", || format!("frame {frame}: {now:?} for {:?}", recorded.manager));
    }
    let players = &game.controller_handler.players;
    let stats = players.iter().map(|player| {
        let own = player.stats;
        vec![player.player_id as u32, own.wins, own.kills, own.deaths, own.suicides, own.crown_steals]
    });
    let stats: Vec<_> = stats.collect();
    if stats != recorded.stats {
        found.note("stats", || format!("frame {frame}: {stats:?} for {:?}", recorded.stats));
    }
}

fn compare_parts(game: &Game, frame: usize, recorded: &Frame, found: &mut Comparison) {
    let Some(level) = game.brawl.levels.get(&MAP) else { return };
    let nodes = level.tree.nodes.iter().enumerate();
    let own: Vec<_> = nodes.filter(|(node, _)| level.added.bodies[*node].is_some()).collect();
    for (name, _, place) in recorded.parts.iter().filter(|(_, is_active, _)| *is_active) {
        let here = own.iter().filter(|(_, node)| node.name.replace(' ', "_") == *name).map(|(node, _)| *node);
        let away = |node: &usize| (level.place_of(*node).position - vec3(place[0], place[1], place[2])).magnitude();
        let Some(node) = here.min_by(|one, other| away(one).total_cmp(&away(other))) else { continue };
        let at = level.place_of(node).position;
        found.parts[1] += 1;
        if at.to_array().iter().zip(&place[..3]).all(|(here, there)| here.to_bits() == there.to_bits()) {
            found.parts[0] += 1;
        } else {
            found.note("map", || format!("frame {frame}: {name} at {at:?} for {:?}", &place[..3]));
        }
    }
}

fn compare(
    files: &Arc<GameFiles>,
    script: &Script,
    recording: &Recording,
    is_followed: bool,
) -> Result<Comparison, String> {
    let mut game = Game::new(files.clone(), SEED)?;
    game.stage.scene.settings.shapes_elsewhere = SHAPES_OF_THE_RECORDER;
    let mut clock = game.clock;
    [clock.time, clock.fixed_time] = recording.clock;
    let mut waited = 0;
    while waited < FRAMES_IN_THE_ROOM_BEFORE
        || (game.clock.share_of_a_step() - clock.share_of_a_step()).abs() > CLOSE_ENOUGH_IN_STEPS
    {
        game.frame(FRAME_SECONDS, &Controls::default());
        waited += 1;
    }
    game.clock = clock;
    let mut inputs: Vec<(Device, Input)> = Vec::new();
    let mut pressed = Vec::new();
    let mut found = Comparison { first: vec![], frames: [0; 2], limbs: [0; 2], weapons: [0; 2], parts: [0; 2] };
    for (index, recorded) in recording.frames.iter().enumerate() {
        let frame = index + 1;
        if let Some([x, y, z, w]) = recorded.draws.first() {
            game.random = UnityRandom::from_state([*x, *y, *z, *w]);
        }
        let passed = Passed {
            seconds: recorded.seconds,
            unscaled_seconds: recorded.unscaled_seconds,
            realtime_seconds: FRAME_SECONDS,
        };
        game.fixed_update(&passed);
        game.update(&passed, &Controls { pressed: std::mem::take(&mut pressed), inputs: inputs.clone() });
        for (_, input) in &mut inputs {
            (input.jump_pressed, input.punch_pressed, input.throw_pressed) = (false, false, false);
        }
        for (_, player, words) in script.acts.iter().filter(|(at, ..)| *at == frame) {
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            let device = Device::Gamepad(*player);
            if words[0] == "press" {
                pressed.push(device);
            }
            if let ["hurt", damage, ref by @ ..] = words[..] {
                let fighter = |player: usize| game.controller_handler.players[player].fighter;
                let (player, by) = (fighter(*player), by.first().and_then(|by| by.parse().ok()).map(fighter));
                game.hurt(player, number(damage), by);
                continue;
            }
            if !inputs.iter().any(|(own, _)| *own == device) {
                inputs.push((device, Input::default()));
            }
            inputs.iter_mut().filter(|(own, _)| *own == device).for_each(|(_, input)| act(input, &words));
        }
        compare_frame(&game, frame, recorded, &mut found);
        compare_limbs(&game, frame, &recorded.limbs, &mut found);
        compare_weapons(&game, frame, &recorded.loose_weapons, &mut found);
        if is_followed {
            stand_as_recorded(&mut game, &recorded.limbs);
        }
        compare_parts(&game, frame, recorded, &mut found);
    }
    Ok(found)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "usage: compare_match GAME_DATA FOLDER, with each NAME.play and its NAME.steps in the folder";
    let paths: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let [data, folder] = &paths[..] else { return Err(USAGE.into()) };
    let files = Arc::new(GameFiles::read(data)?);
    let entries = std::fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
    let mut recordings: Vec<PathBuf> = entries.iter().map(std::fs::DirEntry::path).collect();
    recordings.retain(|path| path.extension().is_some_and(|extension| extension == "steps"));
    recordings.sort();
    for path in recordings {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let (script, recording) = (script(&path.with_extension("play"))?, recording(&path)?);
        for is_followed in [false, true] {
            let found = compare(&files, &script, &recording, is_followed)?;
            let results = [
                ("manager", found.frames),
                ("players", found.limbs),
                ("weapons", found.weapons),
                ("map-parts", found.parts),
            ];
            for (what, [alike, all]) in results.into_iter().filter(|(_, [_, all])| *all > 0) {
                if is_followed {
                    eprintln!("{name}, {what}, each step from the recorded one: {alike} of {all}");
                } else {
                    println!("matches/{name}-{what} {alike} {all}");
                }
            }
            for (what, first) in found.first {
                eprintln!("    first difference of the {what}: {first}");
            }
        }
    }
    Ok(())
}

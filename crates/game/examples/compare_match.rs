use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use sf_characters::{BulletState, Limb, PhaseText, SetMovementAbility, recorded};
use sf_game::{Game, MapWrapper, Script, WorkshopMapsLoader, state_of_the_generator};
use sf_level_editor::own_levels::OwnLevels;
use sf_maps::draw::Art;
use sf_maps::{Node, Part, UnityRandom};
use sf_physics::math::{Quat, Transform, vec3};
use sf_stage::Level;
use sf_world::GameFiles;

const NUMBERS: usize = 15;
const NUMBERS_OF_A_MOTION: usize = 13;
const SEED: i32 = 1;

type State = [f32; NUMBERS];
type Motion = [f32; NUMBERS_OF_A_MOTION];

#[derive(Default)]
struct Frame {
    limbs: HashMap<(usize, String), State>,
    loose_weapons: Vec<(String, Motion)>,
    others: Vec<(String, Motion)>,
    manager: Vec<String>,
    stats: Vec<Vec<u32>>,
    bars: Vec<(Vec<String>, String)>,
    guns: Vec<Vec<String>>,
    bullets: Vec<[u32; 5]>,
    parts: Vec<(String, bool, [f32; 7])>,
    states: Vec<(usize, Vec<f32>)>,
    camera: Option<Motion>,
    generator: Option<[u32; 4]>,
}

fn bits(word: &str) -> f32 {
    u32::from_str_radix(word, 16).map_or(f32::NAN, f32::from_bits)
}

fn all_bits<const N: usize>(words: &[&str]) -> Option<[f32; N]> {
    words.iter().take(N).map(|word| bits(word)).collect::<Vec<_>>().try_into().ok()
}

fn without_a_sign_of_zero(number: f32) -> u32 {
    (number + 0.0).to_bits()
}

fn recorded_frames(steps: &str) -> Vec<Frame> {
    let mut frames: Vec<Frame> = Vec::new();
    let mut player = 0;
    for line in steps.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let last: Option<&mut Frame> = frames.last_mut();
        match (words.as_slice(), last) {
            (["frame", ..], _) => frames.push(Frame::default()),
            (["random", state @ ..], Some(frame)) => frame.generator = state_of_the_generator(state),
            (["info", index, states @ ..], Some(frame)) => {
                player = index.parse().unwrap_or(0);
                frame.states.push((player, recorded::read_info(states)));
            }
            (["fight", _, states @ ..], Some(frame)) => {
                let own = frame.states.last_mut().into_iter();
                own.for_each(|(_, own)| own.extend(recorded::read_fight(states)));
            }
            (["match", manager @ ..], Some(frame)) => {
                frame.manager = manager.iter().map(ToString::to_string).collect();
            }
            (["stats", stats @ ..], Some(frame)) => {
                frame.stats.push(stats.iter().filter_map(|word| word.parse().ok()).collect());
            }
            (["gun", gun @ ..], Some(frame)) => frame.guns.push(gun.iter().map(ToString::to_string).collect()),
            (["bar", _, red, white, ring, text @ ..], Some(frame)) => {
                let fills = [red, white, ring].map(ToString::to_string).into();
                frame.bars.push((fills, text.join(" ")));
            }
            (["shot", _, x, y, z, _, up, across, ..], Some(frame)) => {
                frame.bullets.push([x, y, z, up, across].map(|word| without_a_sign_of_zero(bits(word))));
            }
            (["part", name, is_active, place @ ..], Some(frame)) => {
                frame.parts.extend(all_bits(place).map(|place| ((*name).to_owned(), *is_active == "1", place)));
            }
            (["thing", "ScreenShakeBase", _, state @ ..], Some(frame)) => frame.camera = all_bits(state),
            (["thing", name, _, state @ ..], Some(frame)) if name.starts_with("Gun") => {
                frame.loose_weapons.extend(all_bits(state).map(|motion| ((*name).to_owned(), motion)));
            }
            (["thing", _, root, state @ ..], Some(frame)) => {
                frame.others.extend(all_bits(state).map(|motion| ((*root).to_owned(), motion)));
            }
            ([name, state @ ..], Some(frame)) => {
                frame.limbs.extend(all_bits(state).map(|state| ((player, (*name).to_owned()), state)));
            }
            _ => {}
        }
    }
    frames
}

fn state(game: &Game, body: usize) -> State {
    let body = &game.stage.scene.bodies[body];
    let Transform { position: p, rotation: q } = body.pose();
    let (v, s) = (body.velocity, body.spin);
    let (drag, spin_drag) = (body.drag, body.spin_drag);
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, v.x, v.y, v.z, s.x, s.y, s.z, drag, spin_drag]
}

fn turned_like(mut now: State, recorded: &[f32]) -> State {
    let is_opposite = (3..7).map(|part| now[part] * recorded[part]).sum::<f32>() < 0.0;
    if is_opposite {
        now[3..7].iter_mut().for_each(|part| *part = -*part);
    }
    now
}

fn name_of(map: &MapWrapper) -> String {
    let folder = map.path().filter(|_| map.scene().is_none()).map(PathBuf::from);
    let name = folder.and_then(|folder| Some(folder.file_name()?.to_string_lossy().into_owned()));
    name.unwrap_or_else(|| map.scene().unwrap_or_default().to_string())
}

fn manager_of(game: &Game) -> Vec<String> {
    let bits = |value: f32| format!("{:08x}", value.to_bits());
    let manager = &game.manager;
    vec![
        bits(game.time.manager_time),
        bits(game.time.time_scale),
        u8::from(manager.in_fight).to_string(),
        u8::from(manager.still_in_menu).to_string(),
        name_of(&manager.last_map_number),
        bits(manager.match_time),
        bits(manager.random_weapon_counter),
        bits(manager.maps_position().z),
        manager.players_alive.len().to_string(),
    ]
}

#[derive(Default)]
struct Comparison {
    first: Vec<(String, String)>,
    frames: [usize; 2],
    limbs: [usize; 2],
    weapons: [usize; 2],
    devices: [usize; 2],
    parts: [usize; 2],
    bodies: [usize; 2],
    states: [usize; 2],
    camera: [usize; 2],
    bars: [usize; 2],
    guns: [usize; 2],
    bullets: [usize; 2],
    random: [usize; 2],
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

fn compare_states(game: &Game, frame: usize, recorded: &Frame, found: &mut Comparison) {
    let mut is_alike = true;
    for (player, states) in &recorded.states {
        let Some(own) = game.controller_handler.players.get(*player) else { continue };
        let own = recorded::state_of(&game.brawl.fighters[own.fighter]);
        for (name, (now, then)) in recorded::STATES.iter().zip(own.iter().zip(states)) {
            if (now - then).abs() > 0.0 {
                is_alike = false;
                found.note("scripts", || format!("frame {frame}: {name} of {player}: {now} for {then}"));
            }
        }
    }
    found.states[0] += usize::from(is_alike);
    found.states[1] += 1;
}

fn compare_the_camera(game: &Game, frame: usize, recorded: &Frame, found: &mut Comparison) {
    let Some((camera, then)) = game.brawl.camera.zip(recorded.camera) else { return };
    let now = turned_like(state(game, camera.ball), &then);
    found.camera[1] += 1;
    if now.iter().zip(&then).all(|(now, then)| (now - then).abs() <= 0.0) {
        found.camera[0] += 1;
    } else {
        found.note("camera", || format!("frame {frame}: {now:?} for {then:?}"));
    }
}

fn weapons_of(level: &Level) -> impl Iterator<Item = usize> {
    let is_a_weapon = |node: &Node| node.parts.iter().any(|part| matches!(part, Part::WeaponPickup { .. }));
    let nodes = level.tree.nodes.iter().zip(&level.added.bodies);
    nodes.filter(move |(node, _)| is_a_weapon(node)).filter_map(|(_, body)| *body)
}

fn are_they_there(own: &[State], recorded: &[(String, Motion)]) -> Result<(), String> {
    let is_there = |thing: &Motion| {
        own.iter().any(|own| turned_like(*own, thing).iter().zip(thing).all(|(now, then)| (now - then).abs() <= 0.0))
    };
    if let Some((name, thing)) = recorded.iter().find(|(_, thing)| !is_there(thing)) {
        let away = |own: &State| own[..3].iter().zip(thing).map(|(now, then)| (now - then).abs()).sum::<f32>();
        let nearest = own.iter().min_by(|a, b| away(a).total_cmp(&away(b))).map(|own| turned_like(*own, thing));
        return Err(format!("{name}: {nearest:?} for {thing:?}"));
    }
    if own.len() == recorded.len() { Ok(()) } else { Err(format!("{} for {}", own.len(), recorded.len())) }
}

fn compare_weapons(game: &Game, frame: usize, recorded: &[(String, Motion)], found: &mut Comparison) {
    let of_the_maps = game.brawl.levels.values().flat_map(weapons_of);
    let own = game.brawl.loose.keys().copied().chain(of_the_maps);
    let own: Vec<State> = own.map(|body| state(game, body)).collect();
    let result = are_they_there(&own, recorded);
    found.weapons[0] += usize::from(result.is_ok());
    found.weapons[1] += 1;
    result.unwrap_or_else(|why| found.note("weapons", || format!("frame {frame}: {why}")));
}

fn compare_devices(game: &Game, frame: usize, recorded: &[(String, Motion)], found: &mut Comparison) {
    let makes = &game.brawl.anatomy.makes;
    let trees = makes.shots.iter().flatten().chain(&makes.effects).chain(&makes.spawnables);
    let names: Vec<String> = trees.filter_map(|tree| Some(format!("{}(Clone)", tree.nodes.first()?.name))).collect();
    let recorded: Vec<_> = recorded.iter().filter(|(root, _)| names.contains(root)).cloned().collect();
    let is_spawned = |level: &&Level| makes.spawnables.iter().any(|tree| tree.name == level.tree.name);
    let spawned = game.brawl.levels.values().filter(is_spawned);
    let levels = game.brawl.devices.values().map(|device| &device.level).chain(spawned);
    let own: Vec<State> = levels.flat_map(Level::bodies).map(|body| state(game, body)).collect();
    if own.is_empty() && recorded.is_empty() {
        return;
    }
    let result = are_they_there(&own, &recorded);
    found.devices[0] += usize::from(result.is_ok());
    found.devices[1] += 1;
    result.unwrap_or_else(|why| found.note("devices", || format!("frame {frame}: {why}")));
}

fn compare_bodies_of_the_map(game: &Game, frame: usize, recorded: &[(String, Motion)], found: &mut Comparison) {
    let recorded: Vec<_> =
        recorded.iter().filter(|(root, _)| root.starts_with("Map") || root == "GameManagement").cloned().collect();
    let spawnables = &game.brawl.anatomy.makes.spawnables;
    let maps = game.brawl.levels.values().filter(|level| spawnables.iter().all(|tree| tree.name != level.tree.name));
    let bodies = maps.flat_map(|level| {
        let weapons: Vec<usize> = weapons_of(level).collect();
        let nodes = (0..level.tree.nodes.len()).filter(|node| level.is_active(*node));
        nodes.filter_map(|node| level.added.bodies[node]).filter(move |body| !weapons.contains(body))
    });
    let own: Vec<State> = bodies.map(|body| state(game, body)).collect();
    if own.is_empty() && recorded.is_empty() {
        return;
    }
    let result = are_they_there(&own, &recorded);
    found.bodies[0] += usize::from(result.is_ok());
    found.bodies[1] += 1;
    result.unwrap_or_else(|why| found.note("bodies of the map", || format!("frame {frame}: {why}")));
}

fn body_of(game: &Game, (player, name): &(usize, String)) -> Option<usize> {
    let own = &game.brawl.fighters[game.controller_handler.players.get(*player)?.fighter];
    match name.strip_prefix("weapon") {
        Some(number) => own.held.as_ref()?.bodies.get(number.parse::<usize>().ok()?).copied(),
        None => own.bodies.get(Limb::named(name)? as usize).copied(),
    }
}

fn stand_as_recorded(game: &mut Game, limbs: &HashMap<(usize, String), State>) {
    for (limb, recorded) in limbs {
        let Some(body) = body_of(game, limb) else { continue };
        let [x, y, z, qx, qy, qz, qw, vx, vy, vz, sx, sy, sz, drag, spin_drag] = *recorded;
        let now = state(game, body);
        let body = &mut game.stage.scene.bodies[body];
        if now[..7] != recorded[..7] {
            body.set_pose(&Transform { position: vec3(x, y, z), rotation: Quat { x: qx, y: qy, z: qz, w: qw } });
        }
        (body.velocity, body.spin) = (vec3(vx, vy, vz), vec3(sx, sy, sz));
        (body.drag, body.spin_drag) = (drag, spin_drag);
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
        let own = game.brawl.fighters[player.fighter].stats;
        vec![player.player_id as u32, own.wins, own.kills, own.deaths, own.suicides, own.crown_steals]
    });
    let stats: Vec<_> = stats.collect();
    if stats != recorded.stats {
        found.note("stats", || format!("frame {frame}: {stats:?} for {:?}", recorded.stats));
    }
}

fn compare_guns(game: &Game, frame: usize, recorded: &[Vec<String>], found: &mut Comparison) {
    let own = game.controller_handler.players.iter().filter_map(|player| {
        let part = game.brawl.fighters[player.fighter].held.as_ref()?.parts.iter().find(|part| part.is_animated())?;
        let scale = part.scale.to_array().map(|side| format!("{:08x}", side.to_bits()));
        let start = [player.player_id.to_string(), u8::from(part.is_active).to_string()];
        Some(start.into_iter().chain(scale).collect::<Vec<_>>())
    });
    let own: Vec<_> = own.collect();
    let is_ever_animated = |gun: &&Vec<String>| own.iter().any(|own| own[0] == gun[0]);
    let recorded: Vec<_> = recorded.iter().filter(is_ever_animated).cloned().collect();
    if own.is_empty() {
        return;
    }
    found.guns[1] += 1;
    if own == recorded {
        found.guns[0] += 1;
    } else {
        found.note("guns", || format!("frame {frame}: {own:?} for {recorded:?}"));
    }
}

fn compare_bullets(game: &Game, frame: usize, recorded: &[[u32; 5]], found: &mut Comparison) {
    let flying = game.brawl.volleys.iter().flat_map(|volley| &volley.bullets);
    let own = flying.filter(|bullet| bullet.state != BulletState::Gone).map(|bullet| {
        let (at, toward) = (bullet.at, bullet.toward());
        [at.x, at.y, at.z, toward.y, toward.z].map(without_a_sign_of_zero)
    });
    let (mut own, mut recorded): (Vec<_>, _) = (own.collect(), recorded.to_vec());
    if recorded.is_empty() && own.is_empty() {
        return;
    }
    own.sort_unstable();
    recorded.sort_unstable();
    found.bullets[1] += 1;
    if own == recorded {
        found.bullets[0] += 1;
    } else {
        found.note("bullets", || {
            let show = |bullet: Option<&[u32; 5]>| bullet.map(|bullet| bullet.map(f32::from_bits));
            let extra = show(own.iter().find(|bullet| !recorded.contains(bullet)));
            let missing = show(recorded.iter().find(|bullet| !own.contains(bullet)));
            format!("frame {frame}: {} for {}, {extra:?} for {missing:?}", own.len(), recorded.len())
        });
    }
}

fn compare_bars(game: &Game, frame: usize, recorded: &[(Vec<String>, String)], found: &mut Comparison) {
    const STORED: &str = "PHASE 1: PEW PEW";
    let bits = |value: f32| format!("{:08x}", value.to_bits());
    let own = game.controller_handler.players.iter().map(|player| {
        let SetMovementAbility { boss_health, boss_timer, .. } = &game.brawl.fighters[player.fighter].movement_ability;
        let text = match boss_timer.text {
            None => STORED,
            Some(PhaseText::Wait) => "WAIT...",
            Some(PhaseText::Name { weapon }) => {
                game.brawl.anatomy.armory[weapon].settings.phase_name.as_deref().unwrap_or_default()
            }
        };
        ([boss_health.red, boss_health.white, boss_timer.phase_ring].map(bits).into(), text.to_owned())
    });
    let own: Vec<_> = own.collect();
    if recorded.is_empty() {
        return;
    }
    found.bars[1] += 1;
    if own == recorded {
        found.bars[0] += 1;
    } else {
        found.note("bars", || format!("frame {frame}: {own:?} for {recorded:?}"));
    }
}

fn compare_parts(game: &Game, frame: usize, recorded: &Frame, found: &mut Comparison) {
    let Some(level) = game.current_map_info().and_then(|map| game.brawl.levels.get(&map)) else { return };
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

/// A frame starts from the state that the one before it ended with, so the first one has nothing to start from.
fn compare_the_generator(game: &Game, frame: usize, recorded: &Frame, found: &mut Comparison) {
    const FAR: usize = 2000;
    let Some(wanted) = recorded.generator else { return };
    found.random[1] += 1;
    if game.stage.random.state() == wanted {
        found.random[0] += 1;
        return;
    }
    let draws_until = |mut from: UnityRandom, to: [u32; 4]| {
        (1..FAR).find(|_| {
            from.next_state();
            from.state() == to
        })
    };
    let ours = &game.stage.random;
    let missing = draws_until(ours.clone(), wanted);
    let too_many = draws_until(UnityRandom::from_state(wanted), ours.state());
    found.note("generator", || format!("frame {frame}: draws that are missing: {missing:?}, too many: {too_many:?}"));
}

fn compare(
    (files, levels): &(Arc<GameFiles>, WorkshopMapsLoader),
    [play, steps]: [&str; 2],
    is_followed: bool,
) -> Result<Comparison, String> {
    let mut game = Game::with_levels(files.clone(), SEED, levels.clone())?;
    let mut script = Script::read(play)?.with_the_frames_of(steps)?;
    script.begin(&mut game);
    let mut found = Comparison::default();
    for (index, recorded) in recorded_frames(steps).iter().enumerate() {
        let frame = index + 1;
        script.step(&mut game).ok_or("the recording is over")?;
        script.end_the_frame(&mut game);
        game.end_of_frame();
        compare_frame(&game, frame, recorded, &mut found);
        compare_limbs(&game, frame, &recorded.limbs, &mut found);
        compare_states(&game, frame, recorded, &mut found);
        compare_bars(&game, frame, &recorded.bars, &mut found);
        compare_guns(&game, frame, &recorded.guns, &mut found);
        compare_bullets(&game, frame, &recorded.bullets, &mut found);
        compare_weapons(&game, frame, &recorded.loose_weapons, &mut found);
        compare_devices(&game, frame, &recorded.others, &mut found);
        compare_bodies_of_the_map(&game, frame, &recorded.others, &mut found);
        compare_the_camera(&game, frame, recorded, &mut found);
        if is_followed {
            stand_as_recorded(&mut game, &recorded.limbs);
        }
        compare_parts(&game, frame, recorded, &mut found);
        if index > 0 {
            compare_the_generator(&game, frame, recorded, &mut found);
        }
    }
    Ok(found)
}

fn with_the_levels(
    files: &Arc<GameFiles>,
    levels: &WorkshopMapsLoader,
    art: &Art,
) -> Result<Arc<GameFiles>, Box<dyn std::error::Error>> {
    if levels.all_local_levels.is_empty() {
        return Ok(Arc::clone(files));
    }
    let mut own = GameFiles::clone(files);
    OwnLevels::add_to(&mut own.pack, &levels.all_local_levels, &own.effect_numbers, art)?;
    Ok(Arc::new(own))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "usage: compare_match GAME_DATA FOLDER, with each NAME.play and its NAME.steps in the folder";
    let paths: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect();
    let [data, folder] = &paths[..] else { return Err(USAGE.into()) };
    let (files, art) = (Arc::new(GameFiles::read(data)?), Art::open(data)?);
    let entries = std::fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
    let mut recordings: Vec<PathBuf> = entries.iter().map(std::fs::DirEntry::path).collect();
    recordings.retain(|path| path.extension().is_some_and(|extension| extension == "steps"));
    recordings.sort();
    for path in recordings {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let levels = WorkshopMapsLoader::of_the_levels_in(path.with_extension("levels"))?;
        let recorded_in = (with_the_levels(&files, &levels, &art)?, levels);
        let [play, steps] = [path.with_extension("play"), path].map(std::fs::read_to_string);
        let (play, steps) = (play?, steps?);
        for is_followed in [false, true] {
            let found = compare(&recorded_in, [&play, &steps], is_followed)?;
            let results = [
                ("manager", found.frames),
                ("players", found.limbs),
                ("scripts", found.states),
                ("weapons", found.weapons),
                ("devices", found.devices),
                ("map-parts", found.parts),
                ("map-bodies", found.bodies),
                ("camera", found.camera),
                ("bars", found.bars),
                ("guns", found.guns),
                ("bullets", found.bullets),
                ("random", found.random),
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

use std::collections::HashMap;

use super::hierarchy::{Component, Hierarchy, RawNode};
use super::{MAIN_SCENE, TreeReader, components};
use crate::draw::PARTICLE_SYSTEM;
use crate::managed::{Record, Settings, Value, words_for_statistics};
use crate::model::{AnimationType, BoxOfTheRoom, NodeId, StartScene, StateAnimation, StateCurve, Travel};
use crate::unity::{GameFiles, LocalPointer, Pointer, Result, fail};
use crate::weapon_tiers::WeaponTiers;

const OUTSIDE_THE_MANAGER: [&str; 2] = ["Barriers", "Death"];
const UNDER_THE_MANAGER: [&str; 6] = ["Intro", "LocalCanvas", "OnlineCanvas", "ServerCanvas", "blocks", "Map"];
pub(crate) const DRAWN_WITH_THE_ROOM: [&str; 3] = ["Map", "ServerCanvas", "Intro"];
const SWITCHES_THE_ROOM_ON: &str = "EnableObjects";
pub(crate) const STATISTICS_SCENE: u32 = 102;

pub(super) fn start_scene(reader: &mut TreeReader, main: &Hierarchy) -> Result<StartScene> {
    let files = reader.files;
    let settings = Settings::new(files);
    let mut solid = Hierarchy::default();
    for name in OUTSIDE_THE_MANAGER {
        solid.extend(main.branch(files, name)?);
    }
    let (holder, manager) = main.find_script("GameManager")?;
    solid.extend(main.bare(holder));
    let holder = solid.nodes.len() - 1;
    let (mut under_the_manager, mut places_when_drawn) = (Vec::new(), HashMap::new());
    for name in UNDER_THE_MANAGER {
        under_the_manager.push(solid.hang(main.branch(files, name)?, holder));
    }
    for name in DRAWN_WITH_THE_ROOM {
        let at = UNDER_THE_MANAGER.iter().position(|own| *own == name).map_or(0, |own| under_the_manager[own]);
        for node in at..at + main.branch(files, name)?.nodes.len() {
            places_when_drawn.insert(node, places_when_drawn.len() as NodeId);
        }
    }
    solid.hang(main.branch(files, SWITCHES_THE_ROOM_ON)?, holder);
    let (tree, places) = reader.tree_and_places(MAIN_SCENE, &solid)?;
    let places_in_the_room = places.iter().map(|place| places_when_drawn.get(&(*place as usize)).copied()).collect();
    let in_the_tree = |nodes: Vec<usize>| -> Vec<NodeId> {
        let kept = |node: usize| places.iter().position(|place| *place as usize == node);
        nodes.into_iter().filter_map(kept).map(|node| node as NodeId).collect()
    };
    let game = settings.read(files, &manager.at)?.values;
    let switched = |script: &Component, settings: &Record, name: &str| -> Result<Vec<NodeId>> {
        let objects = pointers(files, &script.at, list(settings, name)?)?;
        Ok(in_the_tree(objects.iter().filter_map(|object| solid.node_of(object)).collect()))
    };
    let (_, online_room) = main.find_script("OnlineRoom")?;
    let of_the_online_room = settings.read(files, &online_room.at)?.values;
    let mut online_boxes = Vec::new();
    for node in 0..solid.nodes.len() {
        let Some(script) = solid.script(node, "OnlineBox") else { continue };
        let blockers = reference(&settings.read(files, &script.at)?.values, "blockers")?;
        let blockers = pointers(files, &script.at, &[Value::Reference(blockers)])?;
        let blockers = in_the_tree(blockers.iter().filter_map(|object| solid.node_of(object)).collect());
        let Some(particles) = first_with_particles(&solid, node) else { return fail("a box has no particles") };
        let Some(&particles_in_the_room) = places_when_drawn.get(&particles) else {
            return fail("a box outside the room");
        };
        let hosts = solid.nodes[node].object.name.to_lowercase() == "host";
        for (node, blockers) in in_the_tree(vec![node]).into_iter().zip(blockers) {
            online_boxes.push(BoxOfTheRoom { node, blockers, particles_in_the_room, hosts });
        }
    }
    let named = |name: &str| {
        let node = tree.nodes.iter().position(|node| node.name == name);
        node.map_or_else(|| fail(format!("no {name} in the start scene")), |node| Ok(node as NodeId))
    };
    Ok(StartScene {
        room: named("Map")?,
        places_in_the_room,
        door: named("Door")?,
        under_the_manager: in_the_tree(under_the_manager),
        enabled_on_start: switched(manager, &game, "enableOnStart")?,
        disabled_on_start: switched(manager, &game, "disableOnStart")?,
        enabled_when_online: switched(online_room, &of_the_online_room, "enable")?,
        disabled_when_online: switched(online_room, &of_the_online_room, "disable")?,
        online_boxes,
        travel: travel(files, &settings, main)?,
        words_for_winners: words_for_winners(files, &settings, main)?,
        words_for_statistics: words_for_statistics(files)?,
        sounds_for_winners: list(&game, "winClips")?.len(),
        statistics: super::map(reader, STATISTICS_SCENE, "Statistics", 1)?,
        camera: None,
        tree,
    })
}

fn first_with_particles(hierarchy: &Hierarchy, node: usize) -> Option<usize> {
    let RawNode { components, children, .. } = &hierarchy.nodes[node];
    let has_some = components.iter().any(|component| component.class == PARTICLE_SYSTEM);
    if has_some { Some(node) } else { children.iter().find_map(|child| first_with_particles(hierarchy, *child)) }
}

pub(crate) fn list<'a>(settings: &'a Record, name: &str) -> Result<&'a [Value]> {
    match settings.get(name)? {
        Value::List(items) => Ok(items),
        _ => fail(format!("{name} is no list")),
    }
}

pub(crate) fn pointers(files: &GameFiles, from: &Pointer, items: &[Value]) -> Result<Vec<Pointer>> {
    let references = items.iter().filter_map(|item| match item {
        Value::Reference(target) => files.follow(from, *target).transpose(),
        _ => None,
    });
    references.collect()
}

pub(super) fn weapon_tiers(files: &GameFiles, main: &Hierarchy) -> Result<WeaponTiers> {
    let (_, manager) = main.find_script("GameManager")?;
    let game = Settings::new(files).read(files, &manager.at)?.values;
    let tier = |name: &str| -> Result<Vec<String>> {
        let guns = pointers(files, &manager.at, list(&game, name)?)?;
        guns.iter().map(|gun| Ok(components::game_object(gun.read()?)?.name)).collect()
    };
    Ok(WeaponTiers {
        weapons: tier("weapons")?,
        weapons_t2: tier("weaponsT2")?,
        weapons_t3: tier("weaponsT3")?,
        special_tier: tier("weaponSpeciaTier")?,
    })
}

pub(crate) fn reference(settings: &Record, name: &str) -> Result<LocalPointer> {
    match settings.get(name)? {
        Value::Reference(target) => Ok(*target),
        _ => fail(format!("{name} is no object")),
    }
}

pub(crate) fn axes(settings: &Record) -> Result<[bool; 3]> {
    Ok([settings.flag("useX")?, settings.flag("useY")?, settings.flag("useZ")?])
}

fn state(settings: &Record, number: &str) -> Result<StateCurve> {
    Ok(StateCurve {
        curve: settings.curve(&format!("curve{number}"))?.clone(),
        duration: settings.number(&format!("duration{number}"))?,
        multiplier: settings.number(&format!("multiplier{number}"))?,
    })
}

pub(crate) fn state_animation(settings: &Record) -> Result<StateAnimation> {
    Ok(StateAnimation {
        animates: if settings.integer("animationType")? == 0 { AnimationType::Position } else { AnimationType::Scale },
        starts_in_first: settings.flag("state1")?,
        rect_scale: settings.flag("rectScale")?,
        scale_with_time_scale: settings.flag("scaleWithTimeScale")?,
        dont_play_for: settings.number("dontPlayFor")?,
        axes: axes(settings)?,
        first: state(settings, "")?,
        second: state(settings, "2")?,
    })
}

pub(crate) fn travel(files: &GameFiles, settings: &Settings, main: &Hierarchy) -> Result<Travel> {
    let (_, manager) = main.find_script("GameManager")?;
    let game = settings.read(files, &manager.at)?.values;
    let animation = reference(&game, "mapAnimation")?;
    let holder = main.owner(files, &manager.at, animation)?;
    let (Some(holder), Some(animation)) = (holder, files.follow(&manager.at, animation)?) else {
        return fail("nothing slides the maps");
    };
    Ok(Travel {
        map: state_animation(&settings.read(files, &animation)?.values)?,
        starts_at: main.nodes[holder].transform.position,
        players: game.curve("movePlayerCurve")?.clone(),
        players_seconds: game.number("movePlayerTime")?,
    })
}

pub(crate) fn words_for_winners(files: &GameFiles, settings: &Settings, main: &Hierarchy) -> Result<Vec<String>> {
    let (_, words) = main.find_script("Vicotory")?;
    let settings = settings.read(files, &words.at)?.values;
    let word = |word: &Value| match word {
        Value::Text(word) => Ok(word.clone()),
        _ => fail("a word for winners is no text"),
    };
    list(&settings, "standard")?.iter().map(word).collect()
}

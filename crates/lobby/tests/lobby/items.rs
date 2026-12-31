use crate::bench::{Bench, chat, files, find, player, settings};
use sf_lobby::{Settings, WeaponDrops};
use sf_maps::{Body, Collider, Node, Part, Shape, Surface, Tree, WeaponTiers};
use sf_protocol::{MsgType, Packet, channel};

fn in_a_fight(settings: Settings) -> Bench {
    fight(Bench::new(settings))
}

fn fight(mut bench: Bench) -> Bench {
    bench.join(player(0));
    bench.join(player(1));
    bench.dies(player(1));
    bench.fight(&[player(0), player(1)]);
    bench
}

fn pickup(body: &[u8]) -> Packet<'_> {
    Packet::new(MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP, body)
}

fn damage(attacker: u8, amount: f32) -> Vec<u8> {
    [&[attacker][..], &amount.to_le_bytes(), &[0, 0, 0]].concat()
}

#[test]
fn weapons_fall_on_time_and_are_taken_once() {
    let mut bench = in_a_fight(Settings { weapon_drops: WeaponDrops::High, ..settings() });
    let heard = bench.wait(2.1);
    let drop = &find(&heard, MsgType::WEAPON_SPAWNED).expect("the first drop comes within 2 s").body;
    assert_eq!((drop.len(), drop[0], drop[1]), (8, 0, 11));
    let request = |slot: u8| [&[slot][..], &drop[3..5]].concat();
    assert_eq!(bench.send(player(1).game, pickup(&request(0))), [], "only for yourself");
    let heard = bench.send(player(0).game, pickup(&request(0)));
    assert_eq!((heard.len(), heard[0].kind, heard[0].channel), (2, MsgType::WEAPON_WAS_PICKED_UP, 1));
    assert_eq!(bench.send(player(1).game, pickup(&request(1))), [], "already taken");

    let throw = Packet::new(MsgType::REQUESTING_WEAPON_THROW, &[0, 1, 0, 0, 0, 0, 0, 0, 100, 0]).on(3);
    let thrown = bench.send(player(0).game, throw);
    assert_eq!((thrown.len(), thrown[0].kind, thrown[0].body.len()), (2, MsgType::WEAPON_THROWN, 14));
    assert_eq!(bench.send(player(0).game, throw), [], "one weapon, one throw");
    bench.now += 1.1;
    assert_eq!(bench.send(player(0).game, throw).len(), 2);
}

fn gun() -> Tree {
    let (mass, drag, angular_drag, gravity, kinematic) = (20.0, 0.0, 0.05, false, false);
    let (file_order, is_smoothed, constraints) = (0, false, 0);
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
    let shape = Shape::Box { center: [0.0; 3], size: [1.0; 3] };
    let (trigger, enabled, surface, hazard) = (false, true, Surface::default(), None);
    let collider = Collider { file_order, shape, trigger, enabled, surface, hazard };
    let pickup = Part::WeaponPickup {
        id: 0,
        up_force: 0.0,
        fly_up_after: 1.0,
        cant_be_pickled_up_for: 1.0,
        unending: false,
        send_the_movement_ability: None,
    };
    let parts = vec![Part::Body(body), Part::Collider(collider), pickup];
    let (position, rotation, scale) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
    let (parent, active, layer, file_orders) = (None, true, 0, vec![]);
    let node = Node { name: "Gun0".into(), parent, active, layer, position, rotation, scale, parts, file_orders };
    Tree { name: "Gun".into(), nodes: vec![node] }
}

#[test]
fn a_newcomer_is_told_of_the_guns_that_lie_around() {
    let told = |third_tier: &str| {
        let mut files = files();
        files.anatomy = files.anatomy.with_drops(vec![Some(gun())]);
        let (weapons, weapons_t3) = (vec!["Gun7".into(), "Gun8".into()], vec![third_tier.into()]);
        files.pack.weapon_tiers = WeaponTiers { weapons, weapons_t3, ..WeaponTiers::default() };
        let mut bench = fight(Bench::with(settings(), files));
        let drop = Packet::new(MsgType::CLIENT_REQUEST_WEAPON_DROP, &[1, 0, 0, 0, 0, 0, 100]);
        let heard = bench.send(player(0).game, drop);
        let numbers = find(&heard, MsgType::WEAPON_DROPPED).expect("a gun").body[7..11].to_vec();
        let heard = bench.join(player(2));
        let welcome = find(&heard, MsgType::CLIENT_INIT).expect("a seat").body.clone();
        let later = find(&heard, MsgType::WEAPON_SPAWNED).map(|gun| (gun.to, gun.body.clone()));
        (numbers, welcome[welcome.len() - 11..].to_vec(), later)
    };
    let (numbers, end_of_the_welcome, later) = told("gun0");
    assert_eq!((end_of_the_welcome, later), ([&[1, 0][..], &numbers, &[2], &[0; 4]].concat(), None));

    let (numbers, end_of_the_welcome, later) = told("Gun9");
    assert_eq!(end_of_the_welcome[5..], [0; 6]);
    let (to, gun) = later.expect("the gun has no number in the lists of the game");
    assert_eq!((to, gun), (player(2).game, [&[0, 0, 0][..], &numbers, &[0]].concat()));
}

#[test]
fn the_pool_follows_the_settings_and_the_chat() {
    let mut bench = in_a_fight(Settings { weapons: vec!["pistols:god pistol".into()], ..settings() });
    assert_eq!(find(&bench.wait(5.1), MsgType::WEAPON_SPAWNED).unwrap().body[0], 61);
    assert_eq!(chat(&bench.says(player(0), "/weapons 0, god pistol"))[0], "Weapons set to: PISTOL, GOD PISTOL");
    assert_eq!(chat(&bench.says(player(0), "/weapons banana"))[0], "There is no weapon banana.");
    let unknown = Settings { weapons: vec!["banana".into()], ..settings() };
    let error = sf_lobby::Lobby::new(unknown, std::sync::Arc::new(files()), 1).err();
    assert!(error.is_some());
}

#[test]
fn a_kill_is_echoed_to_both_and_counts_when_the_victim_reports_it() {
    let mut bench = in_a_fight(settings());
    let on_victim = channel::player_event(1);
    let kill = damage(0, 666.666);
    let kill = Packet::new(MsgType::PLAYER_TOOK_DAMAGE, &kill).on(on_victim);
    assert_eq!(bench.send(player(0).game, kill).len(), 2);
    assert_eq!(find(&bench.wait(1.0), MsgType::MAP_CHANGE), None, "the attacker's word doesn't end the round");
    bench.send(player(1).game, kill);
    assert_eq!(find(&bench.wait(1.0), MsgType::MAP_CHANGE).unwrap().body[0], 0);
}

#[test]
fn impossible_damage_goes_nowhere() {
    let mut bench = Bench::new(settings());
    for number in 0..3 {
        bench.join(player(number));
    }
    let on_victim = channel::player_event(1);
    for amount in [-1.0, 1001.0, f32::NAN] {
        let hit = damage(0, amount);
        assert_eq!(bench.send(player(0).game, Packet::new(MsgType::PLAYER_TOOK_DAMAGE, &hit).on(on_victim)), []);
    }
    let framed = damage(0, 20.0);
    let framed = Packet::new(MsgType::PLAYER_TOOK_DAMAGE, &framed).on(on_victim);
    assert_eq!(bench.send(player(2).game, framed), [], "a third player can't report someone else's hit");
    assert_eq!(bench.send(player(0).game, Packet::new(MsgType::KICK_PLAYER, &[0])), []);
    assert_eq!(bench.send(player(0).game, Packet::new(MsgType::OPTIONS_CHANGED, &[0; 4])), []);
}

#[test]
fn three_kills_without_a_hit_remove_a_cheater_when_asked_to() {
    let mut bench = in_a_fight(Settings { kick_impossible_kills: true, ..settings() });
    let kill = damage(0, 666.666);
    let kill = Packet::new(MsgType::PLAYER_TOOK_DAMAGE, &kill).on(channel::player_event(1));
    let mut kicks = Vec::new();
    for _ in 0..3 {
        kicks.push(find(&bench.send(player(0).game, kill), MsgType::KICK_PLAYER).map(|kick| kick.to));
        bench.dies(player(1));
        bench.wait(0.6);
        bench.fight(&[player(0), player(1)]);
    }
    assert_eq!(kicks, [None, None, Some(player(0).game)]);
}

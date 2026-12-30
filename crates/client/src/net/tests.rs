use std::net::UdpSocket;
use std::time::{Duration, Instant};

use sf_characters::Input;
use sf_protocol::wire::Reader;
use sf_protocol::{MsgType, Packet, channel};

use super::{
    Connection, Event, Fired, MovedObject, PlayerState, Role, SEND_TIME_FOLLOWS, SpawnedObject, Vec2, Writer,
    client_state_package_size, decode_player_state, encode_player_state, network_position_package_size,
    network_weapon_package_size, options_from_bytes, player_update, report_body, snake_target, spawned_object,
    welcome_options,
};

#[test]
fn network_package_sizes_match_the_game() {
    assert_eq!(network_position_package_size(), 8);
    assert_eq!(network_weapon_package_size(0), 8);
    assert_eq!(network_weapon_package_size(1), 10);
    assert_eq!(network_weapon_package_size(2), 12);
    assert_eq!(client_state_package_size(0), 18);
    assert_eq!(client_state_package_size(1), 20);
    assert_eq!(client_state_package_size(2), 22);
}

#[test]
fn player_state_bytes_match_the_game_field_order() {
    let state =
        PlayerState { position: [1.5, -3.2], aim: [0.1, -0.05], stick_up: 100, movement: 1, fighting: 1, weapon: 7 };
    let shots = vec![Fired { from: Vec2::new(0.5, -1.0), toward: Vec2::new(0.25, -0.5), snake: Some(6) }];
    let expected = vec![
        0x96, 0x00, 0xc0, 0xfe, 0x0a, 0xfb, 0x64, 0x01, 0x01, 0x01, 0x00, 0x32, 0x00, 0x9c, 0xff, 0x19, 0xce, 0x06,
        0x00, 0x07,
    ];
    let bytes = encode_player_state(&state, &shots);
    assert_eq!(bytes, expected);
    let (decoded_shots, decoded, sent) = decode_player_state(&bytes).expect("a player state");
    assert_eq!(decoded, state);
    assert_eq!(decoded_shots, shots);
    assert_eq!(sent, None);
    let mut with_sent = bytes;
    with_sent.extend(42u16.to_le_bytes());
    with_sent.push(SEND_TIME_FOLLOWS);
    let (_, _, sent) = decode_player_state(&with_sent).expect("a player state with send time");
    assert_eq!(sent, Some(42));
}

#[test]
fn report_body_preserves_fixed_buffer_and_send_time() {
    let state = PlayerState::default();
    let empty = report_body(&state, &[], 42).expect("an empty report");
    assert_eq!(empty.len(), 21);
    let mut data = Reader::new(&empty);
    data.bytes(12);
    assert_eq!(data.u16(), Some(42));
    assert_eq!(data.u8(), Some(SEND_TIME_FOLLOWS));
    assert_eq!(data.rest(), &[0; 6]);
    let state = PlayerState { fighting: 1, weapon: 7, ..state };
    let shot = Fired { from: Vec2::new(0.5, -1.0), toward: Vec2::new(0.25, -0.5), snake: Some(6) };
    let one = report_body(&state, &[shot], 42).expect("one projectile");
    assert_eq!(one.len(), 23);
    let (_, _, sent) = player_update(&one).expect("a report with send time");
    assert_eq!(sent, Some(42));
    let error = report_body(&state, &[shot, shot], 42).expect_err("fixed buffer overflow");
    assert_eq!((error.written, error.capacity), (28, 22));
}

#[test]
fn an_update_carries_the_shots_and_then_the_weapon() {
    let state =
        PlayerState { position: [1.5, -3.2], aim: [0.1, -0.05], stick_up: 100, movement: 1, fighting: 1, weapon: 7 };
    let shots = vec![Fired { from: Vec2::new(1.5, -2.5), toward: Vec2::new(0.5, -0.25), snake: Some(7) }; 2];
    assert_eq!(player_update(&state.encode(&shots)), Some((shots.clone(), state, None)));
    let waits = PlayerState { fighting: 0, ..state };
    assert_eq!(player_update(&waits.encode(&shots)), Some((vec![], waits, None)), "only an attack fires");
}

#[test]
fn a_spawned_snake_has_a_number_and_the_server_says_whom_it_chases() {
    let mut spawned = Writer::default();
    spawned.u16(3).f32(5.0).f32(-2.0).f32(0.0).f32(90.0).f32(0.0).u8(3).u16(41).u16(6);
    let expected = SpawnedObject {
        spawnable: 3,
        at: Vec2::new(5.0, -2.0),
        degrees: [0.0, 90.0, 0.0],
        object: Some(41),
        weapon: Some(6),
    };
    assert_eq!(spawned_object(&spawned.finish()), Some(expected));
    for (slot, wanted) in [(1, Some(1)), (u8::MAX, None)] {
        let mut told = Writer::default();
        told.u16(41).u8(slot);
        assert_eq!(snake_target(&told.finish()), Some(Event::SnakeChases { object: 41, slot: wanted }));
    }
}

#[test]
fn position_listener_drops_only_obsolete_updates() {
    let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
    let address = server.local_addr().expect("an address");
    let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
    client.last_timestamp = 100;
    let body = PlayerState::default().encode(&[]);
    let packet = Packet::new(MsgType::PLAYER_UPDATE, &body).on(channel::player_update(0));
    assert_eq!(client.inject(&packet.encode(99)), [] as [Event; 0]);
    assert!(matches!(client.inject(&packet.encode(100)).as_slice(), [Event::PlayerMoved { .. }]));
}

#[test]
fn refused_init_means_no_free_seat() {
    let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
    let address = server.local_addr().expect("an address");
    let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
    client.phase = super::Phase::Indexing;
    let init = Packet::new(MsgType::CLIENT_INIT, &[0]).encode(0);
    assert_eq!(client.inject(&init), [Event::NoSeat]);
}

#[test]
fn replay_init_preserves_zero_timestamps() {
    let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
    let address = server.local_addr().expect("an address");
    let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
    client.phase = super::Phase::Indexing;
    let mut body = Writer::default();
    body.u8(1).u8(0).bytes(&[0; 6]).u32(6);
    let init = Packet::new(MsgType::CLIENT_INIT, &body.finish()).encode(0);
    assert!(matches!(client.inject(&init).as_slice(), [Event::Joined { .. }]));
    let body = PlayerState::default().encode(&[]);
    let update = Packet::new(MsgType::PLAYER_UPDATE, &body).on(channel::player_update(0)).encode(0);
    assert!(matches!(client.inject(&update).as_slice(), [Event::PlayerMoved { .. }]));
}

#[test]
fn player_input_carries_axes_buttons_and_sequence() {
    let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
    let address = server.local_addr().expect("an address");
    let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
    client.phase = super::Phase::Joined { slot: 1 };
    let input = Input {
        movement: [2.0, -2.0],
        aim: [0.25, -0.5],
        jump_pressed: true,
        punch_pressed: true,
        throw_pressed: true,
        ..Input::default()
    };
    client.player_input(1, input).expect("input sent");
    let mut buffer = [0; 128];
    let (count, _) = server.recv_from(&mut buffer).expect("input received");
    let packet = Packet::parse(&buffer[..count]).expect("an input packet");
    assert_eq!(packet.kind, MsgType::PLAYER_INPUT);
    assert_eq!(packet.steam_id, 0);
    let mut body = Reader::new(packet.body);
    assert_eq!(body.u32(), Some(1));
    assert_eq!(body.u8(), Some(1));
    assert_eq!(body.f32(), Some(1.0));
    assert_eq!(body.f32(), Some(-1.0));
    assert_eq!(body.f32(), Some(0.25));
    assert_eq!(body.f32(), Some(-0.5));
    assert_eq!(body.u32(), Some(0b1011));
    assert_eq!(body.rest(), &[] as &[u8]);
}

#[test]
fn input_that_arrives_during_the_rate_cap_is_not_lost() {
    let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
    let address = server.local_addr().expect("an address");
    let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
    client.phase = super::Phase::Joined { slot: 0 };
    client.next_input = Instant::now() + Duration::from_secs(60);
    client.player_input(0, Input::default()).expect("first input pending");
    client.player_input(0, Input { jump_pressed: true, ..Input::default() }).expect("second input pending");
    client.next_input = Instant::now().checked_sub(Duration::from_millis(1)).unwrap();
    client.player_input(0, Input::default()).expect("pending input sent");
    let mut buffer = [0; 128];
    let (count, _) = server.recv_from(&mut buffer).expect("input received");
    let packet = Packet::parse(&buffer[..count]).expect("an input packet");
    let mut body = Reader::new(packet.body);
    assert_eq!(body.u32(), Some(1));
    assert_eq!(body.u8(), Some(0));
    for _ in 0..4 {
        assert_eq!(body.f32(), Some(0.0));
    }
    assert_eq!(body.u32(), Some(1));
    assert_eq!(body.rest(), &[] as &[u8]);
}

#[test]
fn ready_messages_carry_the_loaded_scene() {
    let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
    let address = server.local_addr().expect("an address");
    let mut client = Connection::open(address, "MAIN", 1001, Role::Plays).expect("a client");
    client.phase = super::Phase::Joined { slot: 0 };
    client.map_is_loaded(42).expect("ready sent");
    let mut buffer = [0; 64];
    let (count, _) = server.recv_from(&mut buffer).expect("ready received");
    let packet = Packet::parse(&buffer[..count]).expect("a ready packet");
    assert_eq!(packet.kind, MsgType::CLIENT_READY_UP);
    assert_eq!(packet.body, [1, 0, 42, 0, 0, 0]);
}

fn snapshot(objects: u16) -> Vec<u8> {
    let mut body = Writer::default();
    body.u32(5).u8(1).bytes(&[0; 17]).u16(objects);
    for index in 0..objects {
        body.u16(index).f32(0.0).f32(f32::from(index)).f32(-2.0).f32(0.0);
    }
    body.u16(0).u16(1).bytes(&[0; 20]).u16(1).bytes(&[0; 8]).u8(1).u8(1).u16(objects);
    for index in 0..objects {
        body.u16(index).f32(0.0).f32(1.0);
    }
    body.finish()
}

#[test]
fn a_map_full_of_crates_fits_into_one_update() {
    const CRATES_ON_THE_FULLEST_MAP: u16 = 162;
    let server = UdpSocket::bind("127.0.0.1:0").expect("a server socket");
    let address = server.local_addr().expect("an address");
    let mut client = Connection::open(address, "MAIN", 1001, Role::OnlyWatches).expect("a client");
    client.poll().expect("asks for the lobby");
    let (_, from) = server.recv_from(&mut [0; 64]).expect("the question");
    let body = snapshot(CRATES_ON_THE_FULLEST_MAP);
    server.send_to(&Packet::new(MsgType::WORLD_STATE_SNAPSHOT, &body).encode(0), from).expect("sent");
    std::thread::sleep(Duration::from_millis(50));
    let events = client.poll().expect("a working socket");
    let [Event::ObjectsMoved { tick: 5, objects, .. }] = &events[..] else { panic!("got {events:?}") };
    assert_eq!(objects.len(), usize::from(CRATES_ON_THE_FULLEST_MAP));
    assert_eq!(objects[161], MovedObject { index: 161, position: [161.0, -2.0], up: [0.0, 1.0] });
}

#[test]
fn options_are_read_from_init_and_standalone_packets() {
    let mut init = Writer::default();
    init.u8(1).u8(2).u8(4).u8(0).u32(4).u32(7);
    for id in [0, 1, 0, 0] {
        init.u64(id);
        if id != 0 {
            init.bytes(&[0; 52]).u32(0);
        }
    }
    let without_options = init.finish();
    let mut with_options = Writer::default();
    with_options.bytes(&without_options).u16(0).bytes(&[2, 3, 1, 1]);
    assert_eq!(welcome_options(&with_options.finish()), Some([2, 3, 1, 1]));
    let mut with_two_guns = Writer::default();
    with_two_guns.bytes(&without_options).u16(2).bytes(&[7; 10]).bytes(&[2, 3, 1, 1]);
    assert_eq!(welcome_options(&with_two_guns.finish()), Some([2, 3, 1, 1]));
    assert_eq!(welcome_options(&without_options), None);
    assert_eq!(options_from_bytes(&[2, 3, 1, 1]), Some([2, 3, 1, 1]));
    assert_eq!(options_from_bytes(&[1, 2]), None);
}

use sf_characters::Input;
use sf_game::{Game, MapType};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, Packet, SteamId, channel};

const SEATS: usize = 4;
const ACCEPTED: u8 = 1;
const BYTES_OF_THE_STATISTICS: usize = 13 * 4;

/// The server tells these to everyone, also to who sent them, and may have changed them: a blow that comes too late kills
/// nobody.
pub fn comes_back_from_the_server(kind: MsgType) -> bool {
    matches!(kind, MsgType::PLAYER_TOOK_DAMAGE | MsgType::PLAYER_WON_WITH_RICOCHET | MsgType::OBJECT_SPAWNED)
}

/// The server writes the number of seats behind the own one and the color of each player behind their statistics. The game
/// reads one more seat, which the server itself gets.
pub fn welcome(body: &[u8], own: SteamId) -> Option<(Vec<u8>, Vec<SteamId>)> {
    let mut data = Reader::new(body);
    if data.u8()? != ACCEPTED {
        return None;
    }
    let (seat, _seats, map_type, length) = (data.u8()?, data.u8()?, data.u8()?, data.u32()?);
    let mut out = Writer::default();
    out.u8(ACCEPTED).u8(seat).u8(map_type).u32(length).bytes(data.bytes(length as usize)?);
    let mut users = Vec::new();
    for _ in 0..SEATS {
        let user = SteamId(data.u64()?);
        out.u64(user.0);
        users.push(user);
        if user != SteamId::UNASSIGNED && user != own {
            out.bytes(data.bytes(BYTES_OF_THE_STATISTICS)?);
            let _color = data.u32()?;
        }
    }
    out.u64(SteamId::UNASSIGNED.0).bytes(data.rest());
    Some((out.finish(), users))
}

pub fn welcome_to_a_recording(roster: &[(u8, SteamId)], options: [u8; 4]) -> Vec<u8> {
    const NO_SEAT: u8 = SEATS as u8;
    const NO_GUNS: u16 = 0;
    const LOBBY: u32 = 0;
    let mut out = Writer::default();
    out.u8(ACCEPTED).u8(NO_SEAT).u8(SEATS as u8).u8(0).u32(LOBBY.to_le_bytes().len() as u32).u32(LOBBY);
    for seat in 0..SEATS as u8 {
        let user = roster.iter().find(|(own, _)| *own == seat).map_or(SteamId::UNASSIGNED, |(_, user)| *user);
        out.u64(user.0);
        if user != SteamId::UNASSIGNED {
            out.bytes(&[0; BYTES_OF_THE_STATISTICS]).u32(0);
        }
    }
    out.u16(NO_GUNS).bytes(&options);
    out.finish()
}

pub fn answer_of_a_recording(kind: MsgType, welcome: &[u8]) -> Option<Vec<u8>> {
    let answer = match kind {
        MsgType::CLIENT_REQUESTING_ACCEPTING => Packet::new(MsgType::CLIENT_ACCEPTED, &[]).on(channel::EVENTS),
        MsgType::CLIENT_REQUESTING_INDEX => Packet::new(MsgType::CLIENT_INIT, welcome),
        _ => return None,
    };
    Some(answer.encode(0))
}

pub fn map_and_round(body: &[u8]) -> Option<(Vec<u8>, Option<u32>)> {
    const BEFORE_THE_DATA: usize = 2;
    const BYTES_OF_A_WORKSHOP_ITEM: usize = 8;
    const BYTES_OF_A_SCENE: usize = 4;
    let is_of_the_workshop = *body.get(1)? == MapType::CustomOnline as u8;
    let data = if is_of_the_workshop { BYTES_OF_A_WORKSHOP_ITEM } else { BYTES_OF_A_SCENE };
    let (map, round) = body.split_at_checked(BEFORE_THE_DATA + data)?;
    Some((map.to_vec(), round.first_chunk().map(|round| u32::from_le_bytes(*round))))
}

pub fn scene_in(map_data: &[u8]) -> Option<u32> {
    Reader::new(map_data).u32()
}

pub fn input(sequence: u32, seat: u8, input: Input) -> Vec<u8> {
    let mut body = Writer::default();
    body.u32(sequence).u8(seat);
    for axis in [input.movement[0], input.movement[1], input.aim[0], input.aim[1]] {
        body.f32(axis.clamp(-1.0, 1.0));
    }
    let buttons = u32::from(input.jump_pressed)
        | (u32::from(input.punch_pressed || input.punch_held) << 1)
        | (u32::from(input.block_held) << 2)
        | (u32::from(input.throw_pressed) << 3);
    body.u32(buttons);
    body.finish()
}

/// The server counts from the middle of the map, the game from the middle of the world, where the map still lies beside
/// the screen.
pub fn ground_weapons(body: &[u8], game: &Game) -> Option<Vec<u8>> {
    let scene = game.manager.last_map_number.scene();
    let map = game.files.pack.maps.iter().find(|map| Some(map.scene) == scene)?;
    let [_, up, along] = map.tree.nodes.first()?.position;
    let lying = &game.multiplayer_manager.temp_pre_spawned_weapons;
    let mut data = Reader::new(body);
    let count = data.u16()?;
    let mut out = Writer::default();
    out.u16(count);
    for _ in 0..count {
        let told = [data.f32()?, data.f32()?];
        let is_meant = |[y, z]: &[f32; 2]| [y - up, z - along].map(f32::to_bits) == told.map(f32::to_bits);
        let [y, z] = lying.iter().map(|(_, at)| *at).find(is_meant).unwrap_or(told);
        out.f32(y).f32(z).u16(data.u16()?).u16(data.u16()?);
    }
    Some(out.finish())
}

/// The room for shots that the game leaves empty takes the time, so its own clients read the rest as before.
pub fn add_the_time_of_sending(body: &mut Vec<u8>, sent: u16) {
    const SEND_TIME_FOLLOWS: u8 = 0x5f;
    const BYTES_WITHOUT_SHOTS: usize = 12;
    const BYTES_OF_A_SHOT: usize = 8;
    const SHOTS_AT: usize = 9;
    let shots = body.get(SHOTS_AT..SHOTS_AT + 2).map_or(0, |count| u16::from_le_bytes([count[0], count[1]]));
    let written = BYTES_WITHOUT_SHOTS + BYTES_OF_A_SHOT * usize::from(shots);
    let [low, high] = sent.to_le_bytes();
    let extension = [low, high, SEND_TIME_FOLLOWS];
    if written + extension.len() <= body.len() {
        body.splice(written..written, extension);
    } else {
        body.extend(extension);
    }
}

#[cfg(test)]
mod tests {
    use sf_protocol::SteamId;
    use sf_protocol::wire::Writer;

    use super::{add_the_time_of_sending, map_and_round, scene_in, welcome};

    #[test]
    fn the_welcome_of_the_server_reads_like_the_one_of_the_game() {
        const OWN: SteamId = SteamId(77);
        let write = |of_the_server: bool| {
            let mut out = Writer::default();
            out.u8(1).u8(2);
            if of_the_server {
                out.u8(4);
            }
            out.u8(0).u32(4).u32(31);
            out.u64(5).bytes(&[9; 52]);
            if of_the_server {
                out.u32(8);
            }
            out.u64(0).u64(OWN.0).u64(0);
            if !of_the_server {
                out.u64(0);
            }
            out.u16(0).bytes(&[1, 2, 3, 4]);
            out.finish()
        };
        let users = [5, 0, OWN.0, 0].map(SteamId).to_vec();
        assert_eq!(welcome(&write(true), OWN), Some((write(false), users)));
        assert_eq!(welcome(&[0], OWN), None);
    }

    #[test]
    fn the_round_is_cut_off_a_map_change() {
        let body = [255, 0, 6, 0, 0, 0, 7, 0, 0, 0];
        let (map, round) = map_and_round(&body).expect("a map");
        assert_eq!((scene_in(&map[2..]), map.as_slice(), round), (Some(6), &body[..6], Some(7)));
        assert_eq!(map_and_round(&body[..6]), Some((body[..6].to_vec(), None)));
    }

    #[test]
    fn the_time_of_sending_takes_the_empty_room_for_shots() {
        let mut idle = vec![0; 18];
        add_the_time_of_sending(&mut idle, 0x0201);
        assert_eq!((idle.len(), &idle[12..15]), (21, &[1, 2, 0x5f][..]));
        let mut fires = vec![0; 20];
        fires[9] = 1;
        add_the_time_of_sending(&mut fires, 0x0201);
        assert_eq!(fires[20..], [1, 2, 0x5f]);
    }
}

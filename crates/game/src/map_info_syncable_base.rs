use crate::multiplayer_manager::elsewhere::Elsewhere;

#[derive(Clone, Debug)]
pub struct MapInfoSyncableBase {
    pub(crate) node: usize,
    pub start_pos: [f32; 2],
    send_rate: f32,
    pub current_send_tick_count: f32,
    network_control: bool,
}

pub fn awake(
    game: &mut impl Elsewhere,
    node: usize,
    send_rate_per_second: f32,
    start_pos: [f32; 2],
) -> MapInfoSyncableBase {
    let manager = game.manager();
    manager.add_map_data_object(start_pos, node);
    MapInfoSyncableBase {
        node,
        start_pos,
        send_rate: 1.0 / send_rate_per_second,
        current_send_tick_count: 0.0,
        network_control: manager.matchmaking_handler.is_network_match && manager.is_server(),
    }
}

pub fn update(game: &mut impl Elsewhere, own: &mut MapInfoSyncableBase, unscaled_delta_time: f32) {
    if !own.network_control {
        return;
    }
    own.current_send_tick_count += unscaled_delta_time;
    if own.current_send_tick_count >= own.send_rate {
        if let Some(state) = game.get_map_data(own.node) {
            game.manager().sync_map_data(own.start_pos, &state);
        }
        own.current_send_tick_count = 0.0;
    }
}

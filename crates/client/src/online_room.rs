use std::error::Error;

use glam::Vec3;
use sf_maps::draw::Art;
use sf_stage::Frame;

use crate::board::Board;

const REACH_OF_THE_DOOR: f32 = 3.0;

pub struct OnlineRoom {
    pub board: Board,
    text: usize,
    door_start: Vec3,
}

impl OnlineRoom {
    pub fn new(art: &mut Art) -> Result<Self, Box<dyn Error>> {
        let screen = art.screen("LocalCanvas")?;
        let board = Board::new(art, screen);
        let text = board.find("Nr").ok_or("the room does not count the players at its door")?;
        let room = art.room_or_map(0)?;
        let door = room.nodes.iter().find(|node| node.name == "Door").ok_or("the room has no door")?;
        let above = door.parent.map_or([0.0; 3], |parent| room.nodes[parent].position);
        Ok(Self { board, text, door_start: Vec3::from(above) + Vec3::from(door.position) })
    }

    pub fn update(&mut self, frame: Frame, torsos: &[Vec3]) {
        let close_enough = torsos.iter().filter(|torso| torso.distance(self.door_start) < REACH_OF_THE_DOOR).count();
        self.board.write_text(self.text, &format!("{close_enough}/{}", torsos.len()));
        self.board.step(frame, false);
    }
}

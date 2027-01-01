use sf_game::LobbyType;

use crate::board::Board;

const HOSTED_PRIVATE_LOBBY_TEXT: &str = "INVITE YOUR FRIENDS THROUGH STEAM";
const HOSTED_PUBLIC_LOBBY_TEXT: &str = "WAITING FOR PLAYERS";

pub fn on_enable(board: &mut Board, text: usize, lobby_type: LobbyType) {
    let is_public = lobby_type == LobbyType::Public;
    board.write_text(text, if is_public { HOSTED_PUBLIC_LOBBY_TEXT } else { HOSTED_PRIVATE_LOBBY_TEXT });
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use sf_maps::draw::{Element, Screen};

    use sf_game::LobbyType;

    use super::on_enable;
    use crate::answers::compare;
    use crate::board::Board;
    use crate::invented_screen::{element, label};

    #[test]
    fn the_text_says_who_can_join_as_in_the_game() {
        compare("ServerLobbyTextUI", |dice, answers| {
            dice.roll(1_000_000);
            let types = [LobbyType::Private, LobbyType::FriendsOnly, LobbyType::Public, LobbyType::Invisible];
            let lobby_type = dice.of(&types);
            let text = Element { label: Some(label()), ..element(None, "wait") };
            let mut board = Board::with(Screen { elements: vec![text], ..Screen::default() }, &[], HashMap::new());
            on_enable(&mut board, 0, lobby_type);
            answers.say(format_args!("{} {}", lobby_type.name(), board.label(0).expect("a text").text));
        });
    }
}

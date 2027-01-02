use sf_protocol::reliable::{Arrived, Stream};
use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, Packet};

use crate::bench::{Bench, Heard, find, player, settings};

fn listen(bench: &mut Bench, heard: &[Heard], stream: &mut Stream) -> Vec<MsgType> {
    let mut kinds = vec![];
    for heard in heard.iter().filter(|heard| heard.kind == MsgType::RELIABLE) {
        let Arrived { datagrams, answer } = stream.hear(&heard.body, 0);
        kinds.extend(datagrams.iter().map(|datagram| Packet::parse(datagram).expect("a whole packet").kind));
        let answer = answer.expect("it is of this connection");
        bench.send(heard.to, Packet::parse(&answer).expect("a whole packet"));
    }
    kinds
}

#[test]
fn what_is_lost_comes_again_also_after_a_silence_and_at_a_new_address() {
    let mut bench = Bench::new(settings());
    let (own, at_home, moved) = (player(0), player(0).game, player(0).plugin);
    let mut stream = Stream::new(7);
    let mut request = Writer::default();
    request.u64(own.steam_id).u8(1);
    let request = request.finish();
    let asks = [(MsgType::CLIENT_REQUESTING_ACCEPTING, &[][..]), (MsgType::CLIENT_REQUESTING_INDEX, &request)];
    let mut token = None;
    for (kind, body) in asks {
        let datagram = stream.send(bench.now, &Packet::new(kind, body).encode(0));
        let lost = bench.send(at_home, Packet::parse(&datagram).expect("a whole packet"));
        token = find(&lost, MsgType::SESSION_TOKEN).map(|heard| heard.body.clone()).or(token);
        stream.was_heard(bench.now, &find(&lost, MsgType::RELIABLE_HEARD).expect("an answer").body);
    }
    assert_eq!(stream.due(bench.now + 60.0).len(), 0, "the server heard both");

    let again = bench.wait(0.4);
    let kinds = listen(&mut bench, &again, &mut stream);
    assert_eq!(kinds[..2], [MsgType::CLIENT_ACCEPTED, MsgType::CLIENT_INIT]);
    assert_eq!(find(&bench.wait(2.0), MsgType::RELIABLE), None);
    for _ in 0..6 {
        let heard = bench.wait(10.0);
        listen(&mut bench, &heard, &mut stream);
        bench.input(own);
    }

    let hello = [&own.steam_id.to_le_bytes()[..], &token.expect("a token")].concat();
    bench.send(moved, Packet::new(MsgType::GAME_HELLO, &hello));
    let heard = bench.join(player(1));
    assert!(find(&heard, MsgType::CLIENT_ACCEPTED).is_some_and(|heard| heard.to == player(1).game));
    assert!(heard.iter().all(|heard| heard.to != at_home));
    let kinds = listen(&mut bench, &heard, &mut stream);
    assert!(kinds.contains(&MsgType::CLIENT_JOINED), "{kinds:?}");
}

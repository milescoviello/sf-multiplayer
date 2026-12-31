use std::path::Path;

use sf_trainer::diary::read;

const NAMES: [&str; 5] = ["jump", "punch", "punch held", "throw", "block"];
const DECISIONS_A_SECOND: f32 = 30.0;

fn main() -> Result<(), String> {
    let mut wins = [0; 3];
    for path in std::env::args().skip(1) {
        let (fight, pages) = read(Path::new(&path))?;
        let count = pages.len().max(1) as f32;
        let share = |act: usize| 100.0 * pages.iter().map(|page| page.acts[act]).sum::<f32>() / count;
        let acts: Vec<String> =
            NAMES.iter().enumerate().map(|(place, name)| format!("{name} {:.0} %", share(4 + place))).collect();
        println!("{:?} {:.1} s: {}", fight, count / DECISIONS_A_SECOND, acts.join(", "));
        wins[fight.has_the_bot_won.map_or(2, usize::from)] += 1;
    }
    println!("the player won {}, the bot {}, nobody {}", wins[0], wins[1], wins[2]);
    Ok(())
}

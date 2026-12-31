use std::sync::Arc;

use crate::network::Network;

const FIRST_RATING: f32 = 1000.0;

#[derive(Clone, Debug)]
pub struct OlderBot {
    pub name: u64,
    pub rating: f32,
    pub lost_share: f32,
    pub network: Arc<Network>,
}

#[derive(Clone, Debug)]
pub struct League {
    pub bots: Vec<OlderBot>,
    pub rating: f32,
}

impl Default for League {
    fn default() -> Self {
        Self { bots: vec![], rating: FIRST_RATING }
    }
}

impl League {
    pub fn choose(&self, share: f32, random: &mut fastrand::Rng) -> Option<OlderBot> {
        const EVERY_BOT_AT_LEAST: f32 = 0.05;
        if self.bots.is_empty() || random.f32() >= share {
            return None;
        }
        let weight = |bot: &OlderBot| (1.0 - bot.lost_share).powi(2) + EVERY_BOT_AT_LEAST;
        let mut left = random.f32() * self.bots.iter().map(weight).sum::<f32>();
        let place = self.bots.iter().position(|bot| {
            left -= weight(bot);
            left < 0.0
        });
        self.bots.get(place.unwrap_or(self.bots.len() - 1)).cloned()
    }

    pub fn note(&mut self, bot: u64, score: f32) {
        const MOST_POINTS_FOR_A_FIGHT: f32 = 2.0;
        const MEMORY: f32 = 0.98;
        let Some(older) = self.bots.iter_mut().find(|own| own.name == bot) else { return };
        let expected = 1.0 / (1.0 + 10.0_f32.powf((older.rating - self.rating) / 400.0));
        self.rating += MOST_POINTS_FOR_A_FIGHT * (score - expected);
        older.lost_share = older.lost_share * MEMORY + score * (1.0 - MEMORY);
    }

    pub fn keep(&mut self, name: u64, network: Network, most: usize) -> Option<u64> {
        const EVEN: f32 = 0.5;
        self.bots.push(OlderBot { name, rating: self.rating, lost_share: EVEN, network: Arc::new(network) });
        if self.bots.len() <= most {
            return None;
        }
        let older = &self.bots[..self.bots.len() - 1];
        let easiest = (0..older.len()).max_by(|one, other| older[*one].lost_share.total_cmp(&older[*other].lost_share));
        easiest.map(|place| self.bots.remove(place).name)
    }
}

#[cfg(test)]
mod tests {
    use super::League;
    use crate::network::{Network, Shape};

    fn network() -> Network {
        Network { shape: Shape { inputs: 1, hidden: [1, 1], outputs: 1 }, weights: vec![0.0; 6] }
    }

    #[test]
    fn whoever_wins_rises_and_meets_the_hardest_bot_most() {
        let mut league = League::default();
        league.keep(1, network(), 9);
        league.keep(2, network(), 9);
        for _ in 0..200 {
            league.note(1, 1.0);
            league.note(2, 0.0);
        }
        assert!(league.bots[0].lost_share > 0.9 && league.bots[1].lost_share < 0.1);
        let mut random = fastrand::Rng::with_seed(2);
        let met = (0..1000).filter_map(|_| league.choose(1.0, &mut random));
        let hard = met.filter(|bot| bot.name == 2).count();
        assert!(hard > 850, "{hard}");
        assert!((0..100).all(|_| league.choose(0.0, &mut random).is_none()));
        assert_eq!(league.keep(3, network(), 2), Some(1), "the easiest goes");
    }
}

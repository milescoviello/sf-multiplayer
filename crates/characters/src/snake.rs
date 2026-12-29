use sf_maps::{Part, Snake, Tree};
use sf_physics::BodyId;
use sf_stage::{Luck, Stage};

use crate::fighter::Brawl;
use crate::snake_ai::SnakeAI;

#[derive(Clone, Debug)]
pub struct Mind {
    pub health: f32,
    full_health: f32,
    pub(crate) weakness: f32,
    pub is_dead: bool,
    pub ai: SnakeAI,
    flesh: Vec<(BodyId, f32)>,
    pub(crate) torso: Option<BodyId>,
    since_damage: f32,
}

impl Mind {
    pub fn new(snake: &Snake, tree: &Tree, bodies: &[Option<BodyId>], luck: &mut Luck) -> Self {
        let parts = || {
            let bodies = tree.nodes.iter().zip(bodies);
            bodies.flat_map(|(node, body)| node.parts.iter().map(move |part| (*body, part)))
        };
        let lives = parts().find_map(|(_, part)| match part {
            Part::Lives { health } => Some(*health),
            _ => None,
        });
        let health = lives.unwrap_or(100.0);
        let flesh = parts().filter_map(|(body, part)| match part {
            Part::Flesh { softness } => Some((body?, *softness)),
            _ => None,
        });
        Self {
            health,
            full_health: health,
            weakness: 1.0,
            is_dead: false,
            ai: SnakeAI::awake(snake, bodies, luck),
            flesh: flesh.collect(),
            torso: parts().find(|(_, part)| matches!(part, Part::Torso)).and_then(|(body, _)| body),
            since_damage: 0.0,
        }
    }

    pub fn calm(&mut self) {
        self.ai.calm();
    }

    pub fn is_hurting(&self) -> bool {
        const SHOWS_FOR: f32 = 0.1;
        self.since_damage < SHOWS_FOR
    }

    fn weaken(&mut self) {
        const OF_THE_DEAD: f32 = 0.5;
        let lost = (self.full_health - self.health) / 100.0;
        self.weakness = if self.health > 0.0 { 1.0 + lost } else { OF_THE_DEAD };
    }

    fn hurt(&mut self, damage: f32) -> bool {
        const SAFE_FOR: f32 = 0.5;
        const BETWEEN_WINCES: f32 = 0.2;
        if self.is_dead || self.health <= 0.0 || self.ai.life_counter < SAFE_FOR {
            return false;
        }
        self.health -= damage;
        if self.since_damage > BETWEEN_WINCES {
            self.since_damage = 0.0;
        }
        true
    }
}

impl Brawl {
    pub(crate) fn snake_with(&mut self, body: BodyId) -> Option<(&mut Mind, f32)> {
        let device = self.device_bodies.get(&body)?;
        let mind = self.devices.get_mut(device)?.snake.as_mut()?;
        let softness = mind.flesh.iter().find(|(own, _)| *own == body)?.1;
        Some((mind, softness))
    }

    /// Online nothing tells the others that a snake was hurt, so there it never dies.
    pub(crate) fn hurt_the_snake(&mut self, body: BodyId, damage: impl Fn(f32) -> f32) {
        let (can_be_hurt, can_die) = (self.is_fight_on, self.makes_shared_things);
        let Some((mind, softness)) = self.snake_with(body).filter(|_| can_be_hurt) else { return };
        if mind.hurt(damage(softness)) {
            mind.is_dead = can_die && mind.health <= 0.0;
        }
    }

    pub(crate) fn guide_the_snake(&mut self, stage: &mut Stage, id: u64, seconds: f32) {
        let Some(mut mind) = self.devices.get_mut(&id).and_then(|device| device.snake.take()) else { return };
        mind.since_damage += seconds;
        mind.weaken();
        SnakeAI::update(self, stage, &mut mind, seconds);
        if let Some(device) = self.devices.get_mut(&id) {
            device.snake = Some(mind);
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part, Snake, Tree};

    use sf_stage::Luck;

    use super::Mind;

    #[test]
    fn a_snake_grows_weaker_from_its_own_full_health() {
        const HEALTH: f32 = 70.0;
        let snake = Snake {
            head: None,
            segments: vec![],
            speed: 1.0,
            gravity: 0.0,
            reach: 1.0,
            sight: 1.0,
            pull: 1.0,
            pull_down: 0.0,
            bite: 1.0,
        };
        let (position, rotation, scale) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        let parts = vec![Part::Lives { health: HEALTH }];
        let root = Node {
            name: "snake".into(),
            parent: None,
            active: true,
            layer: 0,
            position,
            rotation,
            scale,
            parts,
            file_orders: vec![],
        };
        let tree = Tree { name: "snake".into(), nodes: vec![root] };
        let mut mind = Mind::new(&snake, &tree, &[None], &mut Luck::of(|_, [least, _]| least));
        let mut weakness_at = |health: f32| {
            mind.health = health;
            mind.weaken();
            mind.weakness
        };
        assert_eq!([HEALTH, 20.0, 0.0].map(&mut weakness_at), [1.0, 1.5, 0.5]);
    }
}

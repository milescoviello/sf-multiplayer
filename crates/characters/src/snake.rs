use sf_maps::{Part, Snake, Tree, UnityRandom};
use sf_physics::BodyId;
use sf_stage::{Luck, Side, Stage};

use crate::body_part::BodyPart;
use crate::fighter::Brawl;
use crate::health_handler::{Damage, DamageType, HealthHandler};
use crate::set_color_when_damaged::shows_damage;
use crate::snake_ai::SnakeAI;

#[derive(Clone, Debug)]
pub struct Mind {
    pub health_handler: HealthHandler,
    pub is_dead: bool,
    pub ai: SnakeAI,
    pub(crate) body_parts: Vec<(BodyId, BodyPart)>,
    pub(crate) torso: Option<BodyId>,
}

impl Mind {
    pub fn new(snake: &Snake, tree: &Tree, bodies: &[Option<BodyId>], luck: (&mut Luck, &mut UnityRandom)) -> Self {
        let parts = || {
            let bodies = tree.nodes.iter().zip(bodies);
            bodies.flat_map(|(node, body)| node.parts.iter().map(move |part| (*body, part)))
        };
        let lives = parts().find_map(|(_, part)| match part {
            Part::Lives { health, since_damage, has_weakness } => {
                Some(HealthHandler::start(*health, *since_damage, *has_weakness))
            }
            _ => None,
        });
        let health_handler = lives.unwrap_or_else(|| HealthHandler::start(100.0, 0.0, true));
        let body_parts = parts().filter_map(|(body, part)| match part {
            Part::Flesh { softness } => {
                let mut part = BodyPart::of_flesh(*softness);
                part.start(&health_handler);
                Some((body?, part))
            }
            _ => None,
        });
        let body_parts = body_parts.collect();
        Self {
            health_handler,
            is_dead: false,
            ai: SnakeAI::awake(snake, bodies, luck),
            body_parts,
            torso: parts().find(|(_, part)| matches!(part, Part::Torso)).and_then(|(body, _)| body),
        }
    }

    pub fn calm(&mut self) {
        self.ai.calm();
    }

    pub fn is_hurting(&self) -> bool {
        shows_damage(self.health_handler.since_damage)
    }
}

impl Brawl {
    pub(crate) fn snake_with(&mut self, body: BodyId) -> Option<(&mut Mind, BodyPart)> {
        let device = self.device_bodies.get(&body)?;
        let mind = self.devices.get_mut(device)?.snake.as_mut()?;
        let part = mind.body_parts.iter().find(|(own, _)| *own == body)?.1;
        Some((mind, part))
    }

    /// Online nothing tells the others that a snake was hurt, so there it never dies.
    pub(crate) fn hurt_the_snake(&mut self, device: u64, own: Damage, side: Side) -> bool {
        let statics = self.statics(side);
        let has_control = own.damager.is_none_or(|damager| self.fighters[damager].controller.has_control);
        let Some(mind) = self.devices.get_mut(&device).and_then(|device| device.snake.as_mut()) else { return false };
        if !has_control && own.dmg_type != DamageType::LocalDamage {
            return false;
        }
        let is_hurt = mind.health_handler.lose(own.damage, mind.is_dead, &statics).is_some();
        mind.is_dead |= is_hurt && !statics.is_network_match && mind.health_handler.health <= 0.0;
        is_hurt
    }

    pub(crate) fn pass_the_late_update_of_the_snakes(&mut self) {
        for mind in self.devices.values_mut().filter_map(|device| device.snake.as_mut()) {
            mind.body_parts.iter_mut().for_each(|(_, part)| part.late_update(&mind.health_handler));
        }
    }

    pub(crate) fn guide_the_snake(&mut self, stage: &mut Stage, id: u64, seconds: f32) {
        let Some(mut mind) = self.devices.get_mut(&id).and_then(|device| device.snake.take()) else { return };
        mind.health_handler.pass(seconds);
        SnakeAI::update(self, stage, (id, &mut mind), seconds);
        if let Some(device) = self.devices.get_mut(&id) {
            device.snake = Some(mind);
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part, Snake, Tree, UnityRandom};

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
        let parts =
            vec![Part::Lives { health: HEALTH, since_damage: 0.0, has_weakness: true }, Part::Flesh { softness: 1.0 }];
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
        let mut mind =
            Mind::new(&snake, &tree, &[Some(0)], (&mut Luck::of(|_, [least, _]| least), &mut UnityRandom::new(0)));
        let mut weakness_at = |health: f32| {
            mind.health_handler.health = health;
            mind.body_parts[0].1.late_update(&mind.health_handler);
            mind.body_parts[0].1.weakness
        };
        assert_eq!([HEALTH, 20.0, 0.0].map(&mut weakness_at), [1.0, 1.5, 0.5]);
    }
}

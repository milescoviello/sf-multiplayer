use sf_maps::{Part, Snake, Tree};
use sf_physics::math::Vec3;
use sf_physics::script::{cos, direction, distance};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::Stage;

use crate::anatomy::Limb;
use crate::fighter::Brawl;

const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
const DOWN: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone, Debug)]
pub struct Mind {
    pub health: f32,
    full_health: f32,
    pub(crate) weakness: f32,
    pub is_dead: bool,
    pub target: Option<usize>,
    settings: Snake,
    head: Option<BodyId>,
    segments: Vec<BodyId>,
    flesh: Vec<(BodyId, f32)>,
    pub(crate) torso: Option<BodyId>,
    since_damage: f32,
    age: f32,
    chased: f32,
    near: f32,
    offset: f32,
    speed: f32,
    pace: f32,
}

fn accelerate(scene: &mut Scene, body: BodyId, by: Vec3) {
    scene.bodies[body].shove(by, Push::Acceleration);
}

impl Mind {
    pub fn new(snake: &Snake, tree: &Tree, bodies: &[Option<BodyId>], random: &mut fastrand::Rng) -> Self {
        let body = |node: &u32| bodies.get(*node as usize).copied().flatten();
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
            target: None,
            settings: snake.clone(),
            head: snake.head.as_ref().and_then(body),
            segments: snake.segments.iter().filter_map(body).collect(),
            flesh: flesh.collect(),
            torso: parts().find(|(_, part)| matches!(part, Part::Torso)).and_then(|(body, _)| body),
            since_damage: 0.0,
            age: 0.0,
            chased: 0.0,
            near: 0.0,
            offset: random.u8(0..10).into(),
            speed: snake.speed * (0.9 + random.f32() * 0.2),
            pace: 0.25 + random.f32() * 1.75,
        }
    }

    /// Snakes differ in rhythm and pace by chance, which a recording of the game can only be compared without.
    pub fn calm(&mut self) {
        (self.offset, self.pace, self.speed) = (0.0, 1.0, self.settings.speed);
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
        if self.is_dead || self.health <= 0.0 || self.age < SAFE_FOR {
            return false;
        }
        self.health -= damage;
        if self.since_damage > BETWEEN_WINCES {
            self.since_damage = 0.0;
        }
        true
    }

    fn wriggle(&self, scene: &mut Scene, clock: f32, seconds: f32) {
        let time = f64::from(clock) + f64::from(self.offset);
        for (index, segment) in self.segments.iter().enumerate() {
            let phase = time * -15.0 * f64::from(self.pace) + index as f64;
            accelerate(scene, *segment, UP * (cos(phase as f32) - 0.3) * seconds * 3000.0);
            accelerate(scene, *segment, DOWN * self.settings.gravity);
        }
    }

    fn wander(&self, scene: &mut Scene, head: BodyId, clock: f32, seconds: f32) {
        let (clock, offset) = (f64::from(clock), f64::from(self.offset));
        let across = cos((-(clock + offset) * f64::from(self.pace)) as f32);
        let up = cos((clock + 100.0 + offset) as f32);
        accelerate(scene, head, FORWARD * across * seconds * 4000.0);
        accelerate(scene, head, UP * seconds * (up + 1.0) * self.speed * 0.3);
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
        const WAKES_AFTER: f32 = 0.5;
        const BORED_AFTER: f32 = 1.0;
        const FARTHEST_SIGHT: f32 = 100.0;
        let Some(device) = self.devices.get_mut(&id) else { return };
        let Some(mut mind) = device.snake.take() else { return };
        let clock = self.clock as f32;
        mind.age += seconds;
        mind.since_damage += seconds;
        mind.weaken();
        if let Some(head) = mind.head.filter(|_| mind.age >= WAKES_AFTER && !mind.is_dead) {
            if mind.chased > BORED_AFTER {
                (mind.chased, mind.target) = (0.0, None);
            }
            mind.wriggle(&mut stage.scene, clock, seconds);
            let target = mind.target.filter(|target| self.fighters.get(*target).is_some_and(|own| !own.is_dead));
            if let Some(target) = target {
                mind.chased += seconds;
                self.chase(stage, &mut mind, head, target, seconds);
            } else {
                mind.wander(&mut stage.scene, head, clock, seconds);
                let at = stage.scene.bodies[head].pose().position;
                let sight = mind.settings.sight.min(FARTHEST_SIGHT);
                mind.target = self.nearest_fighter(&stage.scene, at, sight).filter(|_| self.makes_shared_things);
            }
        }
        if let Some(device) = self.devices.get_mut(&id) {
            device.snake = Some(mind);
        }
    }

    fn nearest_fighter(&self, scene: &Scene, from: Vec3, sight: f32) -> Option<usize> {
        let alive = self.fighters.iter().enumerate().filter(|(_, own)| !own.is_dead && !own.bodies.is_empty());
        let to_hip = |bodies: &[BodyId]| distance(from, scene.bodies[bodies[Limb::Hip as usize]].pose().position);
        let near = alive.map(|(index, own)| (index, to_hip(&own.bodies))).filter(|(_, away)| *away < sight);
        near.min_by(|(_, one), (_, other)| one.total_cmp(other)).map(|(index, _)| index)
    }

    fn chase(&mut self, stage: &mut Stage, mind: &mut Mind, head: BodyId, target: usize, seconds: f32) {
        const PULL: f32 = 60_000.0;
        const BITES_AFTER: f32 = 0.4;
        const BITE: f32 = 5.0;
        let scene = &mut stage.scene;
        let hip = self.fighters[target].bodies[Limb::Hip as usize];
        let (at, there) = (scene.bodies[head].pose().position, scene.bodies[hip].pose().position);
        if there.z < at.z {
            accelerate(scene, head, FORWARD * seconds * -mind.speed);
        }
        if there.z > at.z {
            accelerate(scene, head, FORWARD * seconds * mind.speed);
        }
        if there.y > at.y {
            accelerate(scene, head, UP * seconds * mind.speed * 0.5);
        }
        let Snake { reach, pull, pull_down, bite, .. } = mind.settings;
        let (away, toward) = (distance(at, there), direction(at - there));
        if away >= reach + 0.5 {
            if mind.near > 0.0 {
                mind.near -= seconds;
            }
            return;
        }
        if away < reach {
            accelerate(scene, hip, toward * pull * seconds * PULL * 0.5);
            accelerate(scene, hip, DOWN * seconds * PULL * pull_down * 0.5);
        }
        mind.near += seconds;
        if mind.near > BITES_AFTER && !self.fighters[target].is_moved_elsewhere() {
            mind.near = 0.0;
            scene.bodies[hip].shove(toward * -250.0 * pull.abs() * 0.5, Push::Velocity);
            scene.bodies[head].shove(toward * -50.0 * pull.abs() * 0.5, Push::Velocity);
            let damage = BITE * bite;
            self.hurt_by_nobody(target, damage);
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part, Snake, Tree};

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
        let mut mind = Mind::new(&snake, &tree, &[None], &mut fastrand::Rng::with_seed(0));
        let mut weakness_at = |health: f32| {
            mind.health = health;
            mind.weaken();
            mind.weakness
        };
        assert_eq!([HEALTH, 20.0, 0.0].map(&mut weakness_at), [1.0, 1.5, 0.5]);
    }
}

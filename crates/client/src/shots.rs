use std::collections::HashMap;

use fastrand::Rng;
use glam::{Affine3A, Mat3A, Quat, Vec3};
use sf_characters::{Bullet, BulletState, Burst, BurstKind, Source, Volley};
use sf_maps::draw::{
    Flight, Node, Pictures, Scene, Shot, ShotAnimation, ShotComponent, ShotEvent, ShotEventAction, ShotEvents,
};
use sf_maps::{AnimationType, Call, Curve};
use sf_physics::math::{self, Vec3 as PhysicsVec3, vec3 as physics_vec3};
use sf_stage::{AnimationTarget, CodeAnimation, Frame, Property, Spin};

use crate::line::Stroke;
use crate::noises::{Hum, Noise, Sounding};
use crate::particles::{Emitter, Obstacles};
use crate::place::turned_along;
use crate::sight::{Seen, Sight};
use crate::weapons::{Model, Thing};

const NOT_A_DEVICE: u64 = 1 << 62;
const LEFT_BEHIND_BY_A_HIT: &str = "RemoveParticles";

struct Kind {
    sight: Sight,
    flights: Vec<Flight>,
    bursts: Vec<Option<usize>>,
    ends_with_a_hit: Vec<usize>,
    events: Vec<ShotEvents>,
    parted: Vec<bool>,
    animations: Vec<Option<ShotAnimation>>,
    spins: Vec<(usize, [f32; 3])>,
    drawables: Vec<usize>,
    drawable_enabled: Vec<bool>,
    active: Vec<bool>,
    particles: Vec<usize>,
    particles_enabled: Vec<bool>,
    locals: Vec<Affine3A>,
    stays_without_bullets: f32,
}

struct Flying {
    age: f32,
    volley: u64,
    source: Source,
    root: Affine3A,
    size: Vec3,
    bullets: Vec<Bullet>,
    seen: Seen,
    world: Vec<Affine3A>,
    active: Vec<bool>,
    drawable_enabled: Vec<bool>,
    particles_enabled: Vec<bool>,
    locals: Vec<Affine3A>,
    animations: Vec<Option<CodeAnimation>>,
    spins: Vec<(usize, Spin, math::Quat)>,
    pending_plays: Vec<usize>,
    freed: Vec<(usize, Affine3A)>,
    freed_for: f32,
    random: Rng,
}

fn is_active(parents: &[Option<usize>], states: &[bool], node: usize) -> bool {
    std::iter::successors(Some(node), |node| parents[*node]).all(|node| states[node])
}

struct ShotAnimationTarget<'a> {
    kind: &'a Kind,
    flying: &'a mut Flying,
    node: usize,
    frame: Frame,
}

impl AnimationTarget for ShotAnimationTarget<'_> {
    fn has_rect_transform(&self) -> bool {
        false
    }

    fn get(&self, which: Property) -> PhysicsVec3 {
        let animated = match which {
            Property::LocalPosition | Property::AnchoredPosition => AnimationType::Position,
            _ => AnimationType::Scale,
        };
        let value = property(&self.flying.locals[self.node], animated);
        physics_vec3(value.x, value.y, value.z)
    }

    fn set(&mut self, which: Property, to: PhysicsVec3) {
        let animated = match which {
            Property::LocalPosition | Property::AnchoredPosition => AnimationType::Position,
            _ => AnimationType::Scale,
        };
        set_property(&mut self.flying.locals[self.node], animated, Vec3::new(to.x, to.y, to.z));
    }

    fn set_active(&mut self, on: bool) {
        let event =
            ShotEvent { node: self.node, component: ShotComponent::Other, action: ShotEventAction::SetActive(on) };
        self.flying.apply_event(self.kind, event, self.frame);
    }

    fn invoke(&mut self, _: &[Call]) {
        let own = self.kind.animations[self.node].as_ref();
        for event in own.iter().flat_map(|own| &own.on_end) {
            self.flying.apply_event(self.kind, *event, self.frame);
        }
    }
}

fn property(local: &Affine3A, animated: AnimationType) -> Vec3 {
    let (scale, _, position) = local.to_scale_rotation_translation();
    match animated {
        AnimationType::Scale => scale,
        AnimationType::Position => position,
    }
}

fn set_property(local: &mut Affine3A, animated: AnimationType, to: Vec3) {
    match animated {
        AnimationType::Scale => {
            let (_, rotation, _) = local.to_scale_rotation_translation();
            local.matrix3 = Mat3A::from_quat(rotation) * Mat3A::from_diagonal(to);
        }
        AnimationType::Position => local.translation = to.into(),
    }
}

fn reset_animation(kind: &Kind, local: &mut Affine3A, index: usize) {
    let Some(animation) = &kind.animations[index] else { return };
    let (scale, _, position) = kind.locals[index].to_scale_rotation_translation();
    let base = if animation.own.animates == AnimationType::Scale { scale } else { position };
    set_property(local, animation.own.animates, base);
}

pub struct Shots {
    kinds: HashMap<Source, Kind>,
    gravity: f32,
    flying: Vec<Flying>,
    random: Rng,
    noises: Vec<Sounding>,
    last_seen: u64,
    pub sparks: usize,
}

fn drawn_turn(turn: math::Quat) -> Quat {
    Quat::from_xyzw(turn.x, turn.y, turn.z, turn.w)
}

fn start_to_spin(kind: &Kind, node: usize, degrees_per_second: [f32; 3]) -> (usize, Spin, math::Quat) {
    let (_, turn, _) = kind.locals[node].to_scale_rotation_translation();
    let [x, y, z, w] = turn.to_array();
    (node, Spin::start(degrees_per_second, [0.0; 2], &Curve::default()), math::Quat { x, y, z, w })
}

fn place(bullet: &Bullet) -> Affine3A {
    Affine3A::from_rotation_translation(drawn_turn(bullet.turn), Vec3::from_array(bullet.at.to_array()))
}

fn part_scene(scene: &Scene, node: usize) -> Scene {
    let mut own = scene.copy_of(node);
    own.drawables.retain(|drawable| drawable.node == 0);
    own.nodes.truncate(1);
    own.nodes[0] = Node { active: true, scale: [1.0; 3], ..own.nodes[0].clone() };
    own.drawables.iter_mut().for_each(|drawable| drawable.enabled = true);
    own
}

fn needs_parts(shot: &Shot, flight: usize) -> bool {
    let root = shot.flights[flight].node;
    let has_events = shot.events.get(flight).is_some_and(|events| !events.hit.is_empty() || !events.bounce.is_empty());
    let is_below = |node: usize| {
        std::iter::successors(Some(node), |node: &usize| shot.scene.nodes[*node].parent).any(|above| above == root)
    };
    let has_animation = shot.animations.iter().enumerate().any(|(node, own)| own.is_some() && is_below(node));
    has_events || has_animation || shot.spins.iter().any(|(node, _)| is_below(*node))
}

pub fn shot_part_models(source: Source, shot: &Shot, flight: usize) -> Vec<(Model, Scene)> {
    let Some(own) = shot.flights.get(flight) else { return vec![] };
    if !needs_parts(shot, flight) {
        return vec![(Model::Shot { source, flight: flight as u8 }, shot.scene.copy_of(own.node))];
    }
    let is_under = |node: usize| {
        std::iter::successors(Some(node), |node: &usize| shot.scene.nodes[*node].parent).any(|above| above == own.node)
    };
    shot.scene
        .drawables
        .iter()
        .filter(|drawable| is_under(drawable.node))
        .map(|drawable| {
            let model = Model::Part { of: Thing::Made(source), node: drawable.node as u16 };
            (model, part_scene(&shot.scene, drawable.node))
        })
        .collect()
}

pub fn volleys<'a>(shots: &'a [Option<Shot>], pictures: &'a Pictures) -> impl Iterator<Item = (Source, &'a Shot)> {
    let shots = shots.iter().enumerate().filter_map(|(weapon, shot)| Some((Source::Shot(weapon), shot.as_ref()?)));
    let effects = pictures.effects.iter().enumerate().map(|(effect, shot)| (Source::Effect(effect), shot));
    shots.chain(effects).filter(|(_, shot)| !shot.flights.is_empty())
}

impl Kind {
    fn new(shot: &Shot, first_spark: usize) -> Self {
        let nodes = &shot.scene.nodes;
        let first_child = |node: usize| nodes.iter().position(|data| data.parent == Some(node));
        let is_left = |node: &usize| nodes[*node].scripts.iter().any(|name| &**name == LEFT_BEHIND_BY_A_HIT);
        Self {
            bursts: shot.flights.iter().map(|flight| first_child(flight.node)).collect(),
            flights: shot.flights.clone(),
            ends_with_a_hit: (0..nodes.len()).filter(is_left).collect(),
            events: shot.events.clone(),
            parted: (0..shot.flights.len()).map(|flight| needs_parts(shot, flight)).collect(),
            animations: shot.animations.clone(),
            spins: shot.spins.clone(),
            drawables: shot.scene.drawables.iter().map(|drawable| drawable.node).collect(),
            drawable_enabled: shot.scene.drawables.iter().map(|drawable| drawable.enabled).collect(),
            active: nodes.iter().map(|node| node.active).collect(),
            particles: shot.scene.particles.iter().map(|particles| particles.node).collect(),
            particles_enabled: vec![true; shot.scene.particles.len()],
            locals: nodes
                .iter()
                .map(|node| {
                    let turn = Quat::from_array(node.rotation);
                    Affine3A::from_scale_rotation_translation(node.scale.into(), turn, Vec3::from(node.position))
                })
                .collect(),
            stays_without_bullets: if shot.flights.iter().any(|flight| flight.node == 0) { 0.0 } else { shot.seconds },
            sight: Sight::new(&shot.scene, first_spark),
        }
    }

    fn bullet_of(&self, node: usize) -> Option<usize> {
        self.flights.iter().position(|flight| self.sight.is_under(node, flight.node))
    }

    fn is_gone(&self, node: usize, bullets: &[Bullet], flying: &Flying) -> bool {
        if flying.freed.iter().any(|(own, _)| *own == node) {
            return flying.freed_for < 0.0;
        }
        if !is_active(&self.sight.parents, &flying.active, node) {
            return true;
        }
        let Some(bullet) = self.bullet_of(node).map(|index| &bullets[index]) else { return false };
        let ended = || self.ends_with_a_hit.iter().any(|above| self.sight.is_under(node, *above));
        bullet.state == BulletState::Gone || (bullet.burst_toward.is_some() && ended())
    }

    fn scale_of(&self, node: usize, locals: &[Affine3A]) -> Vec3 {
        let with_what_is_above = std::iter::successors(Some(node), |node| self.sight.parents[*node]);
        with_what_is_above.map(|node| locals[node].to_scale_rotation_translation().0).product()
    }

    fn born(&self, (root, size): (Affine3A, Vec3)) -> Vec<Affine3A> {
        let at_the_muzzle = root * Affine3A::from_scale(size);
        self.sight.placed.changed(|node, placed| if node == 0 { at_the_muzzle * placed } else { placed })
    }

    fn world(&self, (root, size): (Affine3A, Vec3), bullets: &[Bullet], locals: &[Affine3A]) -> Vec<Affine3A> {
        self.sight.placed.changed_with_locals(locals, |node, mut placed| {
            if node == 0 {
                placed = root * Affine3A::from_scale(size) * placed;
            }
            if let Some(index) = self.flights.iter().position(|flight| flight.node == node) {
                placed = place(&bullets[index]) * Affine3A::from_scale(size * self.scale_of(node, locals));
            }
            if let Some(index) = self.bursts.iter().position(|burst| *burst == Some(node)) {
                let (scale, turn, _) = placed.to_scale_rotation_translation();
                let turn = bullets[index].burst_toward.map_or(turn, turned_along);
                let (own_scale, ..) = locals[node].to_scale_rotation_translation();
                let scale = bullets[index].collision.scale_of_its_look().map_or(scale, |look| scale / own_scale * look);
                placed.matrix3 = Mat3A::from_quat(turn) * Mat3A::from_diagonal(scale);
            }
            placed
        })
    }
}

impl Shots {
    pub fn new(shots: &[Option<Shot>], pictures: &Pictures, gravity: f32) -> Self {
        let mut sparks = 0;
        let kinds = volleys(shots, pictures).map(|(source, shot)| {
            let first = sparks;
            sparks += shot.scene.particles.len();
            (source, Kind::new(shot, first))
        });
        let kinds = kinds.collect();
        Self { kinds, gravity, flying: Vec::new(), random: Rng::new(), noises: Vec::new(), last_seen: 0, sparks }
    }

    pub fn clear(&mut self) {
        self.flying.clear();
    }

    fn begin(&mut self, volley: &Volley, now: f32) {
        let Some(kind) = self.kinds.get(&volley.source) else { return };
        let q = volley.root.rotation;
        let turn = Quat::from_xyzw(q.x, q.y, q.z, q.w);
        let [root, muzzle] = [volley.root.position, volley.made_at]
            .map(|at| Affine3A::from_rotation_translation(turn, Vec3::from_array(at.to_array())));
        let active = kind.active.clone();
        let locals = kind.locals.clone();
        let size = Vec3::from_array(volley.size.to_array());
        let world = kind.world((root, size), &volley.bullets, &locals);
        let mut seen = kind.sight.begin(&world, self.gravity, &mut self.random);
        if let Some(clip) = volley.clip_at_the_start {
            kind.sight.start_with(&mut seen, clip);
        }
        seen.lengthen_the_trails(&kind.sight, &kind.born((muzzle, size)), now);
        let (id, source, bullets) = (volley.id, volley.source, volley.bullets.clone());
        let (drawable_enabled, particles_enabled) = (kind.drawable_enabled.clone(), kind.particles_enabled.clone());
        let mut flying = Flying {
            age: 0.0,
            volley: id,
            source,
            root,
            size,
            bullets,
            seen,
            world,
            active,
            drawable_enabled,
            particles_enabled,
            locals,
            animations: vec![None; kind.animations.len()],
            spins: kind.spins.iter().map(|(node, toward)| start_to_spin(kind, *node, *toward)).collect(),
            pending_plays: vec![],
            freed: vec![],
            freed_for: 0.0,
            random: self.random.fork(),
        };
        for (index, own) in kind.animations.iter().enumerate() {
            let Some(own) = own else { continue };
            let settings = own.own.clone();
            let active_here = is_active(&kind.sight.parents, &flying.active, index);
            let mut between = |[low, high]: [f32; 2]| low + (high - low) * flying.random.f32();
            let drawn = [own.random_value.map_or(1.0, &mut between), between([0.0, settings.random_duration])];
            let animation = {
                let mut target = ShotAnimationTarget { kind, flying: &mut flying, node: index, frame: Frame::of(0.0) };
                let mut animation = CodeAnimation::awake(&settings, drawn, &mut target);
                if own.enabled && active_here {
                    animation.on_enable(Frame::of(0.0), &mut target);
                }
                animation
            };
            flying.animations[index] = Some(animation);
        }
        self.flying.push(flying);
    }

    pub fn follow(&mut self, volleys: &[Volley], bursts: &[Burst], [seconds, now]: [f32; 2], obstacles: &Obstacles) {
        self.flying.retain_mut(|flying| {
            flying.age += seconds;
            if let Some(own) = volleys.iter().find(|volley| volley.id == flying.volley) {
                flying.bullets.clone_from(&own.bullets);
                flying.size = Vec3::from_array(own.size.to_array());
                return true;
            }
            flying.bullets.iter_mut().for_each(|bullet| bullet.state = BulletState::Gone);
            let stays = self.kinds.get(&flying.source).map_or(0.0, |kind| kind.stays_without_bullets);
            flying.age < stays || flying.freed_for > 0.0
        });
        let last = self.last_seen;
        for volley in volleys.iter().filter(|volley| volley.id > last) {
            self.begin(volley, now);
            self.last_seen = volley.id;
        }
        let frame = Frame::of(seconds);
        for burst in bursts {
            if let Source::Shot(weapon) = burst.source {
                let noise = Noise::Hit { weapon: weapon as u8, after_seconds: burst.after_seconds, heard: burst.heard };
                self.noises.push(Sounding { by: None, noise });
            }
            let flying = self.flying.iter_mut().find(|flying| flying.volley == burst.volley);
            if let Some((flying, kind)) = flying.zip(self.kinds.get(&burst.source)) {
                flying.burst(kind, burst, frame);
            }
        }
        for flying in &mut self.flying {
            let Some(kind) = self.kinds.get(&flying.source) else { continue };
            flying.step(kind, frame, obstacles);
            flying.seen.lengthen_the_trails(&kind.sight, &flying.world, now);
        }
    }

    pub fn hear(&mut self, volley: u64, clip: usize) {
        let Some(flying) = self.flying.iter_mut().find(|flying| flying.volley == volley) else { return };
        let Some(kind) = self.kinds.get(&flying.source) else { return };
        kind.sight.play_a_late_clip(&mut flying.seen, NOT_A_DEVICE | volley, clip);
    }

    pub fn take_noises(&mut self) -> Vec<Sounding> {
        std::mem::take(&mut self.noises)
    }

    fn each(&self) -> impl Iterator<Item = (&Kind, &Flying)> {
        self.flying.iter().filter_map(|flying| Some((self.kinds.get(&flying.source)?, flying)))
    }

    pub fn hums(&self) -> impl Iterator<Item = Hum> {
        self.each().flat_map(|(kind, flying)| {
            let hums = kind.sight.hums(&flying.seen, NOT_A_DEVICE | flying.volley, |node| {
                is_active(&kind.sight.parents, &flying.active, node)
            });
            hums.map(|(_, hum)| hum)
        })
    }

    pub fn models(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        self.each().flat_map(|(kind, flying)| {
            let mut models = Vec::new();
            for (flight, bullet) in flying.bullets.iter().enumerate() {
                if bullet.state == BulletState::Gone {
                    continue;
                }
                if !kind.parted[flight] {
                    let node = kind.flights[flight].node;
                    if !kind.is_gone(node, &flying.bullets, flying) {
                        let model = Model::Shot { source: flying.source, flight: flight as u8 };
                        models.push((model, place(bullet) * Affine3A::from_scale(flying.size)));
                    }
                    continue;
                }
                for (index, node) in kind.drawables.iter().enumerate() {
                    if kind.bullet_of(*node) != Some(flight)
                        || !is_active(&kind.sight.parents, &flying.active, *node)
                        || !flying.drawable_enabled[index]
                        || kind.is_gone(*node, &flying.bullets, flying)
                    {
                        continue;
                    }
                    let model = Model::Part { of: Thing::Made(flying.source), node: *node as u16 };
                    models.push((model, flying.world[*node]));
                }
            }
            models
        })
    }

    pub fn emitters(&self) -> impl Iterator<Item = (usize, &Emitter)> {
        self.each().flat_map(|(kind, flying)| {
            kind.sight.emitters(&flying.seen, |node| {
                is_active(&kind.sight.parents, &flying.active, node) && !kind.is_gone(node, &flying.bullets, flying)
            })
        })
    }

    pub fn ribbons(&self) -> impl Iterator<Item = Stroke<'_>> {
        self.each().flat_map(|(kind, flying)| {
            kind.sight.ribbons(&flying.seen, |node| !kind.is_gone(node, &flying.bullets, flying))
        })
    }
}

impl Flying {
    fn with_animation(
        &mut self,
        kind: &Kind,
        index: usize,
        frame: Frame,
        act: impl FnOnce(&mut CodeAnimation, &mut ShotAnimationTarget<'_>),
    ) {
        if let Some(mut animation) = self.animations[index].take() {
            let mut target = ShotAnimationTarget { kind, flying: self, node: index, frame };
            act(&mut animation, &mut target);
            if !is_active(&kind.sight.parents, &target.flying.active, index) {
                animation.on_disable(&mut target);
            }
            self.animations[index] = Some(animation);
            while let Some(pending) = self.pending_plays.iter().position(|pending| *pending == index) {
                self.pending_plays.remove(pending);
                self.play_animation(kind, index, frame);
            }
        }
    }

    fn enable_animation(&mut self, kind: &Kind, index: usize, frame: Frame) {
        if !is_active(&kind.sight.parents, &self.active, index) {
            return;
        }
        self.with_animation(kind, index, frame, |animation, target| animation.on_enable(frame, target));
    }

    fn disable_animation(&mut self, kind: &Kind, index: usize, frame: Frame) {
        self.with_animation(kind, index, frame, |animation, target| animation.on_disable(target));
    }

    fn play_animation(&mut self, kind: &Kind, index: usize, frame: Frame) {
        if self.animations[index].is_none() {
            self.pending_plays.push(index);
            return;
        }
        if !is_active(&kind.sight.parents, &self.active, index) {
            return;
        }
        self.with_animation(kind, index, frame, |animation, target| animation.play(frame, target, true));
    }

    fn burst(&mut self, kind: &Kind, burst: &Burst, frame: Frame) {
        let bullet = &mut self.bullets[burst.bullet];
        if matches!(bullet.state, BulletState::Gone) {
            bullet.at = burst.at;
        }
        let own = &kind.events[burst.bullet];
        let events = match burst.kind {
            BurstKind::Hit => own.hit.as_slice(),
            BurstKind::Bounce => own.bounce.as_slice(),
            BurstKind::Neither => &[],
        };
        for event in events {
            self.apply_event(kind, *event, frame);
        }
        let hangs_on_the_bullet = |node: usize| kind.sight.parents[node] == Some(kind.flights[burst.bullet].node);
        let is_free = |node: usize| self.freed.iter().any(|(own, _)| *own == node);
        let first_child = (0..kind.sight.parents.len()).find(|node| hangs_on_the_bullet(*node) && !is_free(*node));
        if let Some(spark) = first_child {
            let plays = |node| kind.sight.is_under(node, spark) && is_active(&kind.sight.parents, &self.active, node);
            self.seen.play(&kind.sight, plays);
        }
    }

    fn set_active_event(&mut self, kind: &Kind, event: ShotEvent, on: bool, frame: Frame) {
        self.active[event.node] = on;
        for index in 0..self.animations.len() {
            if !kind.sight.is_under(index, event.node) {
                continue;
            }
            if on {
                self.enable_animation(kind, index, frame);
            } else {
                self.disable_animation(kind, index, frame);
            }
        }
        for (index, node) in kind.particles.iter().enumerate() {
            if !kind.sight.is_under(*node, event.node) {
                continue;
            }
            if let Some(emitter) = self.seen.emitter(&kind.sight, *node) {
                if on && self.particles_enabled[index] {
                    emitter.play();
                } else if !on {
                    emitter.stop();
                }
            }
        }
    }

    fn set_enabled_event(&mut self, kind: &Kind, event: ShotEvent, on: bool, frame: Frame) {
        if matches!(event.component, ShotComponent::Renderer | ShotComponent::Other) {
            for (index, node) in kind.drawables.iter().enumerate() {
                if *node == event.node {
                    self.drawable_enabled[index] = on;
                }
            }
        }
        if event.component == ShotComponent::Particles
            && let Some(index) = kind.particles.iter().position(|node| *node == event.node)
        {
            self.particles_enabled[index] = on;
            if let Some(emitter) = self.seen.emitter(&kind.sight, event.node) {
                if on { emitter.play() } else { emitter.stop() }
            }
        }
        if event.component == ShotComponent::Animation {
            if on {
                self.enable_animation(kind, event.node, frame);
            } else {
                reset_animation(kind, &mut self.locals[event.node], event.node);
            }
        }
    }

    fn apply_event(&mut self, kind: &Kind, event: ShotEvent, frame: Frame) {
        match event.action {
            ShotEventAction::SetActive(on) => self.set_active_event(kind, event, on, frame),
            ShotEventAction::SetEnabled(on) => self.set_enabled_event(kind, event, on, frame),
            ShotEventAction::Play | ShotEventAction::Go => self.play_event(kind, event, frame),
            ShotEventAction::Stop => {
                if matches!(event.component, ShotComponent::Particles | ShotComponent::Other) {
                    self.seen.stop_emitting(&kind.sight, |node| kind.sight.is_under(node, event.node));
                }
            }
            ShotEventAction::Shake => {}
        }
    }

    fn play_event(&mut self, kind: &Kind, event: ShotEvent, frame: Frame) {
        match event.component {
            ShotComponent::Particles | ShotComponent::Other => {
                self.seen.play(&kind.sight, |node| node == event.node);
            }
            ShotComponent::Animation => self.play_animation(kind, event.node, frame),
            ShotComponent::SetParticlesFree => self.set_the_particles_free(kind, event.node),
            ShotComponent::PlayMoves => {
                self.seen.play(&kind.sight, |node| kind.sight.is_under(node, event.node));
                for index in 0..self.animations.len() {
                    if kind.sight.is_under(index, event.node) {
                        self.play_animation(kind, index, frame);
                    }
                }
            }
            _ => {}
        }
    }

    fn set_the_particles_free(&mut self, kind: &Kind, node: usize) {
        const SECONDS: f32 = 5.0;
        const STAYS_WITH_THE_SHOT: &str = "RemovePart";
        let mut as_they_flew = self.bullets.clone();
        for bullet in &mut as_they_flew {
            bullet.burst_toward = None;
        }
        let world = kind.world((self.root, self.size), &as_they_flew, &self.locals);
        let goes_free = |own: &&usize| kind.sight.is_under(**own, node) && !kind.sight.runs(STAYS_WITH_THE_SHOT, **own);
        let below = kind.particles.iter().filter(goes_free);
        self.freed = below.map(|own| (*own, world[*own])).collect();
        self.freed_for = SECONDS;
    }

    fn step(&mut self, kind: &Kind, frame: Frame, obstacles: &Obstacles) {
        self.freed_for -= frame.seconds;
        for index in 0..self.animations.len() {
            self.with_animation(kind, index, frame, |animation, target| {
                animation.begin_a_frame(frame.seconds);
                animation.after_the_updates(frame, target);
                animation.end_of_frame(frame, target);
            });
        }
        for (node, spin, turn) in self.spins.iter_mut().filter(|_| self.age > 0.0) {
            *turn = spin.turn(*turn, frame.seconds, None);
            let (scale, _, at) = self.locals[*node].to_scale_rotation_translation();
            self.locals[*node] = Affine3A::from_scale_rotation_translation(scale, drawn_turn(*turn), at);
        }
        let mut world = kind.world((self.root, self.size), &self.bullets, &self.locals);
        self.freed.iter().for_each(|(node, place)| world[*node] = *place);
        self.seen.step(&kind.sight, &world, frame.seconds, obstacles);
        self.world = world;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Mat3A, Quat};
    use sf_characters::puppet::{GUN, puppet};
    use sf_characters::{Brawl, Burst, BurstKind, Source};
    use sf_maps::draw::{
        Drawable, Look, Node, Particles, Pictures, Scene, Shot, ShotAnimation, ShotComponent, ShotEvent,
        ShotEventAction, ShotEvents,
    };
    use sf_maps::{AnimationType, CodeAnimation, Curve, Key, PhysicsSettings};
    use sf_physics::math::{Quat as MathQuat, Transform, vec3};
    use sf_stage::Stage;

    use super::{Shots, place};
    use crate::particles::Obstacles;
    use crate::particles::tests::{billboard, rain};

    #[test]
    fn a_needle_keeps_its_recorded_roll_when_drawn() {
        let mut anatomy = puppet();
        let mut shot = anatomy.armory[0].shot.clone().expect("the gun shoots");
        shot.flights[0].settings.forward.ignore_rotation = true;
        anatomy.bursts = Arc::new(vec![shot]);
        let settings = PhysicsSettings::default();
        let mut stage = Stage::new(&settings);
        let mut brawl = Brawl::new(anatomy);
        brawl.is_fight_on = true;
        assert!(brawl.join(&mut stage, vec3(0.0, 0.0, 0.0)).is_some());
        let root = Transform { position: vec3(0.0, 0.0, 0.0), rotation: MathQuat { x: -1.0, y: 0.0, z: 0.0, w: 0.0 } };
        brawl.make(&mut stage, Source::Effect(0), root, None);
        assert_eq!(brawl.volleys.len(), 1);
        let placed = place(&brawl.volleys[0].bullets[0]);
        let expected = Mat3A::from_quat(Quat::from_xyzw(-1.0, 0.0, 0.0, 0.0));
        let actual = placed.matrix3.to_cols_array();
        let wanted = expected.to_cols_array();
        assert!(actual.iter().zip(wanted).all(|(a, e)| (*a - e).abs() < 1e-6), "{actual:?}");
    }

    fn node(parent: Option<usize>, position: [f32; 3], scale: f32) -> Node {
        Node {
            name: "part".to_owned(),
            parent,
            active: true,
            position,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [scale; 3],
            scripts: vec![],
            layer: 0,
            mass: None,
        }
    }

    fn drawable(node: usize) -> Drawable {
        let (look, materials) = (Look::Mesh(None), vec![]);
        Drawable { node, enabled: true, look, materials, layer: 0, order: 0, place_in_file: 0 }
    }

    fn rises(play_on_awake: bool, on_end: Vec<ShotEvent>) -> ShotAnimation {
        let key = |time| Key { time, value: 3.0 * time, slope_in: 3.0, slope_out: 3.0 };
        let own = CodeAnimation {
            animates: AnimationType::Position,
            looping: true,
            play_on_awake,
            disables_object: false,
            in_real_time: false,
            axes: [false, true, false],
            curve: Curve { keys: vec![key(0.0), key(1.0)] },
            duration: 1.0,
            random_duration: 0.0,
            multiplier: 1.0,
            first_delay: 0.0,
            loops: 0,
            on_end: vec![],
            synced: false,
        };
        ShotAnimation { own, on_end, random_value: None, enabled: true }
    }

    fn shot_of_the_gun() -> sf_characters::Shot {
        puppet().armory[GUN].shot.clone().expect("the gun shoots")
    }

    fn in_flight(scene: Scene, animations: Vec<Option<ShotAnimation>>, on_hit: ShotEvent) -> (Shots, Brawl, Burst) {
        in_flight_as(shot_of_the_gun(), scene, animations, vec![on_hit])
    }

    fn in_flight_as(
        simulated: sf_characters::Shot,
        scene: Scene,
        animations: Vec<Option<ShotAnimation>>,
        hit: Vec<ShotEvent>,
    ) -> (Shots, Brawl, Burst) {
        let mut anatomy = puppet();
        let shot = Shot {
            scene,
            flights: vec![simulated.flights[0].settings],
            events: vec![ShotEvents { hit, bounce: vec![] }],
            animations,
            spins: vec![],
            seconds: 5.0,
            flight_with_the_speaker: None,
        };
        anatomy.bursts = Arc::new(vec![simulated]);
        let mut stage = Stage::new(&PhysicsSettings::default());
        let mut brawl = Brawl::new(anatomy);
        let root = Transform { position: vec3(0.0, 4.0, 6.0), rotation: MathQuat::IDENTITY };
        brawl.make(&mut stage, Source::Effect(0), root, None);
        let hit = Burst {
            volley: brawl.volleys[0].id,
            source: Source::Effect(0),
            bullet: 0,
            at: vec3(0.0, 4.0, 6.0),
            after_seconds: 0.0,
            heard: [None; 2],
            struck: None,
            force_added: None,
            kind: BurstKind::Hit,
        };
        (Shots::new(&[], &Pictures { effects: vec![shot], ..Pictures::default() }, 0.0), brawl, hit)
    }

    fn heights(shots: &Shots) -> Vec<f32> {
        shots.models().map(|(_, at)| at.translation.y).collect()
    }

    fn sizes(shots: &Shots) -> Vec<f32> {
        shots.models().map(|(_, at)| at.matrix3.x_axis.length()).collect()
    }

    fn is_near(found: &[f32], wanted: &[f32]) -> bool {
        found.len() == wanted.len() && found.iter().zip(wanted).all(|(found, wanted)| (found - wanted).abs() < 1e-4)
    }

    #[test]
    fn the_parts_of_a_shot_fly_with_it_and_its_animation_plays_and_ends_as_in_the_game() {
        let nodes = vec![node(None, [0.0; 3], 2.0), node(Some(0), [0.0, 1.0, 0.0], 1.0), node(Some(0), [0.0; 3], 1.0)];
        let scene = Scene { nodes, drawables: vec![drawable(1), drawable(2)], ..Scene::default() };
        let switches =
            |on| ShotEvent { node: 2, component: ShotComponent::Other, action: ShotEventAction::SetActive(on) };
        let animations = vec![None, Some(rises(true, vec![switches(false)])), None];
        let (mut shots, brawl, hit) = in_flight(scene, animations, switches(true));
        shots.follow(&brawl.volleys, &[], [0.5, 0.0], &Obstacles::default());
        assert!(is_near(&heights(&shots), &[4.0 + 2.0 * (1.0 + 3.0 * 0.5), 4.0]), "{:?}", heights(&shots));
        for _ in 0..2 {
            shots.follow(&brawl.volleys, &[], [0.5, 0.0], &Obstacles::default());
            shots.follow(&brawl.volleys, &[], [0.5, 0.0], &Obstacles::default());
            assert_eq!(heights(&shots).len(), 1, "the end of the animation hides the other part");
            shots.follow(&brawl.volleys, &[hit], [0.0, 0.0], &Obstacles::default());
            assert_eq!(heights(&shots).len(), 2, "the hit shows it again");
        }
        shots.follow(&brawl.volleys, &[Burst { kind: BurstKind::Neither, ..hit }], [0.0, 0.0], &Obstacles::default());
        assert_eq!(heights(&shots).len(), 2);
    }

    #[test]
    fn what_bursts_from_a_bullet_that_grows_is_as_large_as_the_bullet_makes_it() {
        let nodes = vec![node(None, [0.0; 3], 1.0), node(Some(0), [0.0; 3], 2.0), node(Some(1), [0.0; 3], 0.5)];
        let scene = Scene { nodes, drawables: vec![drawable(2)], ..Scene::default() };
        let hides = ShotEvent { node: 2, component: ShotComponent::Other, action: ShotEventAction::SetActive(false) };
        let mut grows = shot_of_the_gun();
        let flight = &mut grows.flights[0].settings;
        flight.node = 1;
        (flight.collision.seconds_to_reach_full_damage, flight.collision.hard_damage_scale) = (0.5, true);
        let (mut shots, brawl, _) = in_flight_as(grows, scene, vec![], vec![hides]);
        shots.follow(&brawl.volleys, &[], [0.0, 0.0], &Obstacles::default());
        assert!(is_near(&sizes(&shots), &[2.0]), "{:?}", sizes(&shots));
    }

    #[test]
    fn a_bullet_is_as_large_as_everything_above_it_and_shrinks_with_its_shot() {
        for is_in_parts in [true, false] {
            let nodes = vec![node(None, [0.0; 3], 2.0), node(Some(0), [0.0; 3], 1.0)];
            let scene = Scene { nodes, drawables: vec![drawable(1)], ..Scene::default() };
            let shakes = ShotEvent { node: 1, component: ShotComponent::Other, action: ShotEventAction::Shake };
            let mut needle = shot_of_the_gun();
            needle.flights[0].settings.node = usize::from(is_in_parts);
            let hit = if is_in_parts { vec![shakes] } else { vec![] };
            let (mut shots, mut brawl, _) = in_flight_as(needle, scene, vec![], hit);
            brawl.volleys[0].size = vec3(0.5, 0.5, 0.5);
            shots.follow(&brawl.volleys, &[], [0.0, 0.0], &Obstacles::default());
            let wanted = if is_in_parts { 2.0 * 0.5 } else { 0.5 };
            assert!(is_near(&sizes(&shots), &[wanted]), "{:?}", sizes(&shots));
        }
    }

    #[test]
    fn a_hit_that_plays_the_moves_of_a_part_starts_what_is_below_it_and_not_what_is_above() {
        let nodes = vec![node(None, [0.0; 3], 1.0), node(Some(0), [0.0; 3], 1.0), node(Some(1), [0.0; 3], 1.0)];
        let nodes = [nodes, vec![node(Some(2), [0.0; 3], 1.0)]].concat();
        let scene = Scene { nodes, drawables: vec![drawable(1), drawable(3)], ..Scene::default() };
        let plays = ShotEvent { node: 2, component: ShotComponent::PlayMoves, action: ShotEventAction::Go };
        let animations = vec![None, Some(rises(false, vec![])), None, Some(rises(false, vec![]))];
        let (mut shots, brawl, hit) = in_flight(scene, animations, plays);
        shots.follow(&brawl.volleys, &[], [0.25, 0.0], &Obstacles::default());
        assert!(is_near(&heights(&shots), &[4.0, 4.0]), "{:?}", heights(&shots));
        shots.follow(&brawl.volleys, &[hit], [0.0, 0.0], &Obstacles::default());
        shots.follow(&brawl.volleys, &[], [0.25, 0.0], &Obstacles::default());
        let [above, below] = heights(&shots)[..] else { panic!("two parts are drawn") };
        assert!(is_near(&[above], &[4.0]) && below > 4.5, "{above} {below}");
    }

    #[test]
    fn a_part_that_spins_turns_from_the_frame_after_the_shot() {
        let nodes = vec![node(None, [0.0; 3], 1.0), node(Some(0), [0.0; 3], 1.0), node(Some(1), [0.0, 1.0, 0.0], 1.0)];
        let scene = Scene { nodes, drawables: vec![drawable(2)], ..Scene::default() };
        let shakes = ShotEvent { node: 1, component: ShotComponent::Other, action: ShotEventAction::Shake };
        let (mut shots, brawl, _) = in_flight(scene, vec![], shakes);
        shots.kinds.get_mut(&Source::Effect(0)).expect("the shot").spins = vec![(1, [100.0, 0.0, 0.0])];
        let turned = [0.0_f32, 2.0, 4.0].map(|degrees| 4.0 + degrees.to_radians().cos());
        for height in turned {
            shots.follow(&brawl.volleys, &[], [0.02, 0.0], &Obstacles::default());
            assert!(is_near(&heights(&shots), &[height]), "{:?} for {height}", heights(&shots));
        }
    }

    #[test]
    fn a_hit_that_stops_sparks_lets_those_live_that_fly() {
        let nodes = vec![node(None, [0.0; 3], 1.0), node(Some(0), [0.0; 3], 1.0), node(Some(0), [0.0; 3], 1.0)];
        let particles = vec![Particles { node: 2, system: rain(), look: billboard() }];
        let stops = ShotEvent { node: 2, component: ShotComponent::Particles, action: ShotEventAction::Stop };
        let (mut shots, brawl, hit) = in_flight(Scene { nodes, particles, ..Scene::default() }, vec![], stops);
        let living = |shots: &Shots| shots.emitters().map(|(_, emitter)| emitter.particles.len()).sum::<usize>();
        shots.follow(&brawl.volleys, &[], [0.5, 0.0], &Obstacles::default());
        let before = living(&shots);
        shots.follow(&brawl.volleys, &[hit], [0.1, 0.0], &Obstacles::default());
        shots.follow(&brawl.volleys, &[], [0.1, 0.0], &Obstacles::default());
        assert!(before > 0 && living(&shots) == before, "{before} and then {}", living(&shots));
    }

    #[test]
    fn a_hit_sets_the_sparks_free_but_for_those_that_go_with_the_shot() {
        let goes_with_the_shot = Node { scripts: vec!["RemovePart".into()], ..node(Some(0), [0.0; 3], 1.0) };
        let nodes = vec![node(None, [0.0; 3], 1.0), node(Some(0), [0.0; 3], 1.0), goes_with_the_shot];
        let particles = [1, 2].map(|node| Particles { node, system: rain(), look: billboard() }).to_vec();
        let frees = ShotEvent { node: 0, component: ShotComponent::SetParticlesFree, action: ShotEventAction::Go };
        let (mut shots, brawl, hit) = in_flight(Scene { nodes, particles, ..Scene::default() }, vec![], frees);
        let sparks = |shots: &Shots| shots.emitters().map(|(spark, _)| spark).collect::<Vec<_>>();
        shots.follow(&brawl.volleys, &[], [0.1, 0.0], &Obstacles::default());
        assert_eq!(sparks(&shots), [0, 1]);
        shots.follow(&brawl.volleys, &[hit], [0.1, 0.0], &Obstacles::default());
        shots.follow(&[], &[], [0.1, 0.0], &Obstacles::default());
        assert_eq!(sparks(&shots), [0]);
    }
}

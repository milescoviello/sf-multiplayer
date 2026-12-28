use sf_maps::Tree;
use sf_physics::BodyId;
use sf_physics::math::Transform;
use sf_physics::unity::Object;

use crate::scripts::Script;
use crate::{Added, Stage, object};

pub struct Level {
    pub tree: Tree,
    pub added: Added,
    place: Option<Transform>,
    scripts: Vec<(usize, Script)>,
}

pub struct Moment<'a> {
    pub stage: &'a mut Stage,
    pub tree: &'a mut Tree,
    pub added: &'a mut Added,
    pub place: Option<Transform>,
    pub node: usize,
    pub seconds: f32,
}

impl Level {
    pub fn new(stage: &mut Stage, tree: &Tree, place: Option<Transform>) -> Self {
        let added = stage.load(tree, place);
        let scripts = tree.nodes.iter().enumerate().flat_map(|(node, own)| {
            own.parts.iter().filter_map(move |part| Some((node, Script::of(&tree.nodes, node, part)?)))
        });
        Self { tree: tree.clone(), added, place, scripts: scripts.collect() }
    }

    pub fn step(&mut self, stage: &mut Stage) {
        stage.push();
        self.each(stage, 0.0, Script::before_the_step);
        stage.scene.step();
    }

    pub fn update(&mut self, stage: &mut Stage, frame_seconds: f32) {
        self.each(stage, frame_seconds, Script::update);
    }

    fn each(&mut self, stage: &mut Stage, seconds: f32, act: impl Fn(&mut Script, &mut Moment)) {
        let Self { tree, added, place, scripts } = self;
        for (node, script) in scripts {
            act(script, &mut Moment { stage, tree, added, place: *place, node: *node, seconds });
        }
    }
}

impl Moment<'_> {
    pub fn body(&self) -> Option<BodyId> {
        self.added.bodies[self.node]
    }

    pub fn object(&self) -> Object {
        object(&self.tree.nodes, self.place, self.node)
    }

    pub fn enable_colliders(&mut self) {
        self.stage.enable_colliders(self.tree, self.place, self.added, self.node);
    }
}

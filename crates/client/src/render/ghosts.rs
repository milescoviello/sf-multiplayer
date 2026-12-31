use std::collections::HashMap;

use sf_maps::draw::{Drawable, Ghost, Look, Scene};
use sf_stage::Materials;

use super::pieces::Switched;
use crate::place::Placed;

struct Haunted {
    ghost: Ghost,
    on_material: Option<usize>,
    sprite_material: Option<usize>,
}

pub struct Ghosts {
    platforms: Vec<Haunted>,
    of_nodes: HashMap<usize, usize>,
    pub particles: Vec<(usize, usize)>,
}

impl Ghosts {
    pub fn of(scene: &Scene, placed: &Placed) -> Self {
        let above = |node: usize| std::iter::successors(Some(node), |node| scene.nodes[*node].parent);
        let mut of_nodes = HashMap::new();
        for node in (0..scene.nodes.len()).filter(|node| placed.shown[*node]) {
            let ghost = above(node).find_map(|above| scene.ghosts.iter().position(|ghost| ghost.node == above));
            of_nodes.extend(ghost.map(|ghost| (node, ghost)));
        }
        let platforms = scene.ghosts.iter().enumerate().map(|(index, ghost)| {
            let is_own = |node: usize| of_nodes.get(&node) == Some(&index);
            let drawn = || scene.drawables.iter().filter(|drawable| is_own(drawable.node));
            let first = |drawable: &Drawable| drawable.materials.first().copied().flatten();
            let of_particles = scene.particles.iter().filter(|own| is_own(own.node));
            let renderers = drawn()
                .map(|drawable| (drawable.node, first(drawable)))
                .chain(of_particles.map(|own| (own.node, own.look.material)));
            let sprites = drawn().filter(|drawable| matches!(drawable.look, Look::Sprite(_)));
            Haunted {
                ghost: *ghost,
                on_material: ghost
                    .on_material
                    .or_else(|| renderers.min_by_key(|(node, _)| *node).and_then(|(_, material)| material)),
                sprite_material: sprites.max_by_key(|drawable| drawable.node).map_or(ghost.sprite_material, first),
            }
        });
        let platforms = platforms.collect();
        let particles = scene.particles.iter().filter_map(|own| Some((own.node, *of_nodes.get(&own.node)?)));
        let particles = particles.map(|(node, ghost)| (node, scene.ghosts[ghost].node)).collect();
        Self { platforms, of_nodes, particles }
    }

    pub fn looks_of(&self, drawable: &Drawable) -> Vec<(Option<Switched>, Drawable)> {
        let Some(own) = self.of_nodes.get(&drawable.node).map(|ghost| &self.platforms[*ghost]) else {
            return vec![(None, drawable.clone())];
        };
        let on = if matches!(drawable.look, Look::Sprite(_)) { own.sprite_material } else { own.on_material };
        let with = |material: Option<usize>| {
            let mut switched = drawable.clone();
            switched.materials.iter_mut().take(1).for_each(|own| *own = material);
            switched
        };
        let when = |materials: Materials| Some(Switched { ghost: own.ghost.node, materials });
        vec![
            (when(Materials::Own), drawable.clone()),
            (when(Materials::On), with(on)),
            (when(Materials::Off), with(own.ghost.off_material)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::draw::{Drawable, Ghost, Look, Node, Scene, SpriteLook};
    use sf_stage::Materials;

    use super::Ghosts;
    use crate::place::Placed;

    fn node(parent: Option<usize>, active: bool) -> Node {
        Node {
            name: "part".into(),
            parent,
            active,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: vec![],
            layer: 0,
            mass: None,
        }
    }

    fn drawable(node: usize, look: Look, material: usize) -> Drawable {
        let (enabled, layer, order, place_in_file) = (true, 0, 0, 0);
        Drawable { node, enabled, look, materials: vec![Some(material)], layer, order, place_in_file }
    }

    #[test]
    fn all_of_a_platform_takes_the_material_of_its_first_part_and_its_pictures_keep_theirs() {
        let sprite =
            SpriteLook { sprite: None, color: [1.0; 4], flip: [false; 2], sliced: false, tiled: false, size: [1.0; 2] };
        let (box_, bush) = (drawable(1, Look::Mesh(None), 4), drawable(2, Look::Mesh(None), 5));
        let (face, beside) = (drawable(3, Look::Sprite(sprite), 6), drawable(4, Look::Mesh(None), 7));
        let scene = Scene {
            nodes: vec![
                node(None, true),
                node(Some(0), true),
                node(Some(0), true),
                node(Some(2), true),
                node(None, true),
            ],
            drawables: vec![bush.clone(), box_.clone(), face.clone(), beside.clone()],
            ghosts: vec![Ghost { node: 0, on_material: None, off_material: Some(8), sprite_material: Some(9) }],
            ..Scene::default()
        };
        let ghosts = Ghosts::of(&scene, &Placed::of(&scene));
        let looks = |own: &Drawable| {
            let looks = ghosts.looks_of(own).into_iter();
            looks.map(|(with, own)| (with.map(|with| with.materials), own.materials[0])).collect::<Vec<_>>()
        };
        let switched = |own: usize, on: usize| {
            let when = [Materials::Own, Materials::On, Materials::Off].map(Some);
            when.into_iter().zip([own, on, 8].map(Some)).collect::<Vec<_>>()
        };
        assert_eq!(looks(&box_), switched(4, 4));
        assert_eq!(looks(&bush), switched(5, 4));
        assert_eq!(looks(&face), switched(6, 6));
        assert_eq!(looks(&beside), [(None, Some(7))]);
    }
}

use std::cmp::Ordering;
use std::collections::HashMap;

use sf_maps::draw::Art;
use xxhash_rust::xxh32::xxh32;

const HASH_SEED: u32 = 0x8f37_154b;
const MAIN_TEX: u32 = 0x7d;
const MAIN_TEX_TEXEL_SIZE: u32 = 6;
const NO_NAME: u32 = u32::MAX;
const TEXTURE_2D: u32 = 2;
const VECTOR_AT: u32 = 0x10_0020;
const TEXTURE_AT: u32 = 0x10_0000;

pub const LAST_OPAQUE_QUEUE: u32 = 2500;

#[derive(Clone, Copy, Debug)]
pub struct RenderObjectData {
    pub node: usize,
    pub material_index: usize,
    pub layer: (i16, i16),
    pub queue: u32,
    pub distance: f32,
    pub shader: i32,
    pub material: u32,
    pub mesh: u32,
}

impl RenderObjectData {
    pub fn is_drawn_after_a_canvas(&self, distance: f32) -> bool {
        const LAYER: (i16, i16) = (0, 0);
        const QUEUE: u32 = 3000;
        let place = (self.layer, self.queue).cmp(&(LAYER, QUEUE)).then(self.distance.total_cmp(&distance));
        self.queue > LAST_OPAQUE_QUEUE && place.is_gt()
    }
}

// The engine hands these out as it loads things and draws by them at equal depth, so what lies on top there depends on
// which levels the game loaded before.
#[derive(Default)]
pub struct RuntimeNumbers {
    pub materials: HashMap<usize, (i32, u32)>,
    pub meshes: HashMap<usize, u32>,
    pub textures: HashMap<usize, u32>,
}

impl RuntimeNumbers {
    pub fn in_our_order(art: &Art) -> Self {
        let mut shaders: Vec<&str> = Vec::new();
        let materials = art.materials().iter().enumerate().map(|(index, material)| {
            let shader = shaders.iter().position(|shader| *shader == material.shader).unwrap_or_else(|| {
                shaders.push(&material.shader);
                shaders.len() - 1
            });
            (index, (shader as i32 + 1, index as u32 + 1))
        });
        let count = |things: usize| (0..things).map(|index| (index, index as u32 + 1)).collect();
        Self { materials: materials.collect(), meshes: count(art.meshes().len()), textures: count(art.images().len()) }
    }

    pub fn material(&self, index: usize) -> (i32, u32) {
        self.materials.get(&index).copied().unwrap_or_default()
    }

    pub fn mesh(&self, index: usize) -> u32 {
        self.meshes.get(&index).copied().unwrap_or_default()
    }

    pub fn texture(&self, index: usize) -> u32 {
        self.textures.get(&index).copied().unwrap_or_default()
    }
}

pub fn sprite_properties_hash(texture: u32, [width, height]: [u32; 2]) -> u32 {
    let texel_size = [1.0 / width as f32, 1.0 / height as f32, width as f32, height as f32].map(f32::to_bits);
    let texture = [texture, TEXTURE_2D, 1, 0, NO_NAME, NO_NAME, NO_NAME, NO_NAME];
    let hash = |words: &[u32], seed| xxh32(bytemuck::cast_slice(words), seed);
    let names = hash(&[MAIN_TEX, MAIN_TEX_TEXEL_SIZE], HASH_SEED);
    let places = hash(&[VECTOR_AT, TEXTURE_AT], names);
    hash(&[&texture[..], &texel_size[..]].concat(), places)
}

pub fn front_to_back(a: &RenderObjectData, b: &RenderObjectData) -> Ordering {
    let roughly = |distance: f32| distance.to_bits() >> 24;
    (a.layer, a.queue, roughly(a.distance), a.shader, a.material)
        .cmp(&(b.layer, b.queue, roughly(b.distance), b.shader, b.material))
        .then(b.mesh.cmp(&a.mesh))
        .then(b.distance.total_cmp(&a.distance))
}

pub fn back_to_front(a: &RenderObjectData, b: &RenderObjectData) -> Ordering {
    let order = (a.layer, a.queue).cmp(&(b.layer, b.queue)).then(a.distance.total_cmp(&b.distance));
    if a.node == b.node && a.material != b.material && a.material_index != b.material_index {
        return order.then(a.material_index.cmp(&b.material_index));
    }
    order.then((a.shader, a.material).cmp(&(b.shader, b.material)))
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::{RenderObjectData, back_to_front, front_to_back, sprite_properties_hash};

    const SPRITE: RenderObjectData = RenderObjectData {
        node: 0,
        material_index: 0,
        layer: (0, 0),
        queue: 3000,
        distance: -10.0,
        shader: 34,
        material: 60 << 20,
        mesh: 0,
    };

    #[test]
    fn a_canvas_is_drawn_after_what_is_behind_its_middle_and_before_what_is_nearer() {
        let mud = RenderObjectData { queue: 2000, ..SPRITE };
        let bush_in_front = RenderObjectData { layer: (0, 1), distance: -20.0, ..SPRITE };
        let after = |data: RenderObjectData, canvas: f32| data.is_drawn_after_a_canvas(canvas);
        assert_eq!([after(SPRITE, -12.6), after(SPRITE, -9.0), after(mud, -12.6)], [true, false, false]);
        assert!(after(bush_in_front, -12.6), "a higher order counts more than the distance");
    }

    #[test]
    fn a_sprite_has_the_hash_the_engine_stores() {
        assert_eq!(sprite_properties_hash(154, [156, 45]), 874_067_550);
        assert_eq!(sprite_properties_hash(142, [148, 168]), 3_099_419_177);
    }

    #[test]
    fn at_equal_depth_the_numbers_of_shader_and_texture_decide() {
        let texture = |hash| RenderObjectData { material: SPRITE.material | hash, node: 1, ..SPRITE };
        assert_eq!(back_to_front(&texture(7), &texture(8)), Ordering::Less);
        let near = RenderObjectData { distance: -9.0, ..texture(7) };
        assert_eq!(back_to_front(&near, &texture(8)), Ordering::Greater);
        let other_shader = RenderObjectData { shader: 214, material: 0, ..texture(0) };
        assert_eq!(back_to_front(&texture(8), &other_shader), Ordering::Less);
    }

    #[test]
    fn solid_objects_go_by_material_before_their_exact_distance() {
        let solid = |distance, material| RenderObjectData { queue: 2000, distance, material, ..SPRITE };
        assert_eq!(front_to_back(&solid(-10.0, 1), &solid(-9.0, 2)), Ordering::Less);
        assert_eq!(front_to_back(&solid(-10.0, 1), &solid(-9.0, 1)), Ordering::Greater);
        assert_eq!(front_to_back(&solid(-40.0, 1), &solid(-9.0, 2)), Ordering::Greater);
    }
}

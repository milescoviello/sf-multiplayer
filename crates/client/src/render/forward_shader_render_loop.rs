use std::cmp::Ordering;
use std::collections::HashMap;

use glam::Vec3;
use sf_maps::draw::Art;
use xxhash_rust::xxh32::xxh32;

use crate::view::distance_from_the_origin;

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
    pub distance_from_the_origin: f32,
    pub shader: i32,
    pub material: u32,
    pub mesh: u32,
    pub place_in_the_list: i32,
}

impl RenderObjectData {
    pub fn of_a_canvas(middle: Vec3) -> Self {
        Self {
            node: usize::MAX,
            material_index: 0,
            layer: (0, 0),
            queue: 3000,
            distance_from_the_origin: distance_from_the_origin(middle),
            shader: i32::MAX,
            material: 0,
            mesh: 0,
            place_in_the_list: i32::MAX,
        }
    }

    pub fn without_a_material(queue: u32, middle: Vec3) -> Self {
        Self { queue, shader: 0, ..Self::of_a_canvas(middle) }
    }

    /// Two of the same depth can change places when the camera shakes, as the sum rounds.
    fn distance(&self, eye: f32) -> f32 {
        self.distance_from_the_origin + eye
    }

    pub fn in_the_order_of_drawing(&self, other: &Self, eye: f32) -> Ordering {
        let is_see_through = |own: &Self| own.queue > LAST_OPAQUE_QUEUE;
        let compare = if is_see_through(self) { back_to_front } else { front_to_back };
        is_see_through(self).cmp(&is_see_through(other)).then_with(|| compare(self, other, eye))
    }
}

// The engine hands these out as it loads things and draws by them at equal depth. Those of a map's own files depend on
// which levels the game loaded before.
#[derive(Default)]
pub struct RuntimeNumbers {
    pub materials: HashMap<usize, (i32, u32)>,
    pub meshes: HashMap<usize, u32>,
    pub textures: HashMap<usize, u32>,
    pub places_in_the_list: HashMap<usize, i32>,
    pub places_by_picture: HashMap<PictureOfAMap, HashMap<usize, i32>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PictureOfAMap {
    pub picture: usize,
    pub is_next: bool,
}

impl RuntimeNumbers {
    pub fn in_our_order(art: &Art) -> Self {
        let materials = art.shaders_and_materials_as_the_game_numbers_them().into_iter().enumerate();
        let count = |things: usize| (0..things).map(|index| (index, index as u32 + 1)).collect();
        Self {
            materials: materials.collect(),
            meshes: count(art.meshes().len()),
            textures: count(art.images().len()),
            places_in_the_list: HashMap::new(),
            places_by_picture: HashMap::new(),
        }
    }

    pub fn material(&self, index: usize) -> (i32, u32) {
        self.materials.get(&index).copied().unwrap_or_default()
    }

    pub fn data(&self, (material, queue): (usize, u32), layer: (i16, i16), middle: Vec3) -> RenderObjectData {
        let (shader, number) = self.material(material);
        RenderObjectData {
            layer,
            shader,
            material: number << 20,
            ..RenderObjectData::without_a_material(queue, middle)
        }
    }

    pub fn mesh(&self, index: usize) -> u32 {
        self.meshes.get(&index).copied().unwrap_or_default()
    }

    pub fn texture(&self, index: usize) -> u32 {
        self.textures.get(&index).copied().unwrap_or_default()
    }

    pub fn place_in_the_list(&self, node: usize) -> i32 {
        self.places_in_the_list.get(&node).copied().unwrap_or_default()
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

pub fn front_to_back(a: &RenderObjectData, b: &RenderObjectData, eye: f32) -> Ordering {
    let roughly = |own: &RenderObjectData| own.distance(eye).to_bits() >> 24;
    (a.layer, a.queue, roughly(a), a.shader, a.material)
        .cmp(&(b.layer, b.queue, roughly(b), b.shader, b.material))
        .then(b.mesh.cmp(&a.mesh))
        .then(b.distance(eye).total_cmp(&a.distance(eye)))
        .then(a.place_in_the_list.cmp(&b.place_in_the_list))
}

pub fn back_to_front(a: &RenderObjectData, b: &RenderObjectData, eye: f32) -> Ordering {
    let order = (a.layer, a.queue).cmp(&(b.layer, b.queue)).then(a.distance(eye).total_cmp(&b.distance(eye)));
    if a.node == b.node && a.material != b.material && a.material_index != b.material_index {
        return order.then(a.material_index.cmp(&b.material_index));
    }
    order.then((a.shader, a.material, a.place_in_the_list).cmp(&(b.shader, b.material, b.place_in_the_list)))
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use glam::Vec3;

    use super::{RenderObjectData, RuntimeNumbers, back_to_front, front_to_back, sprite_properties_hash};
    use crate::view::{EYE_AT_REST, distance_from_the_origin};

    const EYE: f32 = -10.0;
    const SPRITE: RenderObjectData = RenderObjectData {
        node: 0,
        material_index: 0,
        layer: (0, 0),
        queue: 3000,
        distance_from_the_origin: 0.0,
        shader: 34,
        material: 60 << 20,
        mesh: 0,
        place_in_the_list: 0,
    };

    #[test]
    fn a_canvas_is_drawn_after_what_is_behind_its_middle_and_before_what_is_nearer() {
        let mud = RenderObjectData { queue: 2000, ..SPRITE };
        let bush_in_front = RenderObjectData { layer: (0, 1), distance_from_the_origin: -10.0, ..SPRITE };
        let after = |data: RenderObjectData, canvas: f32| {
            let canvas = RenderObjectData::of_a_canvas(Vec3::X * canvas);
            data.in_the_order_of_drawing(&canvas, EYE).is_gt()
        };
        assert_eq!([after(SPRITE, 2.6), after(SPRITE, -1.0), after(mud, 2.6)], [true, false, false]);
        assert!(after(bush_in_front, 2.6), "a higher order counts more than the distance");
    }

    #[test]
    fn stones_cover_the_feet_behind_them_and_a_line_covers_the_head_of_another() {
        let [head, blue, red, hurt] = [0, 1, 2, 3];
        let materials = [(head, (1, 1)), (blue, (1, 5)), (red, (1, 6)), (hurt, (2, 4))].into();
        let numbers = RuntimeNumbers { materials, ..RuntimeNumbers::default() };
        let at = |material, queue, x| numbers.data((material, queue), (0, 0), Vec3::X * x);
        let stone = at(head, 3000, -0.68);
        let in_order = [at(hurt, 2000, 0.0), at(head, 3000, 0.0), at(blue, 3000, 0.0), at(red, 3000, 0.0), stone];
        for pair in in_order.windows(2) {
            assert_eq!(pair[0].in_the_order_of_drawing(&pair[1], EYE), Ordering::Less, "{pair:?}");
        }
    }

    #[test]
    fn a_sprite_has_the_hash_the_engine_stores() {
        assert_eq!(sprite_properties_hash(154, [156, 45]), 874_067_550);
        assert_eq!(sprite_properties_hash(142, [148, 168]), 3_099_419_177);
    }

    #[test]
    fn at_equal_depth_the_numbers_of_shader_and_texture_decide() {
        let texture = |hash| RenderObjectData { material: SPRITE.material | hash, node: 1, ..SPRITE };
        assert_eq!(back_to_front(&texture(7), &texture(8), EYE), Ordering::Less);
        let near = RenderObjectData { distance_from_the_origin: 1.0, ..texture(7) };
        assert_eq!(back_to_front(&near, &texture(8), EYE), Ordering::Greater);
        let other_shader = RenderObjectData { shader: 214, material: 0, ..texture(0) };
        assert_eq!(back_to_front(&texture(8), &other_shader, EYE), Ordering::Less);
    }

    #[test]
    fn two_bricks_in_one_place_are_drawn_in_the_order_of_the_engines_list() {
        let brick = |node, place_in_the_list| RenderObjectData { node, place_in_the_list, ..SPRITE };
        for compare in [front_to_back, back_to_front] {
            assert_eq!(compare(&brick(8, 41), &brick(21, 12), EYE), Ordering::Greater);
        }
    }

    #[test]
    fn two_pieces_of_moss_change_places_when_the_camera_shakes() {
        let moss = |along, place_in_the_list| {
            let distance_from_the_origin = distance_from_the_origin(Vec3::new(-1.17, 0.0, along));
            RenderObjectData { distance_from_the_origin, place_in_the_list, ..SPRITE }
        };
        let order = |eye| back_to_front(&moss(0.0, 0), &moss(6.0, 1), eye);
        assert_eq!([EYE_AT_REST.x, -10.0].map(order), [Ordering::Greater, Ordering::Less]);
    }

    #[test]
    fn solid_objects_go_by_material_before_their_exact_distance() {
        let solid = |distance: f32, material| {
            let distance_from_the_origin = distance - EYE;
            RenderObjectData { queue: 2000, distance_from_the_origin, material, ..SPRITE }
        };
        assert_eq!(front_to_back(&solid(-10.0, 1), &solid(-9.0, 2), EYE), Ordering::Less);
        assert_eq!(front_to_back(&solid(-10.0, 1), &solid(-9.0, 1), EYE), Ordering::Greater);
        assert_eq!(front_to_back(&solid(-40.0, 1), &solid(-9.0, 2), EYE), Ordering::Greater);
    }
}

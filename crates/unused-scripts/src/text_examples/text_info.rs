use sf_physics::math::Vec3;

pub type Color = [u8; 4];
pub type Uv = [f32; 2];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CharacterInfo {
    pub character: char,
    pub is_visible: bool,
    pub material_reference_index: usize,
    pub vertex_index: usize,
    pub base_line: f32,
    pub bottom_left: Vec3,
    pub bottom_right: Vec3,
    pub top_right: Vec3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WordInfo {
    pub first_character_index: usize,
    pub last_character_index: usize,
    pub character_count: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineInfo {
    pub first_character_index: usize,
    pub last_character_index: usize,
    pub character_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkInfo {
    pub id: String,
    pub first_character_index: usize,
    pub length: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<Vec3>,
    pub uv: Vec<Uv>,
    pub uv2: Vec<Uv>,
    pub colors32: Vec<Color>,
    pub bounds: Option<[Vec3; 2]>,
}

impl Mesh {
    pub fn recalculate_bounds(&mut self) {
        let around = |[least, most]: [Vec3; 2], own: Vec3| {
            let either = |choose: fn(f32, f32) -> f32, a: Vec3, b: Vec3| Vec3 {
                x: choose(a.x, b.x),
                y: choose(a.y, b.y),
                z: choose(a.z, b.z),
            };
            [either(f32::min, least, own), either(f32::max, most, own)]
        };
        self.bounds = self.vertices.first().map(|first| self.vertices.iter().copied().fold([*first; 2], around));
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshInfo {
    pub vertex_count: usize,
    pub vertices: Vec<Vec3>,
    pub uvs0: Vec<Uv>,
    pub uvs2: Vec<Uv>,
    pub colors32: Vec<Color>,
    pub mesh: Mesh,
}

impl MeshInfo {
    pub fn clear_unused_vertices(&mut self) {
        self.vertices.iter_mut().skip(self.vertex_count).for_each(|vertex| *vertex = Vec3::ZERO);
    }

    pub fn swap_vertex_data(&mut self, from: usize, to: usize) {
        for corner in 0..4 {
            self.vertices.swap(from + corner, to + corner);
            self.uvs0.swap(from + corner, to + corner);
            self.uvs2.swap(from + corner, to + corner);
            self.colors32.swap(from + corner, to + corner);
        }
    }

    pub fn sort_geometry(&mut self, order: &[usize]) {
        if order.len() * 4 > self.vertices.len() {
            return;
        }
        for index in 0..order.len() {
            let mut from = order[index];
            while from < index {
                from = order[from];
            }
            if from != index {
                self.swap_vertex_data(from * 4, index * 4);
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VertexData {
    pub vertices: Vec<Vec3>,
    pub uvs0: Vec<Uv>,
    pub uvs2: Vec<Uv>,
    pub colors32: Vec<Color>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextInfo {
    pub character_count: usize,
    pub word_count: usize,
    pub line_count: usize,
    pub material_count: usize,
    pub characters: Vec<CharacterInfo>,
    pub words: Vec<WordInfo>,
    pub lines: Vec<LineInfo>,
    pub links: Vec<LinkInfo>,
    pub meshes: Vec<MeshInfo>,
    pub cached: Vec<VertexData>,
}

impl TextInfo {
    pub fn copy_mesh_info_vertex_data(&mut self) {
        let copy = |own: &MeshInfo| VertexData {
            vertices: own.vertices.clone(),
            uvs0: own.uvs0.clone(),
            uvs2: own.uvs2.clone(),
            colors32: own.colors32.clone(),
        };
        self.cached = self.meshes.iter().map(copy).collect();
    }

    pub fn link_text(&self, link: &LinkInfo) -> String {
        let letters = &self.characters[link.first_character_index..link.first_character_index + link.length];
        letters.iter().map(|own| own.character).collect()
    }
}

use sf_physics::math::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapEdge {
    pub v1: Vec3,
    pub v2: Vec3,
    pub hash1: i32,
    pub hash2: i32,
    pub length: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedVertex {
    First,
    Second,
}

impl CapEdge {
    fn end_with(&self, hash: i32) -> Option<SharedVertex> {
        if self.hash1 == hash {
            Some(SharedVertex::First)
        } else {
            (self.hash2 == hash).then_some(SharedVertex::Second)
        }
    }

    pub fn shares_vertex1_of(&self, edge: &Self) -> Option<SharedVertex> {
        self.end_with(edge.hash1)
    }

    pub fn shares_vertex2_of(&self, edge: &Self) -> Option<SharedVertex> {
        self.end_with(edge.hash2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClippedEdge {
    pub old_index_a: i32,
    pub old_index_b: i32,
    pub new_index_a: i32,
    pub new_index_b: i32,
    pub clipped_index: i32,
}

impl ClippedEdge {
    pub fn get_first_index(&self, old_index_a: i32) -> i32 {
        if self.old_index_a == old_index_a { self.new_index_a } else { self.new_index_b }
    }

    pub fn get_second_index(&self, old_index_b: i32) -> i32 {
        if self.old_index_b == old_index_b { self.new_index_b } else { self.new_index_a }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EdgeKey {
    pub a: i32,
    pub b: i32,
}

impl EdgeKey {
    pub fn set(&mut self, a: i32, b: i32) {
        (self.a, self.b) = (a, b);
    }

    pub fn compare_to(&self, a: i32, b: i32) -> bool {
        (self.a, self.b) == (a, b) || (self.a, self.b) == (b, a)
    }

    pub fn get_hash_code(&self) -> i32 {
        self.a.wrapping_add(self.b)
    }
}

impl PartialEq for EdgeKey {
    fn eq(&self, other: &Self) -> bool {
        self.compare_to(other.a, other.b)
    }
}

impl Eq for EdgeKey {}

impl std::hash::Hash for EdgeKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.get_hash_code().hash(state);
    }
}

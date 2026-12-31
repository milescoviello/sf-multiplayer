use std::sync::atomic::{AtomicI32, Ordering};

use super::dictionary::Dictionary;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Face {
    pub sub_mesh: usize,
    pub face_index: usize,
}

impl Face {
    pub fn get_hash_code(&self) -> i32 {
        (self.sub_mesh as i32).wrapping_add(self.face_index as i32)
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshDataConnectivity {
    pub hash_to_faces: Dictionary<i32, Vec<Face>>,
    pub face_to_hashes: Dictionary<Face, Vec<i32>>,
    pub face_to_is_clipped: Dictionary<Face, bool>,
}

impl MeshDataConnectivity {
    #[must_use]
    pub fn get_deep_copy(&self) -> Self {
        self.clone()
    }

    pub fn notify_new_clipped_face(&mut self, source: &Self, source_face: Face, dest: Face) {
        for hash in source.face_to_hashes.get(&source_face).into_iter().flatten() {
            self.connect(*hash, dest);
            self.face_to_is_clipped.set(dest, true);
        }
    }

    pub fn get_new_hash(current_shared_face_hash: &AtomicI32) -> i32 {
        current_shared_face_hash.fetch_add(1, Ordering::Relaxed)
    }

    pub fn notify_new_cap_face(&mut self, hash: i32, face: Face) {
        self.connect(hash, face);
    }

    pub fn notify_remapped_face(&mut self, source: &Self, source_face: Face, dest: Face) {
        for hash in source.face_to_hashes.get(&source_face).into_iter().flatten() {
            self.connect(*hash, dest);
            if source.face_to_is_clipped.contains_key(&source_face) {
                self.face_to_is_clipped.set(dest, true);
            }
        }
    }

    fn connect(&mut self, hash: i32, face: Face) {
        self.hash_to_faces.get_or_add(hash, Vec::new).push(face);
        self.face_to_hashes.get_or_add(face, Vec::new).push(hash);
    }
}

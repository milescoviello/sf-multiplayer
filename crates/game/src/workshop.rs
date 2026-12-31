use std::ops::BitOr;

use crate::workshop_map_wrapper::Visibility;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemState(pub u32);

impl ItemState {
    pub const NONE: Self = Self(0);
    pub const SUBSCRIBED: Self = Self(1);
    pub const INSTALLED: Self = Self(4);
    pub const NEEDS_UPDATE: Self = Self(8);

    pub fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

impl BitOr for ItemState {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemDetails {
    pub publish_id: u64,
    pub title: String,
    pub description: String,
    pub owner: u64,
    pub created_in_unix_seconds: u32,
    pub preview_file: u64,
    pub visibility: Visibility,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryCompleted {
    pub handle: u64,
    pub is_ok: bool,
    pub results: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileDownloaded {
    pub file: u64,
    pub is_ok: bool,
    pub size_in_bytes: usize,
}

pub trait Items {
    fn item_state(&self, item: u64) -> ItemState;
    fn download_item(&mut self, item: u64, high_priority: bool) -> bool;
}

pub trait Workshop: Items {
    fn is_initialized(&self) -> bool;
    fn app_id(&self) -> u32;
    fn subscribed_items(&self) -> Vec<u64>;
    fn subscribe_item(&mut self, item: u64);
    fn unsubscribe_item(&mut self, item: u64);
    fn query_details(&mut self, items: &[u64]);
    fn query_result(&mut self, handle: u64, index: u32) -> Option<ItemDetails>;
    fn download_file(&mut self, file: u64, priority: u32);
    fn read_file(&mut self, file: u64, size_in_bytes: usize) -> Vec<u8>;
}

pub trait Friends {
    fn request_user_information(&mut self, user: u64, requires_the_name_only: bool) -> bool;
    fn get_friend_persona_name(&self, user: u64) -> String;
    fn get_persona_name(&self) -> String;
}

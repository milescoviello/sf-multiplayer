use std::fmt;

/// The numbers up to 38 are `P2PPackageHandler.MsgType` of the game.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct MsgType(pub u8);

macro_rules! message_types {
    ($($name:ident = $value:literal),+ $(,)?) => {
        impl MsgType {
            $(pub const $name: Self = Self($value);)+

            pub fn name(self) -> &'static str {
                match self.0 {
                    $($value => stringify!($name),)+
                    _ => "UNKNOWN",
                }
            }
        }
    };
}

message_types! {
    PING = 0,
    PING_RESPONSE = 1,
    CLIENT_JOINED = 2,
    CLIENT_REQUESTING_ACCEPTING = 3,
    CLIENT_ACCEPTED = 4,
    CLIENT_INIT = 5,
    CLIENT_REQUESTING_INDEX = 6,
    CLIENT_REQUESTING_TO_SPAWN = 7,
    CLIENT_SPAWNED = 8,
    CLIENT_READY_UP = 9,
    PLAYER_UPDATE = 10,
    PLAYER_TOOK_DAMAGE = 11,
    PLAYER_TALKED = 12,
    PLAYER_FORCE_ADDED = 13,
    PLAYER_FORCE_ADDED_AND_BLOCK = 14,
    PLAYER_LAVA_FORCE_ADDED = 15,
    PLAYER_FALL_OUT = 16,
    PLAYER_WON_WITH_RICOCHET = 17,
    MAP_CHANGE = 18,
    WEAPON_SPAWNED = 19,
    WEAPON_THROWN = 20,
    REQUESTING_WEAPON_THROW = 21,
    CLIENT_REQUEST_WEAPON_DROP = 22,
    WEAPON_DROPPED = 23,
    WEAPON_WAS_PICKED_UP = 24,
    CLIENT_REQUESTING_WEAPON_PICK_UP = 25,
    OBJECT_UPDATE = 26,
    OBJECT_SPAWNED = 27,
    OBJECT_SIMPLE_DESTRUCTION = 28,
    OBJECT_INVOKE_DESTRUCTION_EVENT = 29,
    OBJECT_DESTRUCTION_COLLISION = 30,
    GROUND_WEAPONS_INIT = 31,
    MAP_INFO = 32,
    MAP_INFO_SYNC = 33,
    WORKSHOP_MAPS_LOADED = 34,
    START_MATCH = 35,
    OBJECT_HELLO = 36,
    OPTIONS_CHANGED = 37,
    KICK_PLAYER = 38,
    WORLD_STATE_SNAPSHOT = 39,
    PLAYER_INPUT = 40,
    CLIENT_FIRE_WEAPON = 41,
    ANNOUNCE = 42,
    ROUND_SPAWNS = 44,
    PLAYER_PINGS = 45,
    VIEWER_HELLO = 46,
    PLAYER_LEFT = 47,
    CLIENT_VERSION = 48,
    SESSION_TOKEN = 50,
    GAME_HELLO = 51,
    SESSION_UNKNOWN = 52,
    RELIABLE = 53,
    RELIABLE_HEARD = 54,
    LERP_PLAYER = 56,
    COLOR_CHANGED = 57,
}

impl MsgType {
    /// The stock game reuses the snapshot's number on the game socket, client to server only.
    pub const CLIENT_LEFT: Self = Self::WORLD_STATE_SNAPSHOT;

    /// What the game sends as unreliable, and what the server says again all the time.
    pub fn may_be_lost(self) -> bool {
        matches!(
            self,
            Self::PING
                | Self::PING_RESPONSE
                | Self::PLAYER_UPDATE
                | Self::OBJECT_UPDATE
                | Self::MAP_INFO_SYNC
                | Self::WORLD_STATE_SNAPSHOT
                | Self::PLAYER_PINGS
                | Self::SESSION_TOKEN
                | Self::SESSION_UNKNOWN
        )
    }

    pub fn is_plugin_socket(self) -> bool {
        matches!(
            self,
            Self::WORLD_STATE_SNAPSHOT | Self::ANNOUNCE | Self::ROUND_SPAWNS | Self::PLAYER_PINGS | Self::PLAYER_LEFT
        )
    }
}

impl fmt::Debug for MsgType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.name(), self.0)
    }
}

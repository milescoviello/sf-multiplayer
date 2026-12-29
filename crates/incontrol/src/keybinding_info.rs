use crate::{BindingSource, KEY_LIST, Key, Mouse};

const MOUSE_KEY_OFFSET: i32 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeybindingInfo {
    Key(Key),
    Mouse(Mouse),
}

impl From<KeybindingInfo> for BindingSource {
    fn from(info: KeybindingInfo) -> Self {
        match info {
            KeybindingInfo::Key(key) => key.into(),
            KeybindingInfo::Mouse(mouse) => mouse.into(),
        }
    }
}

impl KeybindingInfo {
    pub(crate) fn from_player_pref(number: i32) -> Option<Self> {
        if number > MOUSE_KEY_OFFSET {
            let mouse = Mouse::ALL.get(usize::try_from(number - MOUSE_KEY_OFFSET).ok()?);
            return mouse.map(|mouse| Self::Mouse(*mouse));
        }
        KEY_LIST.get(usize::try_from(number).ok()?).map(|info| Self::Key(info.key))
    }

    pub(crate) fn to_player_pref(self) -> i32 {
        match self {
            Self::Key(key) => key as i32,
            Self::Mouse(mouse) => mouse as i32 + MOUSE_KEY_OFFSET,
        }
    }

    pub(crate) fn number(self) -> usize {
        match self {
            Self::Key(key) => key as usize,
            Self::Mouse(mouse) => mouse as usize,
        }
    }

    pub fn name(self) -> String {
        match self {
            Self::Key(key) => format!("{key:?}"),
            Self::Mouse(mouse) => format!("{mouse:?}"),
        }
    }
}

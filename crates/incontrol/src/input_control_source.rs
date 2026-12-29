#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCode {
    Escape = 27,
    Menu = 319,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputControlSource {
    UnityButton(usize),
    UnityAnalog(usize),
    UnityKeyCode(&'static [KeyCode]),
    UnityMouseButton(usize),
    UnityMouseAxis(&'static str),
    NativeButton(usize),
    NativeAnalog(usize),
}

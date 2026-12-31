#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    GenerateSnapCornersFaces,
    OnMirrorStateChanged,
    OnSnapStateChanged,
    OnToolChanged,
    OnMapGridSnapChanged,
    OnInputStateChanged,
    SetHasBeenTouched,
    PlayPlaceSound,
    PlayDragSound,
    PlayRemoveSound,
    PlayChangeToggleSound,
    PlayOkSound,
    PlayNoSound,
    PlayChangeThemeSound,
}

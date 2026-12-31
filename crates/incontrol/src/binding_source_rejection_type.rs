#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BindingSourceRejectionType {
    #[default]
    None,
    DuplicateBindingOnAction,
    DuplicateBindingOnActionSet,
}

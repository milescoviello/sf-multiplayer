use super::PointRef;

#[derive(Clone, Debug)]
pub enum Exception {
    Argument,
    ArgumentNull,
    ArgumentOutOfRange,
    IndexOutOfRange,
    InvalidCast,
    NullReference,
    NotImplemented(&'static str),
    PointOnEdge(PointOnEdgeException),
    Says(String),
    StackOverflow,
}

#[derive(Clone, Debug)]
pub struct PointOnEdgeException {
    pub message: &'static str,
    pub a: PointRef,
    pub b: PointRef,
    pub c: PointRef,
}

impl PointOnEdgeException {
    pub fn new(message: &'static str, a: PointRef, b: PointRef, c: PointRef) -> Self {
        Self { message, a, b, c }
    }
}

pub type Result<T> = std::result::Result<T, Exception>;

pub(super) fn says<T>(message: &str) -> Result<T> {
    Err(Exception::Says(message.to_owned()))
}

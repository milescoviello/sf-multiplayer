use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub struct InControlException {
    message: String,
    inner: Option<Box<dyn Error>>,
}

impl InControlException {
    pub fn new(message: &str) -> Self {
        Self { message: message.to_owned(), inner: None }
    }

    pub fn with_inner(message: &str, inner: Box<dyn Error>) -> Self {
        Self { message: message.to_owned(), inner: Some(inner) }
    }
}

impl fmt::Display for InControlException {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        out.write_str(&self.message)
    }
}

impl Error for InControlException {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner.as_deref()
    }
}

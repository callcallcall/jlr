#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub message: String,
}

impl CompileError {
    pub fn new(msg: impl Into<String>) -> Self {
        CompileError {
            message: msg.into(),
        }
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Exception: {}", self.message)
    }
}

impl std::error::Error for CompileError {}

#[macro_export]
macro_rules! compile_err {
    ($($arg:tt)*) => {
        return Err($crate::error::CompileError::new(format!($($arg)*)))
    };
}

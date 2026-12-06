#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub message: String,
    pub line: Option<usize>,
}

impl CompileError {
    pub fn new(msg: impl Into<String>) -> Self {
        CompileError {
            message: msg.into(),
            line: None,
        }
    }

    /// Attach the source line this error was detected on.
    pub fn with_line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    /// Attach a fallback line if none was set yet.
    pub fn or_line(mut self, line: usize) -> Self {
        if self.line.is_none() {
            self.line = Some(line);
        }
        self
    }
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "Exception at line {}: {}", line, self.message),
            None => write!(f, "Exception: {}", self.message),
        }
    }
}

impl std::error::Error for CompileError {}

#[macro_export]
macro_rules! compile_err {
    ($($arg:tt)*) => {
        return Err($crate::error::CompileError::new(format!($($arg)*)))
    };
}

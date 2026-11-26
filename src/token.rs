#[derive(Debug, Clone)]
pub struct JLToken {
    pub ttype: String,
    pub value: String,
    pub line: usize,
}

impl JLToken {
    pub fn new(ttype: impl Into<String>, value: impl Into<String>, line: usize) -> Self {
        JLToken {
            ttype: ttype.into(),
            value: value.into(),
            line,
        }
    }
}

impl std::fmt::Display for JLToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Token({}, {})", self.ttype, self.value)
    }
}

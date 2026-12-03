use crate::compiler::Compiler;
use crate::error::CompileError;
use crate::token::JLToken;

impl Compiler {
    pub fn tokenize(&mut self, source: &str) -> Vec<JLToken> {
        let lines: Vec<&str> = source.split('\n').collect();
        let mut tokens: Vec<JLToken> = Vec::new();

        for (idx, line) in lines.iter().enumerate() {
            let line_num = idx + 1;
            let original_line = *line;

            let comment_pos: Option<usize> = original_line.find(';');
            let mut line: String;
            if let Some(comment_pos) = comment_pos {
                if self.preserve_comments {
                    let c = original_line[comment_pos..].trim().to_string();
                    self.comments.insert(line_num, c);
                }
                line = original_line[..comment_pos].to_string();
            } else {
                line = original_line.to_string();
            }

            line = line.trim().to_string();
            if line.is_empty() {
                continue;
            }

            let chars: Vec<char> = line.chars().collect();
            let n = chars.len();
            let mut i: usize = 0;

            while i < n {
                let ch = chars[i];
                if ch.is_whitespace() {
                    i += 1;
                } else if ch == '"' {
                    let start = i;
                    i += 1;
                    let mut string_chars: Vec<char> = Vec::new();
                    while i < n && chars[i] != '"' {
                        if chars[i] == '\\' && i + 1 < n {
                            i += 1;
                            match chars[i] {
                                'n' => string_chars.push('\n'),
                                't' => string_chars.push('\t'),
                                'r' => string_chars.push('\r'),
                                '\\' => string_chars.push('\\'),
                                '"' => string_chars.push('"'),
                                '0' => string_chars.push('\0'),
                                c => {
                                    string_chars.push('\\');
                                    string_chars.push(c);
                                }
                            }
                            i += 1;
                        } else {
                            string_chars.push(chars[i]);
                            i += 1;
                        }
                    }
                    if i < n && chars[i] == '"' {
                        i += 1;
                    }
                    let string_value: String = string_chars.into_iter().collect();
                    tokens.push(JLToken::new("STRING", string_value, line_num));
                    let _ = start;
                } else if ch == '$' {
                    let start = i;
                    i += 1;
                    while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                        i += 1;
                    }
                    let name: String = chars[start + 1..i].iter().collect();
                    tokens.push(JLToken::new("VARREF", name, line_num));
                } else if i + 1 < n && chars[i] == '+' && chars[i + 1] == '+' {
                    tokens.push(JLToken::new("INCREMENT", "++", line_num));
                    i += 2;
                } else if i + 1 < n && chars[i] == '-' && chars[i + 1] == '-' {
                    tokens.push(JLToken::new("DECREMENT", "--", line_num));
                    i += 2;
                } else if ch == '&' {
                    tokens.push(JLToken::new("AND", "&", line_num));
                    i += 1;
                } else if ch == '(' {
                    tokens.push(JLToken::new("LPAREN", "(", line_num));
                    i += 1;
                } else if ch == ')' {
                    tokens.push(JLToken::new("RPAREN", ")", line_num));
                    i += 1;
                } else if ch == ',' {
                    tokens.push(JLToken::new("COMMA", ",", line_num));
                    i += 1;
                } else if ch == '[' {
                    tokens.push(JLToken::new("LBRACKET", "[", line_num));
                    i += 1;
                } else if ch == ']' {
                    tokens.push(JLToken::new("RBRACKET", "]", line_num));
                    i += 1;
                } else if ch == '-' && i + 1 < n && chars[i + 1].is_ascii_digit() {
                    let start = i;
                    i += 1;
                    while i < n && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    let num_str: String = chars[start + 1..i].iter().collect();
                    let val: i64 = num_str.parse().unwrap_or(0);
                    tokens.push(JLToken::new("NUMBER", (-val).to_string(), line_num));
                } else if ch == '0'
                    && i + 1 < n
                    && (chars[i + 1] == 'x' || chars[i + 1] == 'X')
                {
                    let start = i;
                    i += 2;
                    while i < n
                        && (chars[i].is_ascii_digit()
                            || matches!(
                                chars[i],
                                'a' | 'b' | 'c' | 'd' | 'e' | 'f' | 'A' | 'B' | 'C' | 'D' | 'E' | 'F'
                            ))
                    {
                        i += 1;
                    }
                    let hex_value: String = chars[start..i].iter().collect();
                    let val = i64::from_str_radix(&hex_value, 16).unwrap_or(0);
                    tokens.push(JLToken::new("NUMBER", val.to_string(), line_num));
                } else if ch.is_alphabetic() || ch == '_' {
                    let start = i;
                    while i < n && (chars[i].is_alphanumeric() || chars[i] == '_') {
                        i += 1;
                    }
                    let word: String = chars[start..i].iter().collect();

                    if i < n && chars[i].is_whitespace() {
                        let mut j = i;
                        while j < n && chars[j].is_whitespace() {
                            j += 1;
                        }
                        if j + 6 <= n {
                            let window: String = chars[j..j + 6].iter().collect();
                            if window == "length" {
                                let end_pos = j + 6;
                                let boundary_ok = end_pos >= n
                                    || chars[end_pos].is_whitespace()
                                    || chars[end_pos] == '='
                                    || chars[end_pos] == ')'
                                    || chars[end_pos] == ',';
                                if boundary_ok {
                                    tokens.push(JLToken::new("IDENTIFIER", word.clone(), line_num));
                                    tokens.push(JLToken::new("KEYWORD", "length", line_num));
                                    i = j + 6;
                                    continue;
                                }
                            }
                        }
                    }

                    let keywords = [
                        "print", "input", "add", "times", "divide", "minus", "return", "start",
                        "end", "loop", "repeat", "endloop", "sleep", "break", "if", "else",
                        "endif", "abort", "beep", "equal", "greater", "less", "factorial",
                        "power", "true", "false", "forever", "newline", "exec", "while",
                        "endwhile", "random", "and", "or", "swap", "getkey", "as", "switch",
                        "case", "default", "endswitch", "do", "until", "function", "call",
                        "endfunction", "template", "endtemplate", "calltemplate", "mod",
                        "length", "readword", "readchar", "array", "structure",
                    ];
                    if keywords.contains(&word.as_str()) {
                        tokens.push(JLToken::new("KEYWORD", word, line_num));
                    } else {
                        tokens.push(JLToken::new("IDENTIFIER", word, line_num));
                    }
                } else if ch.is_ascii_digit() {
                    let start = i;
                    while i < n && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    let num_str: String = chars[start..i].iter().collect();
                    let val: i64 = num_str.parse().unwrap_or(0);
                    tokens.push(JLToken::new("NUMBER", val.to_string(), line_num));
                } else if ch == '=' {
                    tokens.push(JLToken::new("ASSIGN", "=", line_num));
                    i += 1;
                } else if ch == '.' {
                    tokens.push(JLToken::new("DOT", ".", line_num));
                    i += 1;
                } else if ch == '{' {
                    tokens.push(JLToken::new("LBRACE", "{", line_num));
                    i += 1;
                } else if ch == '}' {
                    tokens.push(JLToken::new("RBRACE", "}", line_num));
                    i += 1;
                } else if ch == ':' {
                    tokens.push(JLToken::new("COLON", ":", line_num));
                    i += 1;
                } else {
                    i += 1;
                }
            }
        }
        tokens
    }

    pub fn peek(&self, offset: usize) -> Option<&JLToken> {
        let pos = self.pos + offset;
        self.tokens.get(pos)
    }

    pub fn consume(&mut self) -> Option<JLToken> {
        if self.pos < self.tokens.len() {
            let token = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(token)
        } else {
            None
        }
    }

    pub fn expect(&mut self, expected_type: &str) -> Result<JLToken, CompileError> {
        let token = self.consume();
        match token {
            Some(t) if t.ttype == expected_type => Ok(t),
            Some(t) => Err(CompileError::new(format!(
                "Expected {}, got {} at position {}",
                expected_type,
                t.ttype,
                self.pos
            ))),
            None => Err(CompileError::new(format!(
                "Expected {}, got EOF at position {}",
                expected_type, self.pos
            ))),
        }
    }
}

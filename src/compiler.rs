use std::collections::{HashMap, HashSet};

use crate::ast::{Expr, Stmt};

#[derive(Debug, Clone)]
pub struct LoopFrame {
    pub start: String,
    pub end: String,
}

#[derive(Debug, Clone)]
pub struct FuncDef {
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub return_type: String,
    pub param_types: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct TemplateDef {
    pub params: Vec<String>,
    pub param_types: Vec<String>,
}

pub struct Compiler {
    pub tokens: Vec<crate::token::JLToken>,
    pub pos: usize,
    pub errors: Vec<crate::error::CompileError>,
    pub variables: HashMap<String, String>,
    pub string_counter: i64,
    pub assembly: Vec<String>,
    pub data_section: Vec<String>,
    pub bss_section: Vec<String>,
    pub label_counter: i64,
    pub loop_stack: Vec<LoopFrame>,
    pub string_pool: HashMap<String, String>,
    pub key_states: HashMap<String, i64>,
    pub key_counter: i64,
    pub functions: Vec<(String, FuncDef)>,
    pub current_function: Option<String>,
    pub script_dir: String,
    pub templates: Vec<(String, TemplateDef)>,
    pub string_variables: HashSet<String>,
    pub arrays: HashMap<String, i64>,
    pub structures: HashMap<String, Vec<String>>,
    pub structure_vars: HashMap<String, String>,
    pub used_registers: HashSet<String>,
    pub comments: HashMap<usize, String>,
    pub current_line: usize,
    pub preserve_comments: bool,
    pub outputted_comments: HashSet<String>,
    pub processed_lines: HashSet<usize>,
}

impl Compiler {
    pub fn new() -> Self {
        Compiler {
            tokens: Vec::new(),
            pos: 0,
            errors: Vec::new(),
            variables: HashMap::new(),
            string_counter: 0,
            assembly: Vec::new(),
            data_section: Vec::new(),
            bss_section: Vec::new(),
            label_counter: 0,
            loop_stack: Vec::new(),
            string_pool: HashMap::new(),
            key_states: HashMap::new(),
            key_counter: 0,
            functions: Vec::new(),
            current_function: None,
            script_dir: String::new(),
            templates: Vec::new(),
            string_variables: HashSet::new(),
            arrays: HashMap::new(),
            structures: HashMap::new(),
            structure_vars: HashMap::new(),
            used_registers: HashSet::new(),
            comments: HashMap::new(),
            current_line: 0,
            preserve_comments: false,
            outputted_comments: HashSet::new(),
            processed_lines: HashSet::new(),
        }
    }

    pub fn parameter_usage_suggests_string(&self, stmt: &Stmt, param_name: &str) -> bool {
        let _ = param_name;
        if stmt.stype() == "print" {
            if let Stmt::Print { args, .. } = stmt {
                if let Some(first) = args.first() {
                    if first
                        .token_value()
                        .map(|v| v.contains("%s"))
                        .unwrap_or(false)
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn expression_contains_string_usage(&self, expr: &Expr, param_name: &str) -> bool {
        if expr.etype() == "varref" {
            if let Expr::Varref { name } = expr {
                if name == param_name {
                    return true;
                }
            }
        }

        match expr {
            Expr::BinOp { left, right, .. } => {
                if self.expression_contains_string_usage(left, param_name) {
                    return true;
                }
                if self.expression_contains_string_usage(right, param_name) {
                    return true;
                }
            }
            Expr::Factorial { operand } => {
                if self.expression_contains_string_usage(operand, param_name) {
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    pub fn function(&self, name: &str) -> Option<&FuncDef> {
        self.functions
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d)
    }

    pub fn template(&self, name: &str) -> Option<&TemplateDef> {
        self.templates
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d)
    }

    /// Record a non-fatal parse error so parsing can continue and report
    /// every problem in one pass. Falls back to `line` when the error does
    /// not already carry a line number.
    pub fn record_error(&mut self, err: crate::error::CompileError, line: usize) {
        self.errors.push(err.or_line(line));
    }

    /// Keywords that can legally begin a statement or close a block. The
    /// error-recovery synchronizer skips tokens until it reaches one of
    /// these, so the next statement is parsed from a known-good boundary.
    const SYNC_KEYWORDS: &'static [&'static str] = &[
        // statement starters
        "print",
        "input",
        "sleep",
        "loop",
        "exec",
        "if",
        "while",
        "do",
        "switch",
        "break",
        "abort",
        "newline",
        "beep",
        "return",
        "swap",
        "call",
        "calltemplate",
        "repeat",
        // block / construct terminators
        "end",
        "endloop",
        "endif",
        "endwhile",
        "endswitch",
        "endfunction",
        "until",
        "else",
        "case",
        "default",
        // top-level constructs
        "function",
        "template",
        "structure",
        "start",
    ];

    /// Skip tokens until a statement boundary is reached (or EOF). Always
    /// guarantees forward progress when called after an error, because the
    /// caller only invokes this when the parser is stuck or misaligned.
    pub fn synchronize(&mut self) {
        while let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && Self::SYNC_KEYWORDS.contains(&t.value.as_str()) {
                return;
            }
            self.consume();
        }
    }
}

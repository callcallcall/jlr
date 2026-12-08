use crate::token::JLToken;

#[derive(Debug, Clone)]
pub struct TokenOperand {
    pub token: JLToken,
}

#[derive(Debug, Clone)]
pub enum CondLeft {
    Token(JLToken),
    Length { var: String },
}

#[derive(Debug, Clone)]
pub struct Condition {
    pub left: CondLeft,
    pub op: JLToken,
    pub right: JLToken,
    pub right_expr: Option<Expr>,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Number { value: i64 },
    Varref { name: String },
    String { value: String },
    Boolean { value: i64 },
    NewlineString,
    Length { var: String },
    ReadWord { buffer: String, position: Box<Expr> },
    ReadChar { buffer: String, position: Box<Expr> },
    Random { min: Box<Expr>, max: Box<Expr> },
    Factorial { operand: Box<Expr> },
    BinOp {
        left: Box<Expr>,
        op: String,
        right: Box<Expr>,
    },
    ArrayCreate { size: Box<Expr> },
    ArrayIndex { array: String, index: Box<Expr> },
    FieldAccess { var: String, field: String },
    StructureCreate { name: String, fields: Vec<Expr> },
}

impl Expr {
    pub fn etype(&self) -> &str {
        match self {
            Expr::Number { .. } => "number",
            Expr::Varref { .. } => "varref",
            Expr::String { .. } => "string",
            Expr::Boolean { .. } => "boolean",
            Expr::NewlineString => "newline_string",
            Expr::Length { .. } => "length",
            Expr::ReadWord { .. } => "readword",
            Expr::ReadChar { .. } => "readchar",
            Expr::Random { .. } => "random",
            Expr::Factorial { .. } => "factorial",
            Expr::BinOp { .. } => "binop",
            Expr::ArrayCreate { .. } => "array_create",
            Expr::ArrayIndex { .. } => "array_index",
            Expr::FieldAccess { .. } => "field_access",
            Expr::StructureCreate { .. } => "structure_create",
        }
    }
}

#[derive(Debug, Clone)]
pub enum PrintArg {
    Token(JLToken),
    Expr(Expr),
}

impl PrintArg {
    pub fn token_value(&self) -> Option<&str> {
        match self {
            PrintArg::Token(t) => Some(t.value.as_str()),
            PrintArg::Expr(_) => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Comment { line: usize },
    Break { line: usize },
    Abort { line: usize },
    Newline { line: usize },
    Increment { var: String, amount: i64, line: usize },
    Decrement { var: String, amount: i64, line: usize },
    Assign {
        var: String,
        expr: Expr,
        line: usize,
    },
    GetkeyAssign {
        var: String,
        getkey_expr: GetkeyExpr,
        line: usize,
    },
    FuncAssign {
        var: String,
        func_call: FuncCall,
        line: usize,
    },
    TemplateAssign {
        var: String,
        template_call: TemplateCall,
        line: usize,
    },
    FunctionCall { name: String, args: Vec<Expr>, line: usize },
    TemplateCall {
        name: String,
        args: Vec<Expr>,
        arg_is_output: Vec<bool>,
        dll: String,
        cdecl: bool,
        line: usize,
    },
    Print { args: Vec<PrintArg>, line: usize },
    Input { var: String, input_type: String, line: usize },
    Sleep { ms: Expr, line: usize },
    Loop { count: Count, body: Vec<Stmt>, line: usize },
    Exec { command: Expr, line: usize },
    If {
        conditions: Vec<Condition>,
        operators: Vec<String>,
        then: Vec<Stmt>,
        els: Vec<Stmt>,
        line: usize,
    },
    While {
        conditions: Vec<Condition>,
        operators: Vec<String>,
        body: Vec<Stmt>,
        line: usize,
    },
    Do {
        body: Vec<Stmt>,
        conditions: Vec<Condition>,
        operators: Vec<String>,
        line: usize,
    },
    Switch {
        var: String,
        cases: Vec<Case>,
        default: Option<Vec<Stmt>>,
        line: usize,
    },
    Beep { freq: Expr, duration: Expr, line: usize },
    Return { value: Option<Expr>, line: usize },
    Swap { var1: String, var2: String, line: usize },
    FunctionDef {
        name: String,
        params: Vec<String>,
        body: Vec<Stmt>,
        line: usize,
    },
    TemplateDef {
        name: String,
        params: Vec<String>,
        param_types: Vec<String>,
        line: usize,
    },
    ArrayAssign {
        array: String,
        index: Box<Expr>,
        value: Box<Expr>,
        line: usize,
    },
    StructureDef {
        name: String,
        fields: Vec<String>,
        line: usize,
    },
    FieldAssign {
        var: String,
        field: String,
        value: Box<Expr>,
        line: usize,
    },
}

impl Stmt {
    pub fn set_line(&mut self, line: usize) {
        match self {
            Stmt::Comment { line: l }
            | Stmt::Break { line: l }
            | Stmt::Abort { line: l }
            | Stmt::Newline { line: l }
            | Stmt::Increment { line: l, .. }
            | Stmt::Decrement { line: l, .. }
            | Stmt::Assign { line: l, .. }
            | Stmt::GetkeyAssign { line: l, .. }
            | Stmt::FuncAssign { line: l, .. }
            | Stmt::TemplateAssign { line: l, .. }
            | Stmt::FunctionCall { line: l, .. }
            | Stmt::TemplateCall { line: l, .. }
            | Stmt::Print { line: l, .. }
            | Stmt::Input { line: l, .. }
            | Stmt::Sleep { line: l, .. }
            | Stmt::Loop { line: l, .. }
            | Stmt::Exec { line: l, .. }
            | Stmt::If { line: l, .. }
            | Stmt::While { line: l, .. }
            | Stmt::Do { line: l, .. }
            | Stmt::Switch { line: l, .. }
            | Stmt::Beep { line: l, .. }
            | Stmt::Return { line: l, .. }
            | Stmt::Swap { line: l, .. }
            | Stmt::FunctionDef { line: l, .. }
            | Stmt::TemplateDef { line: l, .. }
            | Stmt::ArrayAssign { line: l, .. }
            | Stmt::StructureDef { line: l, .. }
            | Stmt::FieldAssign { line: l, .. } => *l = line,
        }
    }

    pub fn stype(&self) -> &str {
        match self {
            Stmt::Comment { .. } => "comment",
            Stmt::Break { .. } => "break",
            Stmt::Abort { .. } => "abort",
            Stmt::Newline { .. } => "newline",
            Stmt::Increment { .. } => "increment",
            Stmt::Decrement { .. } => "decrement",
            Stmt::Assign { .. } => "assign",
            Stmt::GetkeyAssign { .. } => "getkey_assign",
            Stmt::FuncAssign { .. } => "func_assign",
            Stmt::TemplateAssign { .. } => "template_assign",
            Stmt::FunctionCall { .. } => "function_call",
            Stmt::TemplateCall { .. } => "template_call",
            Stmt::Print { .. } => "print",
            Stmt::Input { .. } => "input",
            Stmt::Sleep { .. } => "sleep",
            Stmt::Loop { .. } => "loop",
            Stmt::Exec { .. } => "exec",
            Stmt::If { .. } => "if",
            Stmt::While { .. } => "while",
            Stmt::Do { .. } => "do",
            Stmt::Switch { .. } => "switch",
            Stmt::Beep { .. } => "beep",
            Stmt::Return { .. } => "return",
            Stmt::Swap { .. } => "swap",
            Stmt::FunctionDef { .. } => "function_def",
            Stmt::TemplateDef { .. } => "template_def",
            Stmt::ArrayAssign { .. } => "array_assign",
            Stmt::StructureDef { .. } => "structure_def",
            Stmt::FieldAssign { .. } => "field_assign",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Case {
    pub value: i64,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub enum Count {
    Number { value: i64 },
    Varref { name: String },
    Forever,
}

#[derive(Debug, Clone)]
pub struct GetkeyExpr {
    pub key: JLToken,
    pub mode: String,
}

#[derive(Debug, Clone)]
pub struct FuncCall {
    pub name: String,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub struct TemplateCall {
    pub name: String,
    pub args: Vec<Expr>,
    pub arg_is_output: Vec<bool>,
    pub dll: String,
    pub cdecl: bool,
}

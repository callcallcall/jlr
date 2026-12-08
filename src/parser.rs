use crate::ast::*;
use crate::compiler::{Compiler, FuncDef, TemplateDef};
use crate::error::CompileError;
use crate::token::JLToken;
use crate::compile_err;

impl Compiler {
    pub fn parse(&mut self, source: &str) -> Result<(), CompileError> {
        self.tokens = self.tokenize(source);
        self.pos = 0;
        self.errors.clear();

        while self.pos < self.tokens.len() {
            let token = self.peek(0).cloned();
            if let Some(t) = &token {
                let line = t.line;
                if t.ttype == "KEYWORD" {
                    match t.value.as_str() {
                        "function" => {
                            if let Err(e) = self.parse_function() {
                                self.record_error(e, line);
                                self.synchronize();
                            }
                        }
                        "template" => {
                            if let Err(e) = self.parse_template() {
                                self.record_error(e, line);
                                self.synchronize();
                            }
                        }
                        "structure" => {
                            if let Err(e) = self.parse_structure_def() {
                                self.record_error(e, line);
                                self.synchronize();
                            }
                        }
                        "start" => {
                            match self.parse_main() {
                                Ok(()) => break,
                                Err(e) => {
                                    self.record_error(e, line);
                                    self.synchronize();
                                }
                            }
                        }
                        _ => {
                            self.consume();
                        }
                    }
                } else {
                    self.consume();
                }
            } else {
                break;
            }
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(CompileError::new(format!(
                "{} error(s) found while parsing",
                self.errors.len()
            )))
        }
    }

    pub fn parse_main(&mut self) -> Result<(), CompileError> {
        self.expect("KEYWORD")?;
        self.expect("COLON")?;

        while let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && t.value == "end" {
                break;
            }
            if let Some(stmt) = self.parse_statement()? {
                self.compile_statement(stmt)?;
            }
        }
        Ok(())
    }

    /// Recovery wrapper around `parse_statement_inner`. A failed statement
    /// is recorded as a non-fatal error, the parser synchronizes to the next
    /// statement boundary, and parsing continues — so a single bad line no
    /// longer aborts the whole compile and every error gets reported.
    pub fn parse_statement(&mut self) -> Result<Option<Stmt>, CompileError> {
        let start_line = self.peek(0).map(|t| t.line).unwrap_or(0);
        match self.parse_statement_inner() {
            Ok(v) => Ok(v),
            Err(e) => {
                let err_line = self.peek(0).map(|t| t.line).unwrap_or(start_line);
                self.record_error(e, err_line);
                self.synchronize();
                Ok(None)
            }
        }
    }

    pub fn parse_statement_inner(&mut self) -> Result<Option<Stmt>, CompileError> {
        let token = match self.peek(0) {
            Some(t) => t.clone(),
            None => return Ok(None),
        };

        let line_num = token.line;
        if self.preserve_comments && self.comments.contains_key(&line_num) {
            if !self.processed_lines.contains(&line_num) {
                self.processed_lines.insert(line_num);
                return Ok(Some(Stmt::Comment { line: line_num }));
            }
        }

        let start_line = line_num;

        if token.ttype == "KEYWORD" && token.value == "structure" {
            let mut stmt = self.parse_structure_def()?;
            stmt.set_line(start_line);
            return Ok(Some(stmt));
        }

        if token.ttype == "IDENTIFIER" {
            let next_token = self.peek(1).cloned();
            if let Some(nt) = &next_token {
                if nt.ttype == "INCREMENT" || nt.ttype == "DECREMENT" {
                    compile_err!(
                        "Variable references require the '$' prefix — write '${}{}' instead of '{}{}'",
                        token.value,
                        if nt.ttype == "INCREMENT" { "++" } else { "--" },
                        token.value,
                        if nt.ttype == "INCREMENT" { "++" } else { "--" }
                    );
                }
            }
            if self.peek(1).map(|t| t.ttype.as_str()) == Some("LBRACKET") {
                let mut stmt = self.parse_array_assignment()?;
                stmt.set_line(start_line);
                return Ok(Some(stmt));
            }
            if self.peek(1).map(|t| t.ttype.as_str()) == Some("DOT") {
                let mut stmt = self.parse_field_assignment()?;
                stmt.set_line(start_line);
                return Ok(Some(stmt));
            }
            if self.peek(1).map(|t| t.ttype.as_str()) == Some("ASSIGN") {
                let mut stmt = self.parse_assignment()?;
                stmt.set_line(start_line);
                return Ok(Some(stmt));
            } else {
                if self.peek(1).map(|t| t.ttype.as_str()) == Some("LPAREN") {
                    let fc = self.parse_function_call()?;
                    let mut stmt = Stmt::FunctionCall {
                        name: fc.name,
                        args: fc.args,
                        line: start_line,
                    };
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                compile_err!(
                    "'{}' is not a statement — assign to it ('{} = ...'), call it ('{}(...)'), or prefix reads with '$'",
                    token.value,
                    token.value,
                    token.value
                );
            }
        }

        if token.ttype == "VARREF" {
            let next_token = self.peek(1).cloned();
            if let Some(nt) = &next_token {
                if nt.ttype == "INCREMENT" || nt.ttype == "DECREMENT" {
                    let mut stmt = self.parse_increment_decrement()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
            }
            compile_err!(
                "'${}' cannot start a statement here; assignment targets must be bare names (e.g. 'x = 5')",
                token.value
            );
        }

        if token.ttype == "KEYWORD" {
            match token.value.as_str() {
                "print" => {
                    let mut stmt = self.parse_print()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "input" => {
                    let mut stmt = self.parse_input()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "sleep" => {
                    let mut stmt = self.parse_wait()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "loop" => {
                    let mut stmt = self.parse_loop()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "exec" => {
                    let mut stmt = self.parse_exec()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "if" => {
                    let mut stmt = self.parse_if()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "while" => {
                    let mut stmt = self.parse_while()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "do" => {
                    let mut stmt = self.parse_do()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "switch" => {
                    let mut stmt = self.parse_switch()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "break" => {
                    self.consume();
                    return Ok(Some(Stmt::Break { line: start_line }));
                }
                "abort" => {
                    self.consume();
                    return Ok(Some(Stmt::Abort { line: start_line }));
                }
                "newline" => {
                    self.consume();
                    return Ok(Some(Stmt::Newline { line: start_line }));
                }
                "beep" => {
                    let mut stmt = self.parse_beep()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "return" => {
                    let mut stmt = self.parse_return()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "swap" => {
                    let mut stmt = self.parse_swap()?;
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "call" => {
                    let fc = self.parse_function_call()?;
                    let mut stmt = Stmt::FunctionCall {
                        name: fc.name,
                        args: fc.args,
                        line: start_line,
                    };
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "calltemplate" => {
                    let tc = self.parse_template_call()?;
                    let mut stmt = Stmt::TemplateCall {
                        name: tc.name,
                        args: tc.args,
                        arg_is_output: tc.arg_is_output,
                        dll: tc.dll,
                        cdecl: tc.cdecl,
                        line: start_line,
                    };
                    stmt.set_line(start_line);
                    return Ok(Some(stmt));
                }
                "end" => {
                    self.consume();
                    return Ok(None);
                }
                _ => compile_err!(
                    "Unexpected '{}': it cannot start or end a statement here",
                    token.value
                ),
            }
        } else if token.ttype == "COLON" {
            self.consume();
            return Ok(None);
        } else {
            compile_err!(
                "Unexpected '{}' at the start of a statement",
                token.value
            );
        }
    }

    pub fn parse_increment_decrement(&mut self) -> Result<Stmt, CompileError> {
        let var_token = self.expect("VARREF")?;
        let op_token = self.consume().expect("op token");

        if op_token.ttype == "INCREMENT" {
            Ok(Stmt::Increment {
                var: var_token.value,
                amount: 1,
                line: 0,
            })
        } else if op_token.ttype == "DECREMENT" {
            Ok(Stmt::Decrement {
                var: var_token.value,
                amount: -1,
                line: 0,
            })
        } else {
            compile_err!("Expected ++ or --, got {}", op_token.ttype)
        }
    }

    pub fn parse_field_assignment(&mut self) -> Result<Stmt, CompileError> {
        let var_token = self.expect("IDENTIFIER")?;
        self.expect("DOT")?;
        let field_token = self.expect("IDENTIFIER")?;
        self.expect("ASSIGN")?;
        let value = match self.parse_expression()? {
            Some(e) => e,
            None => compile_err!("Expected value after '=' in field assignment"),
        };
        Ok(Stmt::FieldAssign {
            var: var_token.value,
            field: field_token.value,
            value: Box::new(value),
            line: 0,
        })
    }

    pub fn parse_array_assignment(&mut self) -> Result<Stmt, CompileError> {
        let var_token = self.expect("IDENTIFIER")?;
        self.expect("LBRACKET")?;
        let index = match self.parse_expression()? {
            Some(e) => e,
            None => compile_err!("Expected index expression after '['"),
        };
        self.expect("RBRACKET")?;
        self.expect("ASSIGN")?;
        let value = match self.parse_expression()? {
            Some(e) => e,
            None => compile_err!("Expected value after '=' in array assignment"),
        };
        Ok(Stmt::ArrayAssign {
            array: var_token.value,
            index: Box::new(index),
            value: Box::new(value),
            line: 0,
        })
    }

    pub fn parse_assignment(&mut self) -> Result<Stmt, CompileError> {
        let var_name = self.expect("IDENTIFIER")?.value;
        self.expect("ASSIGN")?;

        if let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && t.value == "array" {
                self.consume(); // 'array'
                self.expect("LPAREN")?;
                let size = match self.parse_expression()? {
                    Some(e) => e,
                    None => compile_err!("Expected array size after 'array('"),
                };
                self.expect("RPAREN")?;
                return Ok(Stmt::Assign {
                    var: var_name,
                    expr: Expr::ArrayCreate {
                        size: Box::new(size),
                    },
                    line: 0,
                });
            }
        }

        if let Some(t) = self.peek(0) {
            if t.ttype == "IDENTIFIER"
                && self.peek(1).map(|t| t.ttype.as_str()) == Some("LPAREN")
                && self.structures.contains_key(&t.value)
            {
                let struct_name = t.value.clone();
                self.consume(); // structure name
                self.expect("LPAREN")?;
                let mut fields: Vec<Expr> = Vec::new();
                while self.peek(0).is_some()
                    && self.peek(0).unwrap().ttype != "RPAREN"
                {
                    let expr = match self.parse_expression()? {
                        Some(e) => e,
                        None => compile_err!("Expected expression in structure construction"),
                    };
                    fields.push(expr);
                    if self.peek(0).map(|t| t.ttype.as_str()) == Some("COMMA") {
                        self.consume();
                    }
                }
                self.expect("RPAREN")?;
                return Ok(Stmt::Assign {
                    var: var_name,
                    expr: Expr::StructureCreate {
                        name: struct_name,
                        fields,
                    },
                    line: 0,
                });
            }
        }

        if let Some(t) = self.peek(0) {
            if t.ttype == "STRING" {
                let string_token = self.consume().unwrap();
                return Ok(Stmt::Assign {
                    var: var_name,
                    expr: Expr::String {
                        value: string_token.value,
                    },
                    line: 0,
                });
            }
        }

        if let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && t.value == "getkey" {
                return Ok(Stmt::GetkeyAssign {
                    var: var_name,
                    getkey_expr: self.parse_getkey()?,
                    line: 0,
                });
            }
        }

        if let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && t.value == "call" {
                let func_call = self.parse_function_call()?;
                return Ok(Stmt::FuncAssign {
                    var: var_name,
                    func_call,
                    line: 0,
                });
            }
        }

        if let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && t.value == "calltemplate" {
                let template_call = self.parse_template_call()?;
                return Ok(Stmt::TemplateAssign {
                    var: var_name,
                    template_call,
                    line: 0,
                });
            }
        }

        let expr = self.parse_expr_required("a value after '='")?;
        Ok(Stmt::Assign {
            var: var_name,
            expr,
            line: 0,
        })
    }

    pub fn parse_structure_def(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let name_token = self.expect("IDENTIFIER")?;
        let name = name_token.value.clone();

        if self.structures.contains_key(&name) {
            compile_err!("Structure '{}' already defined", name);
        }

        self.expect("LBRACE")?;
        let mut fields: Vec<String> = Vec::new();
        loop {
            match self.peek(0) {
                Some(t) if t.ttype == "IDENTIFIER" => {
                    let field_token = self.consume().unwrap();
                    fields.push(field_token.value.clone());
                }
                Some(t) if t.ttype == "COMMA" => {
                    self.consume();
                }
                _ => break,
            }
            if self.peek(0).map(|t| t.ttype.as_str()) == Some("RBRACE") {
                break;
            }
        }
        self.expect("RBRACE")?;

        if fields.is_empty() {
            compile_err!("Structure '{}' needs at least one field", name);
        }
        self.structures.insert(name.clone(), fields.clone());

        Ok(Stmt::StructureDef {
            name,
            fields,
            line: 0,
        })
    }

    pub fn parse_function_call(&mut self) -> Result<crate::ast::FuncCall, CompileError> {
        self.expect("KEYWORD")?;

        let func_name_token = self.expect("IDENTIFIER")?;
        let func_name = func_name_token.value;

        self.expect("LPAREN")?;
        let mut args: Vec<Expr> = Vec::new();

        while self.peek(0).is_some() && self.peek(0).unwrap().ttype != "RPAREN" {
            let arg = self.parse_expr_required("a function argument")?;
            args.push(arg);
            if self.peek(0).map(|t| t.ttype.as_str()) == Some("COMMA") {
                self.consume();
            }
        }

        self.expect("RPAREN")?;

        Ok(crate::ast::FuncCall {
            name: func_name,
            args,
        })
    }

    pub fn parse_print(&mut self) -> Result<Stmt, CompileError> {
        let print_line = self.peek(0).map(|t| t.line).unwrap_or(0);
        self.expect("KEYWORD")?;

        let mut args: Vec<PrintArg> = Vec::new();
        while let Some(t) = self.peek(0) {
            // Print arguments live on the same line as the `print` keyword.
            // Stopping at a line boundary keeps a following `$var++` / `$var--`
            // (whose `$var` would otherwise look like a print argument) intact.
            if t.line != print_line {
                break;
            }
            if self.print_arg_is_expression(print_line) {
                match self.parse_expression()? {
                    Some(e) => {
                        args.push(PrintArg::Expr(e));
                        continue;
                    }
                    None => compile_err!("Expected a print argument"),
                }
            }
            if t.ttype == "STRING" || t.ttype == "NUMBER" {
                args.push(PrintArg::Token(self.consume().unwrap()));
            } else if t.ttype == "VARREF"
                && self.peek(1).map(|t| t.ttype.as_str()) == Some("DOT")
            {
                let var_token = self.consume().unwrap();
                self.consume(); // DOT
                let field_token = self.expect("IDENTIFIER")?;
                args.push(PrintArg::Token(JLToken::new(
                    "FIELDACCESS",
                    format!("{}.{}", var_token.value, field_token.value),
                    var_token.line,
                )));
            } else if t.ttype == "VARREF"
                && self.peek(1).map(|t| t.ttype.as_str()) == Some("LBRACKET")
            {
                // Array subscript read used as a print argument: $arr[index]
                let var_token = self.consume().unwrap();
                self.consume(); // LBRACKET
                let index = match self.parse_operand()? {
                    Some(e) => e,
                    None => compile_err!("Expected an array index after '['"),
                };
                self.expect("RBRACKET")?;
                let index_repr = match index {
                    Expr::Number { value } => value.to_string(),
                    Expr::Varref { name } => name,
                    _ => compile_err!(
                        "Array index in a print argument must be a number or a variable"
                    ),
                };
                args.push(PrintArg::Token(JLToken::new(
                    "ARRAYINDEX",
                    format!("{}[{}]", var_token.value, index_repr),
                    var_token.line,
                )));
            } else if t.ttype == "VARREF" {
                args.push(PrintArg::Token(self.consume().unwrap()));
            } else {
                break;
            }
        }

        Ok(Stmt::Print {
            args,
            line: 0,
        })
    }

    fn print_arg_is_expression(&self, print_line: usize) -> bool {
        const ARITH: [&str; 6] = ["add", "minus", "times", "divide", "mod", "power"];
        match (self.peek(0), self.peek(1)) {
            (Some(head), Some(next)) => {
                let head_ok = head.ttype == "NUMBER" || head.ttype == "VARREF";
                head.line == print_line
                    && next.line == print_line
                    && head_ok
                    && next.ttype == "KEYWORD"
                    && ARITH.contains(&next.value.as_str())
            }
            _ => false,
        }
    }

    pub fn parse_input(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;
        let var_token = self.expect("IDENTIFIER")?;

        let mut input_type = "number".to_string();
        if self.peek(0).map(|t| t.ttype.as_str()) == Some("KEYWORD")
            && self.peek(0).unwrap().value == "as"
        {
            self.consume();
            let type_token = self.consume().unwrap();
            if type_token.value == "string" {
                input_type = "string".to_string();
            } else if type_token.value == "number" {
                input_type = "number".to_string();
            }
        }

        Ok(Stmt::Input {
            var: var_token.value,
            input_type,
            line: 0,
        })
    }

    pub fn parse_wait(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let token = match self.peek(0) {
            Some(t) => t.clone(),
            None => compile_err!("Expected number or variable after 'sleep"),
        };

        if token.ttype == "NUMBER" {
            let number_token = self.consume().unwrap();
            Ok(Stmt::Sleep {
                ms: Expr::Number {
                    value: number_token.value.parse().unwrap_or(0),
                },
                line: 0,
            })
        } else if token.ttype == "VARREF" {
            let var_token = self.consume().unwrap();
            Ok(Stmt::Sleep {
                ms: Expr::Varref {
                    name: var_token.value,
                },
                line: 0,
            })
        } else {
            compile_err!(
                "Expected number or variable after 'sleep', got {}",
                token.ttype
            )
        }
    }

    pub fn parse_loop(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;
        self.expect("COLON")?;
        let mut body: Vec<Stmt> = Vec::new();
        let mut count: Option<Count> = None;

        loop {
            let token = match self.peek(0) {
                Some(t) => t.clone(),
                None => compile_err!("Unexpected EOF inside loop"),
            };
            if token.ttype == "KEYWORD" && token.value == "endloop" {
                self.consume();
                break;
            } else if token.ttype == "KEYWORD" && token.value == "repeat" {
                self.consume();
                let count_token = self.peek(0).cloned().unwrap();
                if count_token.ttype == "NUMBER" {
                    let v = self.consume().unwrap();
                    count = Some(Count::Number {
                        value: v.value.parse().unwrap_or(0),
                    });
                } else if count_token.ttype == "VARREF" {
                    let v = self.consume().unwrap();
                    count = Some(Count::Varref { name: v.value });
                } else if count_token.ttype == "KEYWORD" && count_token.value == "forever" {
                    self.consume();
                    count = Some(Count::Forever);
                } else {
                    compile_err!("Expected number, variable, or 'forever' after repeat");
                }
            } else {
                if let Some(stmt) = self.parse_statement()? {
                    body.push(stmt);
                }
            }
        }
        let count = match count {
            Some(c) => c,
            None => compile_err!("Missing repeat count in loop"),
        };
        Ok(Stmt::Loop {
            count,
            body,
            line: 0,
        })
    }

    pub fn parse_exec(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let token = match self.peek(0) {
            Some(t) => t.clone(),
            None => compile_err!("Expected expression after 'exec'"),
        };
        let _ = token;

        let command = self.parse_expr_required("an expression after 'exec'")?;
        Ok(Stmt::Exec {
            command,
            line: 0,
        })
    }

    pub fn parse_if(&mut self) -> Result<Stmt, CompileError> {
        let token_if = self.expect("KEYWORD")?;

        let mut conditions: Vec<Condition> = Vec::new();
        let mut operators: Vec<String> = Vec::new();

        conditions.push(self.parse_single_condition()?);

        while let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && (t.value == "and" || t.value == "or") {
                let op_token = self.consume().unwrap();
                operators.push(op_token.value);
                conditions.push(self.parse_single_condition()?);
            } else {
                break;
            }
        }

        let mut then_block: Vec<Stmt> = Vec::new();
        let mut else_block: Vec<Stmt> = Vec::new();

        loop {
            let token = match self.peek(0) {
                Some(t) => t.clone(),
                None => compile_err!(
                    "Unexpected EOF inside if at line {}",
                    token_if.line
                ),
            };

            if token.ttype == "KEYWORD" {
                if token.value == "else" {
                    let else_token = self.consume().unwrap();
                    loop {
                        let t = match self.peek(0) {
                            Some(t) => t.clone(),
                            None => compile_err!(
                                "Unexpected EOF inside else block at line {}",
                                else_token.line
                            ),
                        };
                        if t.ttype == "KEYWORD" && t.value == "endif" {
                            self.consume();
                            break;
                        }
                        if let Some(stmt) = self.parse_statement()? {
                            else_block.push(stmt);
                        }
                    }
                    break;
                } else if token.value == "endif" {
                    self.consume();
                    break;
                }
            }

            if let Some(stmt) = self.parse_statement()? {
                then_block.push(stmt);
            }
        }

        Ok(Stmt::If {
            conditions,
            operators,
            then: then_block,
            els: else_block,
            line: 0,
        })
    }

    pub fn parse_while(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let mut conditions: Vec<Condition> = Vec::new();
        let mut operators: Vec<String> = Vec::new();

        conditions.push(self.parse_single_condition()?);

        while let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && (t.value == "and" || t.value == "or") {
                let op_token = self.consume().unwrap();
                operators.push(op_token.value);
                conditions.push(self.parse_single_condition()?);
            } else {
                break;
            }
        }

        let mut body: Vec<Stmt> = Vec::new();
        loop {
            let token = match self.peek(0) {
                Some(t) => t.clone(),
                None => compile_err!("Unexpected EOF inside while"),
            };


            if token.ttype == "KEYWORD" && token.value == "endwhile" {
                self.consume();
                break;
            }

            if let Some(stmt) = self.parse_statement()? {
                body.push(stmt);
            }
        }

        Ok(Stmt::While {
            conditions,
            operators,
            body,
            line: 0,
        })
    }

    pub fn parse_do(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let mut body: Vec<Stmt> = Vec::new();
        loop {
            let token = match self.peek(0) {
                Some(t) => t.clone(),
                None => compile_err!("Unexpected EOF inside do loop"),
            };

            if token.ttype == "KEYWORD" && token.value == "until" {
                break;
            }

            if let Some(stmt) = self.parse_statement()? {
                body.push(stmt);
            }
        }

        self.expect("KEYWORD")?;

        let mut conditions: Vec<Condition> = Vec::new();
        let mut operators: Vec<String> = Vec::new();

        conditions.push(self.parse_single_condition()?);

        while let Some(t) = self.peek(0) {
            if t.ttype == "KEYWORD" && (t.value == "and" || t.value == "or") {
                let op_token = self.consume().unwrap();
                operators.push(op_token.value);
                conditions.push(self.parse_single_condition()?);
            } else {
                break;
            }
        }

        Ok(Stmt::Do {
            body,
            conditions,
            operators,
            line: 0,
        })
    }

    pub fn parse_switch(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let var_token = self.expect("VARREF")?;

        let mut cases: Vec<Case> = Vec::new();
        let mut default_case: Option<Vec<Stmt>> = None;

        loop {
            let token = match self.peek(0) {
                Some(t) => t.clone(),
                None => compile_err!("Unexpected EOF inside switch"),
            };

            if token.ttype == "KEYWORD" && token.value == "endswitch" {
                self.consume();
                break;
            } else if token.ttype == "KEYWORD" && token.value == "case" {
                self.consume();
                let case_value_token = self.expect("NUMBER")?;

                let mut case_body: Vec<Stmt> = Vec::new();
                loop {
                    let next_token = match self.peek(0) {
                        Some(t) => t.clone(),
                        None => compile_err!("Unexpected EOF in case body"),
                    };
                    if next_token.ttype == "KEYWORD"
                        && (next_token.value == "case"
                            || next_token.value == "default"
                            || next_token.value == "endswitch")
                    {
                        break;
                    }
                    if let Some(stmt) = self.parse_statement()? {
                        case_body.push(stmt);
                    }
                }

                cases.push(Case {
                    value: case_value_token.value.parse().unwrap_or(0),
                    body: case_body,
                });
            } else if token.ttype == "KEYWORD" && token.value == "default" {
                self.consume();

                let mut default_body: Vec<Stmt> = Vec::new();
                loop {
                    let next_token = match self.peek(0) {
                        Some(t) => t.clone(),
                        None => compile_err!("Unexpected EOF in default body"),
                    };
                    if next_token.ttype == "KEYWORD" && next_token.value == "endswitch" {
                        break;
                    }
                    if let Some(stmt) = self.parse_statement()? {
                        default_body.push(stmt);
                    }
                }

                default_case = Some(default_body);
            }
        }

        Ok(Stmt::Switch {
            var: var_token.value,
            cases,
            default: default_case,
            line: 0,
        })
    }

    pub fn parse_beep(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let mut freq: Expr = Expr::Number { value: 750 };
        let mut duration: Expr = Expr::Number { value: 300 };

        if self.peek(0).is_some()
            && (self.peek(0).unwrap().ttype == "NUMBER"
                || self.peek(0).unwrap().ttype == "VARREF")
        {
            let freq_token = self.consume().unwrap();
            if freq_token.ttype == "NUMBER" {
                freq = Expr::Number {
                    value: freq_token.value.parse().unwrap_or(0),
                };
            } else {
                freq = Expr::Varref {
                    name: freq_token.value,
                };
            }

            if self.peek(0).is_some()
                && (self.peek(0).unwrap().ttype == "NUMBER"
                    || self.peek(0).unwrap().ttype == "VARREF")
            {
                let duration_token = self.consume().unwrap();
                if duration_token.ttype == "NUMBER" {
                    duration = Expr::Number {
                        value: duration_token.value.parse().unwrap_or(0),
                    };
                } else {
                    duration = Expr::Varref {
                        name: duration_token.value,
                    };
                }
            }
        }

        Ok(Stmt::Beep {
            freq,
            duration,
            line: 0,
        })
    }

    pub fn parse_return(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let mut return_value: Option<Expr> = None;
        if self.peek(0).is_some() {
            if self.peek(0).unwrap().ttype == "KEYWORD"
                && self.peek(0).unwrap().value == "random"
            {
                return_value = Some(self.parse_random_call()?);
            } else if self.peek(0).unwrap().ttype == "NUMBER"
                || self.peek(0).unwrap().ttype == "VARREF"
                || self.peek(0).unwrap().ttype == "STRING"
            {
                return_value = self.parse_expression()?;
            }
        }

        Ok(Stmt::Return {
            value: return_value,
            line: 0,
        })
    }

    pub fn parse_swap(&mut self) -> Result<Stmt, CompileError> {
        self.expect("KEYWORD")?;

        let var1_token = self.consume().unwrap();
        if var1_token.ttype != "VARREF" {
            compile_err!("Expected variable name after 'swap', got {}", var1_token.ttype);
        }

        let and_token = self.expect("KEYWORD")?;
        if and_token.value != "and" {
            compile_err!(
                "Expected 'and' after first variable in swap, got {}",
                and_token.value
            );
        }

        let var2_token = self.consume().unwrap();
        if var2_token.ttype != "VARREF" {
            compile_err!(
                "Expected variable name after 'and', got {}",
                var2_token.ttype
            );
        }

        Ok(Stmt::Swap {
            var1: var1_token.value,
            var2: var2_token.value,
            line: 0,
        })
    }

    pub fn parse_function(&mut self) -> Result<(), CompileError> {
        self.expect("KEYWORD")?;

        let func_name_token = self.expect("IDENTIFIER")?;
        let func_name = func_name_token.value;

        self.expect("LPAREN")?;
        let mut params: Vec<String> = Vec::new();

        while self.peek(0).is_some() && self.peek(0).unwrap().ttype != "RPAREN" {
            let param_token = self.expect("IDENTIFIER")?;
            params.push(param_token.value);
            if self.peek(0).map(|t| t.ttype.as_str()) == Some("COMMA") {
                self.consume();
            }
        }

        self.expect("RPAREN")?;

        self.current_function = Some(func_name.clone());

        let mut body: Vec<Stmt> = Vec::new();
        loop {
            let token = match self.peek(0) {
                Some(t) => t.clone(),
                None => compile_err!("Unexpected EOF inside function"),
            };

            if token.ttype == "KEYWORD" && token.value == "endfunction" {
                self.consume();
                break;
            }

            if let Some(stmt) = self.parse_statement()? {
                body.push(stmt);
            }
        }

        let mut param_types: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for param in params.iter() {
            param_types.insert(param.clone(), "number".to_string());

            for stmt in body.iter() {
                if self.parameter_usage_suggests_string(stmt, param) {
                    param_types.insert(param.clone(), "string".to_string());
                    break;
                }
            }
        }

        self.functions.push((
            func_name,
            FuncDef {
                params,
                body,
                return_type: "int".to_string(),
                param_types,
            },
        ));
        self.current_function = None;

        Ok(())
    }

    pub fn parse_template_call(&mut self) -> Result<crate::ast::TemplateCall, CompileError> {
        self.expect("KEYWORD")?;

        let func_name_token = self.expect("IDENTIFIER")?;
        let func_name = func_name_token.value;

        self.expect("LPAREN")?;
        let mut args: Vec<Expr> = Vec::new();
        let mut arg_is_output: Vec<bool> = Vec::new();

        while self.peek(0).is_some() && self.peek(0).unwrap().ttype != "RPAREN" {
            let mut is_output = false;
            if self.peek(0).map(|t| t.ttype.as_str()) == Some("AND") {
                self.consume();
                is_output = true;
            }

            let arg = self.parse_expr_required("a function argument")?;
            args.push(arg);
            arg_is_output.push(is_output);

            if self.peek(0).map(|t| t.ttype.as_str()) == Some("COMMA") {
                self.consume();
            }
        }

        self.expect("RPAREN")?;

        match self.peek(0) {
            Some(t) if t.ttype == "IDENTIFIER" && t.value == "dll" => {}
            _ => compile_err!(
                "calltemplate requires a dll clause (e.g. dll \"kernel32.dll\")"
            ),
        }
        self.consume();

        let dll_str = match self.expect("STRING") {
            Ok(t) => t.value,
            Err(_) => compile_err!("dll clause expects a string literal"),
        };

        let mut cdecl = false;
        if let Some(t) = self.peek(0) {
            if t.ttype == "IDENTIFIER" && t.value == "cdecl" {
                self.consume();
                cdecl = true;
            }
        }

        Ok(crate::ast::TemplateCall {
            name: func_name,
            args,
            arg_is_output,
            dll: dll_str,
            cdecl,
        })
    }

    pub fn parse_template(&mut self) -> Result<(), CompileError> {
        self.expect("KEYWORD")?;

        let func_name_token = self.expect("IDENTIFIER")?;
        let func_name = func_name_token.value;

        self.expect("LPAREN")?;
        let mut params: Vec<String> = Vec::new();
        let mut param_types: Vec<String> = Vec::new();

        while self.peek(0).is_some() && self.peek(0).unwrap().ttype != "RPAREN" {
            let mut is_output = false;
            if self.peek(0).map(|t| t.ttype.as_str()) == Some("AND") {
                self.consume();
                is_output = true;
            }

            let param_token = self.expect("IDENTIFIER")?;
            params.push(param_token.value);
            param_types.push(if is_output { "out" } else { "in" }.to_string());

            if self.peek(0).map(|t| t.ttype.as_str()) == Some("COMMA") {
                self.consume();
            }
        }

        self.expect("RPAREN")?;

        self.templates.push((
            func_name,
            TemplateDef {
                params: params.clone(),
                param_types: param_types.clone(),
            },
        ));

        self.expect("KEYWORD")?;

        Ok(())
    }

    pub fn parse_getkey(&mut self) -> Result<GetkeyExpr, CompileError> {
        self.expect("KEYWORD")?;

        let key_token = self.consume().unwrap();
        if key_token.ttype != "IDENTIFIER" && key_token.ttype != "NUMBER" {
            compile_err!("Expected key identifier after 'getkey'");
        }

        let as_token = self.expect("KEYWORD")?;
        if as_token.value != "as" {
            compile_err!("Expected 'as' after key identifier");
        }

        let mode_token = self.consume().unwrap();
        if mode_token.ttype != "IDENTIFIER" && mode_token.ttype != "KEYWORD" {
            compile_err!("Expected 'TOGGLE' or 'HOLD' after 'as'");
        }

        let mode_value = mode_token.value.clone();
        if mode_value != "TOGGLE" && mode_value != "HOLD" {
            compile_err!("Expected 'TOGGLE' or 'HOLD' after 'as'");
        }

        Ok(GetkeyExpr {
            key: key_token,
            mode: mode_value,
        })
    }

    pub fn parse_single_condition(&mut self) -> Result<Condition, CompileError> {
        if self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "VARREF"
            && self.peek(1).is_some()
            && self.peek(1).unwrap().ttype == "KEYWORD"
            && self.peek(1).unwrap().value == "length"
        {
            let var_token = self.consume().unwrap();
            self.consume();

            let op_token = self.consume().unwrap();
            if op_token.ttype != "KEYWORD" || !(op_token.value == "equal" || op_token.value == "greater" || op_token.value == "less") {
                compile_err!(
                    "Expected comparison operator after 'length', got {}",
                    op_token.ttype
                );
            }

            let right_token = self.consume().unwrap();
            if !(right_token.ttype == "NUMBER"
                || right_token.ttype == "VARREF"
                || right_token.ttype == "STRING"
                || (right_token.ttype == "KEYWORD"
                    && (right_token.value == "true" || right_token.value == "false")))
            {
                compile_err!("Invalid right operand after '{}'", op_token.value);
            }

            let left_var = var_token.value.clone();
            let _left_expr = Expr::Length { var: left_var.clone() };

            return Ok(Condition {
                left: CondLeft::Length { var: left_var },
                op: op_token,
                right: right_token,
                right_expr: None,
            });
        }

        let left_token = self.consume().unwrap();

        let next_token = match self.peek(0) {
            Some(t) => t.clone(),
            None => compile_err!("Unexpected EOF after {}", left_token.value),
        };

        if next_token.ttype == "KEYWORD"
            && (next_token.value == "equal" || next_token.value == "greater" || next_token.value == "less")
        {
            let op_token = self.consume().unwrap();

            if self.right_is_expression() {
                let right_expr = self
                    .parse_expression()?
                    .ok_or_else(|| {
                        CompileError::new(format!(
                            "Expected a right operand after '{}'",
                            op_token.value
                        ))
                        .with_line(op_token.line)
                    })?;
                let right_token = JLToken::new(
                    "EXPR",
                    right_expr.etype().to_string(),
                    op_token.line,
                );
                return Ok(Condition {
                    left: CondLeft::Token(left_token),
                    op: op_token,
                    right: right_token,
                    right_expr: Some(right_expr),
                });
            }

            let right_token = self.consume().unwrap();
            if !(right_token.ttype == "NUMBER"
                || right_token.ttype == "VARREF"
                || right_token.ttype == "STRING"
                || (right_token.ttype == "KEYWORD"
                    && (right_token.value == "true" || right_token.value == "false")))
            {
                compile_err!("Invalid right operand after '{}'", op_token.value);
            }
            return Ok(Condition {
                left: CondLeft::Token(left_token),
                op: op_token,
                right: right_token,
                right_expr: None,
            });
        } else if next_token.ttype == "ASSIGN" {
            self.consume();
            let right_token = self.consume().unwrap();
            if right_token.ttype != "NUMBER"
                && right_token.ttype != "VARREF"
            {
                compile_err!("Invalid right operand after '='");
            }
            let op_token = JLToken::new("KEYWORD", "equal", left_token.line);
            return Ok(Condition {
                left: CondLeft::Token(left_token),
                op: op_token,
                right: right_token,
                right_expr: None,
            });
        } else {
            if left_token.ttype == "VARREF"
                || (left_token.ttype == "KEYWORD"
                    && (left_token.value == "true" || left_token.value == "false"))
            {
                let op_token = JLToken::new("KEYWORD", "equal", left_token.line);
                let right_token = JLToken::new("KEYWORD", "true", left_token.line);
                return Ok(Condition {
                    left: CondLeft::Token(left_token),
                    op: op_token,
                    right: right_token,
                    right_expr: None,
                });
            } else {
                compile_err!("Invalid condition format");
            }
        }
    }

    fn right_is_expression(&self) -> bool {
        const ARITH: [&str; 6] = ["add", "minus", "times", "divide", "mod", "power"];
        match (self.peek(0), self.peek(1)) {
            (Some(head), Some(next)) => {
                let head_ok = head.ttype == "NUMBER"
                    || head.ttype == "VARREF"
                    || (head.ttype == "KEYWORD"
                        && (head.value == "true" || head.value == "false"))
                    || head.ttype == "LPAREN";
                head_ok
                    && next.ttype == "KEYWORD"
                    && ARITH.contains(&next.value.as_str())
            }
            _ => false,
        }
    }

    // Like parse_expression, but turns a missing/invalid operand into a clear
    // compile error instead of a panic. Used where an expression is required
    // (assignment RHS, `exec`, call arguments, parenthesised groups). Since
    // reads now need the '$' prefix, a bare name here is the usual culprit.
    fn parse_expr_required(&mut self, context: &str) -> Result<Expr, CompileError> {
        match self.parse_expression()? {
            Some(e) => Ok(e),
            None => compile_err!(
                "Expected {} — variable reads use the '$' prefix, e.g. '$x'",
                context
            ),
        }
    }

    pub fn parse_operand(&mut self) -> Result<Option<Expr>, CompileError> {
        let token = match self.peek(0) {
            Some(t) => t.clone(),
            None => return Ok(None),
        };

        if token.ttype == "LPAREN" {
            self.consume();
            let expr = self.parse_expr_required("an expression inside '('")?;
            if self.peek(0).is_none() || self.peek(0).unwrap().ttype != "RPAREN" {
                compile_err!("Expected closing parenthesis at line {}", token.line);
            }
            self.consume();
            return Ok(Some(expr));
        } else if token.ttype == "VARREF"
            && self.peek(1).is_some()
            && self.peek(1).unwrap().ttype == "DOT"
        {
            let var_token = self.consume().unwrap();
            self.consume();
            let field_token = self.expect("IDENTIFIER")?;
            return Ok(Some(Expr::FieldAccess {
                var: var_token.value,
                field: field_token.value,
            }));
        } else if token.ttype == "VARREF"
            && self.peek(1).is_some()
            && self.peek(1).unwrap().ttype == "KEYWORD"
            && self.peek(1).unwrap().value == "length"
        {
            let var_token = self.consume().unwrap();
            self.consume();
            return Ok(Some(Expr::Length {
                var: var_token.value,
            }));
        } else if token.ttype == "VARREF"
            && self.peek(1).is_some()
            && self.peek(1).unwrap().ttype == "LBRACKET"
        {
            let var_token = self.consume().unwrap();
            self.consume();
            let index = match self.parse_expression()? {
                Some(e) => e,
                None => compile_err!("Expected index expression after '['"),
            };
            self.expect("RBRACKET")?;
            return Ok(Some(Expr::ArrayIndex {
                array: var_token.value,
                index: Box::new(index),
            }));
        } else if token.ttype == "KEYWORD" && token.value == "newline" {
            self.consume();
            return Ok(Some(Expr::NewlineString));
        } else if token.ttype == "NUMBER" {
            self.consume();
            return Ok(Some(Expr::Number {
                value: token.value.parse().unwrap_or(0),
            }));
        } else if token.ttype == "VARREF" {
            self.consume();
            return Ok(Some(Expr::Varref {
                name: token.value,
            }));
        } else if token.ttype == "KEYWORD" && (token.value == "true" || token.value == "false") {
            self.consume();
            return Ok(Some(Expr::Boolean {
                value: if token.value == "true" { 1 } else { 0 },
            }));
        } else if token.ttype == "STRING" {
            self.consume();
            return Ok(Some(Expr::String {
                value: token.value,
            }));
        } else {
            return Ok(None);
        }
    }

    pub fn parse_primary(&mut self) -> Result<Option<Expr>, CompileError> {
        let operand = self.parse_operand()?;
        if operand.is_none() {
            return Ok(None);
        }
        let mut operand = operand.unwrap();

        while self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && self.peek(0).unwrap().value == "factorial"
        {
            self.consume();
            operand = Expr::Factorial {
                operand: Box::new(operand),
            };
        }

        Ok(Some(operand))
    }

    pub fn parse_power(&mut self) -> Result<Option<Expr>, CompileError> {
        let left = self.parse_primary()?;
        if left.is_none() {
            return Ok(None);
        }
        let mut left = left.unwrap();

        while self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && self.peek(0).unwrap().value == "power"
        {
            let op_token = self.consume().unwrap();
            let right = self.parse_primary()?;
            if right.is_none() {
                compile_err!("Expected operand after 'power' at line {}", op_token.line);
            }
            let right = right.unwrap();
            left = Expr::BinOp {
                left: Box::new(left),
                op: "power".to_string(),
                right: Box::new(right),
            };
        }

        Ok(Some(left))
    }

    pub fn parse_multiplicative(&mut self) -> Result<Option<Expr>, CompileError> {
        let left = self.parse_power()?;
        if left.is_none() {
            return Ok(None);
        }
        let mut left = left.unwrap();

        while self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && (self.peek(0).unwrap().value == "times"
                || self.peek(0).unwrap().value == "divide"
                || self.peek(0).unwrap().value == "mod")
        {
            let op_token = self.consume().unwrap();
            let op = op_token.value;
            let right = self.parse_power()?;
            if right.is_none() {
                compile_err!("Expected operand after '{}' at line {}", op, op_token.line);
            }
            let right = right.unwrap();
            left = Expr::BinOp {
                left: Box::new(left),
                op: op.clone(),
                right: Box::new(right),
            };
        }

        Ok(Some(left))
    }

    pub fn parse_additive(&mut self) -> Result<Option<Expr>, CompileError> {
        let left = self.parse_multiplicative()?;
        if left.is_none() {
            return Ok(None);
        }
        let mut left = left.unwrap();

        while self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && (self.peek(0).unwrap().value == "add" || self.peek(0).unwrap().value == "minus")
        {
            let op_token = self.consume().unwrap();
            let op = op_token.value;
            let right = self.parse_multiplicative()?;
            if right.is_none() {
                compile_err!("Expected operand after '{}' at line {}", op, op_token.line);
            }
            let right = right.unwrap();
            left = Expr::BinOp {
                left: Box::new(left),
                op: op.clone(),
                right: Box::new(right),
            };
        }

        Ok(Some(left))
    }

    pub fn parse_comparison(&mut self) -> Result<Option<Expr>, CompileError> {
        let left = self.parse_additive()?;
        if left.is_none() {
            return Ok(None);
        }
        let mut left = left.unwrap();

        while self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && (self.peek(0).unwrap().value == "equal"
                || self.peek(0).unwrap().value == "greater"
                || self.peek(0).unwrap().value == "less")
        {
            let op_token = self.consume().unwrap();
            let op = op_token.value;
            let right = self.parse_additive()?;
            if right.is_none() {
                compile_err!("Expected operand after '{}' at line {}", op, op_token.line);
            }
            let right = right.unwrap();
            left = Expr::BinOp {
                left: Box::new(left),
                op: op.clone(),
                right: Box::new(right),
            };
        }

        Ok(Some(left))
    }

    pub fn parse_expression(&mut self) -> Result<Option<Expr>, CompileError> {
        if self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && self.peek(0).unwrap().value == "random"
        {
            return Ok(Some(self.parse_random_call()?));
        }

        if self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && self.peek(0).unwrap().value == "readword"
        {
            return Ok(Some(self.parse_readword_call()?));
        }

        if self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && self.peek(0).unwrap().value == "readchar"
        {
            return Ok(Some(self.parse_readchar_call()?));
        }

        let result = self.parse_comparison()?;

        if result.is_some()
            && self.peek(0).is_some()
            && self.peek(0).unwrap().ttype == "KEYWORD"
            && self.peek(0).unwrap().value == "add"
        {
            let mut left = result.unwrap();

            while self.peek(0).is_some()
                && self.peek(0).unwrap().ttype == "KEYWORD"
                && self.peek(0).unwrap().value == "add"
            {
                let op_token = self.consume().unwrap();
                let right = self.parse_comparison()?;
                if right.is_none() {
                    compile_err!("Expected operand after '+' at line {}", op_token.line);
                }
                let right = right.unwrap();
                left = Expr::BinOp {
                    left: Box::new(left),
                    op: "add".to_string(),
                    right: Box::new(right),
                };
            }

            return Ok(Some(left));
        }

        Ok(result)
    }

    pub fn parse_readword_call(&mut self) -> Result<Expr, CompileError> {
        self.expect("KEYWORD")?;
        self.expect("LPAREN")?;

        let buffer_token = self.consume().unwrap();
        if buffer_token.ttype != "IDENTIFIER" && buffer_token.ttype != "VARREF" {
            compile_err!("Expected variable name as first argument to readword");
        }

        self.expect("COMMA")?;

        let pos_token = self.consume().unwrap();
        let pos = if pos_token.ttype == "NUMBER" {
            Expr::Number {
                value: pos_token.value.parse().unwrap_or(0),
            }
        } else if pos_token.ttype == "VARREF" {
            Expr::Varref {
                name: pos_token.value.clone(),
            }
        } else {
            compile_err!("Expected number or variable as second argument to readword");
        };

        self.expect("RPAREN")?;

        Ok(Expr::ReadWord {
            buffer: buffer_token.value,
            position: Box::new(pos),
        })
    }

    pub fn parse_readchar_call(&mut self) -> Result<Expr, CompileError> {
        self.expect("KEYWORD")?;
        self.expect("LPAREN")?;

        let buffer_token = self.consume().unwrap();
        if buffer_token.ttype != "IDENTIFIER" && buffer_token.ttype != "VARREF" {
            compile_err!("Expected variable name as first argument to readchar");
        }

        self.expect("COMMA")?;

        let pos_token = self.consume().unwrap();
        let pos = if pos_token.ttype == "NUMBER" {
            Expr::Number {
                value: pos_token.value.parse().unwrap_or(0),
            }
        } else if pos_token.ttype == "VARREF" {
            Expr::Varref {
                name: pos_token.value.clone(),
            }
        } else {
            compile_err!("Expected number or variable as second argument to readchar");
        };

        self.expect("RPAREN")?;

        Ok(Expr::ReadChar {
            buffer: buffer_token.value,
            position: Box::new(pos),
        })
    }

    pub fn get_operator_precedence(&self, op: &str) -> i64 {
        let precedence_map: std::collections::HashMap<&str, i64> = std::collections::HashMap::from([
            ("power", 4),
            ("factorial", 4),
            ("times", 3),
            ("divide", 3),
            ("mod", 3),
            ("add", 2),
            ("minus", 2),
            ("equal", 1),
            ("greater", 1),
            ("less", 1),
        ]);
        precedence_map.get(op).copied().unwrap_or(0)
    }

    pub fn parse_random_call(&mut self) -> Result<Expr, CompileError> {
        self.expect("KEYWORD")?;

        let min_token = self.consume().unwrap();
        if min_token.ttype != "NUMBER" && min_token.ttype != "VARREF" {
            compile_err!("Expected number or variable after 'random'");
        }

        let max_token = self.consume().unwrap();
        if max_token.ttype != "NUMBER" && max_token.ttype != "VARREF" {
            compile_err!("Expected number or variable after min value in 'random'");
        }

        let min = if min_token.ttype == "NUMBER" {
            Expr::Number {
                value: min_token.value.parse().unwrap_or(0),
            }
        } else {
            Expr::Varref {
                name: min_token.value,
            }
        };
        let max = if max_token.ttype == "NUMBER" {
            Expr::Number {
                value: max_token.value.parse().unwrap_or(0),
            }
        } else {
            Expr::Varref {
                name: max_token.value,
            }
        };

        Ok(Expr::Random {
            min: Box::new(min),
            max: Box::new(max),
        })
    }
}

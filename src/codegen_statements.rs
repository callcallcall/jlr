use crate::ast::{Count, Expr, Stmt};
use crate::compiler::Compiler;
use crate::error::CompileError;
use crate::compile_err;

impl Compiler {
    pub fn compile_statement(&mut self, stmt: Stmt) -> Result<(), CompileError> {
        if self.preserve_comments {
            let line_num = stmt_line(&stmt);
            for comment_line in self.current_line + 1..line_num {
                if let Some(current_comment) = self.comments.get(&comment_line) {
                    if !self.outputted_comments.contains(current_comment) {
                        self.assembly
                            .push(format!("    {}", current_comment));
                        self.outputted_comments.insert(current_comment.clone());
                    }
                }
            }

            if let Some(current_comment) = self.comments.get(&line_num) {
                if !self.outputted_comments.contains(current_comment) {
                    self.assembly.push(format!("    {}", current_comment));
                    self.outputted_comments.insert(current_comment.clone());
                }
                self.current_line = line_num;
            } else {
                self.current_line = line_num;
            }
        }

        match stmt {
            Stmt::Print { args, .. } => self.compile_print(&args),
            Stmt::Input { var, input_type, .. } => self.compile_input(&var, &input_type),
            Stmt::Assign { var, expr, .. } => self.compile_assignment(&var, &expr),
            Stmt::ArrayAssign { array, index, value, .. } => {
                self.compile_array_assign(&array, &index, &value)
            }
            Stmt::Increment { var, .. } => self.compile_increment_decrement(&var, 1),
            Stmt::Decrement { var, .. } => self.compile_increment_decrement(&var, -1),
            Stmt::GetkeyAssign { var, getkey_expr, .. } => self.compile_getkey(&var, &getkey_expr),
            Stmt::FuncAssign { var, func_call, .. } => self.compile_func_assign(&var, &func_call),
            Stmt::TemplateAssign { var, template_call, .. } => {
                self.compile_template_assign(&var, &template_call)
            }
            Stmt::FunctionCall { name, args, .. } => self.compile_function_call(&name, &args),
            Stmt::TemplateCall { name, args, arg_is_output, .. } => {
                self.compile_template_call(&name, &args, &arg_is_output)
            }
            Stmt::Exec { command, .. } => self.compile_exec(&command),
            Stmt::Loop { count, body, .. } => self.compile_loop(&count, &body),
            Stmt::Sleep { ms, .. } => self.compile_wait(&ms),
            Stmt::Newline { .. } => self.compile_newline(),
            Stmt::If { conditions, operators, then, els, .. } => {
                self.compile_if(&conditions, &operators, &then, &els)
            }
            Stmt::While { conditions, operators, body, .. } => {
                self.compile_while(&conditions, &operators, &body)
            }
            Stmt::Do { body, conditions, operators, .. } => {
                self.compile_do(&body, &conditions, &operators)
            }
            Stmt::Switch { var, cases, default, .. } => self.compile_switch(&var, &cases, &default),
            Stmt::Break { .. } => {
                if self.loop_stack.is_empty() {
                    compile_err!("Break statement not inside a loop");
                }
                let end_label = self.loop_stack.last().unwrap().end.clone();
                self.assembly.push(format!("    jmp {}", end_label));
                Ok(())
            }
            Stmt::Abort { .. } => {
                self.assembly.push("    mov eax, 1".to_string());
                self.assembly.push("    ret".to_string());
                Ok(())
            }
            Stmt::Beep { freq, duration, .. } => self.compile_beep(&freq, &duration),
            Stmt::Return { value, .. } => self.compile_return(&value),
            Stmt::Swap { var1, var2, .. } => self.compile_swap(&var1, &var2),
            Stmt::Comment { .. } => Ok(()),
            Stmt::StructureDef { .. } => Ok(()),
            Stmt::FieldAssign { var, field, value, .. } => {
                self.compile_field_assign(&var, &field, &value)
            }
            Stmt::FunctionDef { .. } => Ok(()),
            Stmt::TemplateDef { .. } => Ok(()),
        }
    }

    pub fn compile_print(&mut self, args: &[crate::token::JLToken]) -> Result<(), CompileError> {
        if args.len() == 1 {
            let arg = &args[0];
            if arg.ttype == "STRING" {
                let string_value = arg.value.clone();
                if let Some(string_label) = self.string_pool.get(&string_value) {
                    let string_label = string_label.clone();
                    self.assembly.push(format!("    push {}", string_label));
                    self.assembly.push("    call _printf".to_string());
                    self.assembly.push("    add esp, 4".to_string());
                } else {
                    let string_label = format!("str_{}", self.string_counter);
                    self.string_counter += 1;

                    if string_value == "\n" {
                        self.data_section
                            .push(format!("{} db 10, 0", string_label));
                    } else {
                        let escaped_string = string_value
                            .replace('\\', "\\\\")
                            .replace('"', "\\\"");
                        if string_value.contains('\n') {
                            let parts: Vec<&str> = string_value.split('\n').collect();
                            let mut asm_parts: Vec<String> = Vec::new();
                            for (i, part) in parts.iter().enumerate() {
                                let escaped_part = part.replace('\\', "\\\\").replace('"', "\\\"");
                                asm_parts.push(format!("\"{}\"", escaped_part));
                                if i < parts.len() - 1 {
                                    asm_parts.push("10".to_string());
                                }
                            }
                            asm_parts.push("0".to_string());
                            let asm_str = asm_parts.join(", ");
                            self.data_section
                                .push(format!("{} db {}", string_label, asm_str));
                        } else {
                            self.data_section
                                .push(format!("{} db \"{}\", 0", string_label, escaped_string));
                        }
                    }
                    self.string_pool.insert(string_value.clone(), string_label.clone());

                    self.assembly.push(format!("    push {}", string_label));
                    self.assembly.push("    call _printf".to_string());
                    self.assembly.push("    add esp, 4".to_string());
                }
            } else if arg.ttype == "FIELDACCESS" {
                let (var, field) = split_field_access(&arg.value);
                let _ = self.compile_field_access(&var, &field)?;
                self.assembly.push("    push eax".to_string());
                let format_str = "%d".to_string();
                let string_label = if let Some(l) = self.string_pool.get(&format_str) {
                    l.clone()
                } else {
                    let string_label = format!("str_{}", self.string_counter);
                    self.string_counter += 1;
                    self.data_section
                        .push(format!("{} db \"{}\", 0", string_label, format_str));
                    self.string_pool.insert(format_str.clone(), string_label.clone());
                    string_label
                };
                self.assembly.push(format!("    push {}", string_label));
                self.assembly.push("    call _printf".to_string());
                self.assembly.push("    add esp, 8".to_string());
            } else if arg.ttype == "VARREF" {
                if !self.variables.contains_key(&arg.value) {
                    self.variables
                        .insert(arg.value.clone(), format!("var_{}", arg.value));
                    self.bss_section.push(format!("var_{} resd 1", arg.value));
                }

                let var_symbol = self.variables.get(&arg.value).unwrap().clone();
                let is_string = self.string_variables.contains(&arg.value);

                if is_string {
                    self.assembly.push(format!("    push {}", var_symbol));
                } else {
                    self.assembly.push(format!("    push dword [{}]", var_symbol));
                }

                let format_str = if is_string { "%s" } else { "%d" }.to_string();
                if let Some(l) = self.string_pool.get(&format_str) {
                    let string_label = l.clone();
                    self.assembly.push(format!("    push {}", string_label));
                    self.assembly.push("    call _printf".to_string());
                    self.assembly.push("    add esp, 8".to_string());
                } else {
                    let string_label = format!("str_{}", self.string_counter);
                    self.string_counter += 1;
                    self.data_section
                        .push(format!("{} db \"{}\", 0", string_label, format_str));
                    self.string_pool.insert(format_str, string_label.clone());
                    self.assembly.push(format!("    push {}", string_label));
                    self.assembly.push("    call _printf".to_string());
                    self.assembly.push("    add esp, 8".to_string());
                }
            }
        } else if args.len() == 0 {
            if self.string_pool.contains_key("\n") {
                let string_label = self.string_pool.get("\n").unwrap().clone();
                self.assembly.push(format!("    push {}", string_label));
                self.assembly.push("    call _printf".to_string());
                self.assembly.push("    add esp, 4".to_string());
            } else {
                let string_label = format!("str_{}", self.string_counter);
                self.string_counter += 1;
                self.data_section.push(format!("{} db 10, 0", string_label));
                self.string_pool.insert("\n".to_string(), string_label.clone());
                self.assembly.push(format!("    push {}", string_label));
                self.assembly.push("    call _printf".to_string());
                self.assembly.push("    add esp, 4".to_string());
            }
        } else if args[0].ttype == "STRING" && args.len() > 1 {
            let fmt = args[0].value.clone();
            let string_label = if let Some(l) = self.string_pool.get(&fmt) {
                l.clone()
            } else {
                let string_label = format!("str_{}", self.string_counter);
                self.string_counter += 1;
                if fmt.contains('\n') {
                    let parts: Vec<&str> = fmt.split('\n').collect();
                    let mut asm_parts: Vec<String> = Vec::new();
                    for (i, part) in parts.iter().enumerate() {
                        let escaped_part =
                            part.replace('\\', "\\\\").replace('"', "\\\"");
                        asm_parts.push(format!("\"{}\"", escaped_part));
                        if i < parts.len() - 1 {
                            asm_parts.push("10".to_string());
                        }
                    }
                    asm_parts.push("0".to_string());
                    let asm_str = asm_parts.join(", ");
                    self.data_section
                        .push(format!("{} db {}", string_label, asm_str));
                } else {
                    let escaped_fmt = fmt.replace('\\', "\\\\").replace('"', "\\\"");
                    self.data_section
                        .push(format!("{} db \"{}\", 0", string_label, escaped_fmt));
                }
                self.string_pool.insert(fmt, string_label.clone());
                string_label
            };

            for arg in args[1..].iter().rev() {
                if arg.ttype == "VARREF" {
                    let varname = arg.value.clone();
                    if !self.variables.contains_key(&varname) {
                        self.variables
                            .insert(varname.clone(), format!("var_{}", varname));
                        self.bss_section.push(format!("var_{} resd 1", varname));
                    }
                    let var_symbol = self.variables.get(&varname).unwrap().clone();

                    let is_string = self.string_variables.contains(&varname);

                    if is_string {
                        self.assembly.push(format!("    push {}", var_symbol));
                    } else {
                        self.assembly.push(format!("    push dword [{}]", var_symbol));
                    }
                } else if arg.ttype == "FIELDACCESS" {
                    let (var, field) = split_field_access(&arg.value);
                    let _ = self.compile_field_access(&var, &field)?;
                    self.assembly.push("    push eax".to_string());
                } else {
                    compile_err!("Only variables can be passed after the format string");
                }
            }

            self.assembly.push(format!("    push {}", string_label));
            self.assembly.push("    call _printf".to_string());
            self.assembly
                .push(format!("    add esp, {}", 4 * args.len()));
        }
        Ok(())
    }

    pub fn compile_input(&mut self, varname: &str, input_type: &str) -> Result<(), CompileError> {
        if !self.variables.contains_key(varname) {
            self.variables.insert(varname.to_string(), format!("var_{}", varname));
            if input_type == "string" {
                self.bss_section
                    .push(format!("var_{} resb 256", varname));
                self.string_variables.insert(varname.to_string());
            } else {
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
        }

        let var_symbol = self.variables.get(varname).unwrap().clone();

        if input_type == "string" {
            let scanf_fmt = format!("scanf_fmt_{}", self.string_counter);
            self.string_counter += 1;
            self.data_section
                .push(format!("{} db \"%255s\", 0", scanf_fmt));

            self.assembly.push(format!("    push {}", var_symbol));
            self.assembly.push(format!("    push {}", scanf_fmt));
        } else {
            let scanf_fmt = format!("scanf_fmt_{}", self.string_counter);
            self.string_counter += 1;
            self.data_section.push(format!("{} db \"%d\", 0", scanf_fmt));

            self.assembly.push(format!("    push {}", var_symbol));
            self.assembly.push(format!("    push {}", scanf_fmt));
        }

        self.assembly.push("    call _scanf".to_string());
        self.assembly.push("    add esp, 8".to_string());
        Ok(())
    }

    pub fn compile_array_create(&mut self, varname: &str, size: &Expr) -> Result<(), CompileError> {
        let size_value = match size {
            Expr::Number { value } => *value,
            _ => compile_err!("Array size must be a number literal"),
        };
        if size_value <= 0 {
            compile_err!("Array size must be greater than zero");
        }

        if !self.variables.contains_key(varname) {
            self.variables
                .insert(varname.to_string(), format!("var_{}", varname));
            self.bss_section
                .push(format!("var_{} resd {}", varname, size_value));
        }
        self.arrays.insert(varname.to_string(), size_value);
        Ok(())
    }

    pub fn compile_array_assign(
        &mut self,
        array: &str,
        index: &Expr,
        value: &Expr,
    ) -> Result<(), CompileError> {
        if !self.arrays.contains_key(array) {
            compile_err!("Array '{}' not defined", array);
        }
        let var_symbol = self.variables.get(array).unwrap().clone();

        let _ = self.compile_expression(value)?;
        self.assembly.push("    push eax".to_string());

        let _ = self.compile_expression(index)?;
        self.assembly.push("    mov ecx, eax".to_string());
        self.assembly.push("    pop eax".to_string());

        self.assembly
            .push(format!("    mov dword [{} + ecx*4], eax", var_symbol));
        Ok(())
    }

    pub fn compile_assignment(&mut self, varname: &str, expr: &Expr) -> Result<(), CompileError> {
        if expr.etype() == "array_create" {
            if let Expr::ArrayCreate { size } = expr {
                return self.compile_array_create(varname, size);
            }
        }

        if expr.etype() == "structure_create" {
            if let Expr::StructureCreate { name, fields } = expr {
                return self.compile_structure_create(varname, name, fields);
            }
        }

        if !self.variables.contains_key(varname) {
            self.variables
                .insert(varname.to_string(), format!("var_{}", varname));
            if expr.etype() == "string" {
                self.bss_section
                    .push(format!("var_{} resb 256", varname));
                self.string_variables.insert(varname.to_string());
            } else if is_string_concat_expr(expr, &self.string_variables) {
                self.bss_section
                    .push(format!("var_{} resb 256", varname));
                self.string_variables.insert(varname.to_string());
            } else {
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
        }

        let var_symbol = self.variables.get(varname).unwrap().clone();

        if expr.etype() == "string" {
            if let Expr::String { value } = expr {
                let temp_label = format!("temp_str_{}", self.string_counter);
                self.string_counter += 1;
                self.data_section
                    .push(format!("{} db \"{}\", 0", temp_label, value));

                self.assembly.push(format!("    mov esi, {}", temp_label));
                self.assembly.push(format!("    mov edi, {}", var_symbol));
                self.assembly.push("    call _copy_string".to_string());
            }
        } else if is_string_concat_expr(expr, &self.string_variables) {
            self.compile_expression(expr)?;
            self.assembly.push("    mov esi, eax".to_string());
            self.assembly.push(format!("    mov edi, {}", var_symbol));
            self.assembly.push("    call _copy_string".to_string());
        } else if expr.etype() == "varref"
            && self.string_variables.contains(varref_name(expr))
        {
            let source_var = varref_name(expr);
            let source_symbol = self.variables.get(source_var).unwrap().clone();

            self.assembly.push(format!("    mov esi, {}", source_symbol));
            self.assembly.push(format!("    mov edi, {}", var_symbol));
            self.assembly.push("    call _copy_string".to_string());

            self.string_variables.insert(varname.to_string());
        } else {
            let result_reg = self.compile_expression(expr)?;
            self.assembly
                .push(format!("    mov dword [{}], {}", var_symbol, result_reg));
        }
        Ok(())
    }

    pub fn compile_increment_decrement(
        &mut self,
        varname: &str,
        amount: i64,
    ) -> Result<(), CompileError> {
        if !self.variables.contains_key(varname) {
            self.variables
                .insert(varname.to_string(), format!("var_{}", varname));
            self.bss_section.push(format!("var_{} resd 1", varname));
        }

        let var_symbol = self.variables.get(varname).unwrap().clone();

        if amount == 1 {
            self.assembly
                .push(format!("    inc dword [{}]", var_symbol));
        } else if amount == -1 {
            self.assembly
                .push(format!("    dec dword [{}]", var_symbol));
        }
        Ok(())
    }

    pub fn compile_getkey(
        &mut self,
        var_name: &str,
        getkey_expr: &crate::ast::GetkeyExpr,
    ) -> Result<(), CompileError> {
        let key_token = &getkey_expr.key;
        let mode = &getkey_expr.mode;

        if !self.variables.contains_key(var_name) {
            self.variables
                .insert(var_name.to_string(), format!("var_{}", var_name));
            self.bss_section.push(format!("var_{} resd 1", var_name));
        }

        let key_map: std::collections::HashMap<&str, &str> = std::collections::HashMap::from([
            ("A", "0x41"), ("B", "0x42"), ("C", "0x43"), ("D", "0x44"), ("E", "0x45"),
            ("F", "0x46"), ("G", "0x47"), ("H", "0x48"), ("I", "0x49"), ("J", "0x4A"),
            ("K", "0x4B"), ("L", "0x4C"), ("M", "0x4D"), ("N", "0x4E"), ("O", "0x4F"),
            ("P", "0x50"), ("Q", "0x51"), ("R", "0x52"), ("S", "0x53"), ("T", "0x54"),
            ("U", "0x55"), ("V", "0x56"), ("W", "0x57"), ("X", "0x58"), ("Y", "0x59"), ("Z", "0x5A"),
            ("0", "0x30"), ("1", "0x31"), ("2", "0x32"), ("3", "0x33"), ("4", "0x34"),
            ("5", "0x35"), ("6", "0x36"), ("7", "0x37"), ("8", "0x38"), ("9", "0x39"),
            ("F1", "0x70"), ("F2", "0x71"), ("F3", "0x72"), ("F4", "0x73"), ("F5", "0x74"),
            ("F6", "0x75"), ("F7", "0x76"), ("F8", "0x77"), ("F9", "0x78"), ("F10", "0x79"),
            ("F11", "0x7A"), ("F12", "0x7B"),
            ("UP", "0x26"), ("DOWN", "0x28"), ("LEFT", "0x25"), ("RIGHT", "0x27"),
            ("SHIFT", "0x10"), ("CTRL", "0x11"), ("ALT", "0x12"), ("CAPSLOCK", "0x14"),
            ("NUMLOCK", "0x90"), ("SCROLLLOCK", "0x91"), ("LSHIFT", "0xA0"), ("RSHIFT", "0xA1"),
            ("LCTRL", "0xA2"), ("RCTRL", "0xA3"), ("LALT", "0xA4"), ("RALT", "0xA5"),
            ("LMB", "0x01"), ("RMB", "0x02"), ("MMB", "0x04"), ("XBUTTON1", "0x05"), ("XBUTTON2", "0x06"),
            ("SPACE", "0x20"), ("ENTER", "0x0D"), ("ESC", "0x1B"), ("TAB", "0x09"), ("BACKSPACE", "0x08"),
            ("INSERT", "0x2D"), ("DELETE", "0x2E"), ("HOME", "0x24"), ("end", "0x23"), ("PAGEUP", "0x21"), ("PAGEDOWN", "0x22"),
            ("PLUS", "0xBB"), ("minus", "0xBD"), ("MULTIPLY", "0x6A"), ("divide", "0x6F"),
            ("SEMICOLON", "0xBA"), ("EQUALS", "0xBB"), ("COMMA", "0xBC"), ("PERIOD", "0xBE"), ("SLASH", "0xBF"), ("BACKSLASH", "0xDC"),
            ("TILDE", "0xC0"), ("LBRACKET", "0xDB"), ("RBRACKET", "0xDD"), ("QUOTE", "0xDE"),
        ]);

        let key_code: String;
        if key_token.ttype == "IDENTIFIER" {
            let upper = key_token.value.to_uppercase();
            if let Some(code) = key_map.get(upper.as_str()) {
                key_code = code.to_string();
            } else {
                compile_err!("Unsupported key: {}", key_token.value);
            }
        } else if key_token.ttype == "NUMBER" {
            let num_str = key_token.value.clone();
            if let Some(code) = key_map.get(num_str.as_str()) {
                key_code = code.to_string();
            } else {
                key_code = key_token.value.clone();
            }
        } else {
            compile_err!("Unsupported key: {}", key_token.value);
        }

        let key_id = self.key_counter;
        self.key_counter += 1;

        let false_label = format!("key_false_{}", key_id);
        let end_label = format!("key_end_{}", key_id);

        if mode == "HOLD" {
            self.assembly.push(format!("    push {}", key_code));
            self.assembly.push("    call _GetAsyncKeyState@4".to_string());
            self.assembly.push("    test ax, 0x8000".to_string());
            self.assembly.push(format!("    jz {}", false_label));
            self.assembly.push("    mov eax, 1".to_string());
            self.assembly.push(format!("    jmp {}", end_label));
            self.assembly.push(format!("{}:", false_label));
            self.assembly.push("    mov eax, 0".to_string());
            self.assembly.push(format!("{}:", end_label));
            self.assembly.push(format!("    mov dword [var_{}], eax", var_name));
        } else {
            let state_var = format!("key_pressed_{}", key_id);
            let toggle_var = format!("key_toggle_{}", key_id);
            self.bss_section.push(format!("{} resd 1", state_var));
            self.bss_section.push(format!("{} resd 1", toggle_var));

            let key_up_label = format!("key_up_{}", key_id);
            let end_toggle_label = format!("end_toggle_{}", key_id);

            self.assembly.push(format!("    push {}", key_code));
            self.assembly.push("    call _GetAsyncKeyState@4".to_string());
            self.assembly.push("    test ax, 0x8000".to_string());
            self.assembly.push(format!("    jz {}", key_up_label));

            self.assembly.push(format!("    cmp dword [{}], 0", state_var));
            self.assembly.push(format!("    jne {}", end_toggle_label));
            self.assembly.push(format!("    mov eax, dword [{}]", toggle_var));
            self.assembly.push("    xor eax, 1".to_string());
            self.assembly.push(format!("    mov dword [{}], eax", toggle_var));
            self.assembly.push(format!("    mov dword [var_{}], eax", var_name));
            self.assembly.push(format!("    mov dword [{}], 1", state_var));
            self.assembly.push(format!("    jmp {}", end_toggle_label));

            self.assembly.push(format!("{}:", key_up_label));
            self.assembly.push(format!("    mov dword [{}], 0", state_var));

            self.assembly.push(format!("{}:", end_toggle_label));
            self.assembly.push(format!("    mov eax, dword [{}]", toggle_var));
            self.assembly.push(format!("    mov dword [var_{}], eax", var_name));
        }
        Ok(())
    }

    pub fn compile_func_assign(
        &mut self,
        varname: &str,
        func_call: &crate::ast::FuncCall,
    ) -> Result<(), CompileError> {
        let func_name = &func_call.name;

        if let Some(func_def) = self.functions.iter().find(|(n, _)| n == func_name) {
            let _ = func_def;
            let mut is_string_result = false;
            for arg in &func_call.args {
                if arg.etype() == "string" {
                    is_string_result = true;
                    break;
                } else if arg.etype() == "varref"
                    && self.string_variables.contains(varref_name(arg))
                {
                    is_string_result = true;
                    break;
                }
            }

            if !self.variables.contains_key(varname) {
                self.variables
                    .insert(varname.to_string(), format!("var_{}", varname));
                if is_string_result {
                    self.bss_section
                        .push(format!("var_{} resb 256", varname));
                    self.string_variables.insert(varname.to_string());
                } else {
                    self.bss_section.push(format!("var_{} resd 1", varname));
                }
            }
        } else {
            if !self.variables.contains_key(varname) {
                self.variables
                    .insert(varname.to_string(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
        }

        self.compile_function_call(&func_call.name, &func_call.args)?;

        let var_symbol = self.variables.get(varname).unwrap().clone();

        let is_string = self.string_variables.contains(varname);

        if is_string {
            self.assembly.push("    mov esi, eax".to_string());
            self.assembly.push(format!("    mov edi, {}", var_symbol));
            self.assembly.push("    call _copy_string".to_string());
        } else {
            self.assembly
                .push(format!("    mov dword [{}], eax", var_symbol));
        }
        Ok(())
    }

    pub fn compile_template_assign(
        &mut self,
        varname: &str,
        template_call: &crate::ast::TemplateCall,
    ) -> Result<(), CompileError> {
        if !self.variables.contains_key(varname) {
            self.variables
                .insert(varname.to_string(), format!("var_{}", varname));
            self.bss_section.push(format!("var_{} resd 1", varname));
        }

        self.compile_template_call(
            &template_call.name,
            &template_call.args,
            &template_call.arg_is_output,
        )?;

        let var_symbol = self.variables.get(varname).unwrap().clone();
        self.assembly
            .push(format!("    mov dword [{}], eax", var_symbol));
        Ok(())
    }

    pub fn compile_function_call(
        &mut self,
        func_name: &str,
        args: &[Expr],
    ) -> Result<(), CompileError> {
        if self.functions.iter().all(|(n, _)| n != func_name) {
            compile_err!("Function '{}' not defined", func_name);
        }

        for arg in args.iter().rev() {
            if arg.etype() == "varref" {
                let varname = varref_name(arg);
                if !self.variables.contains_key(varname) {
                    self.variables
                        .insert(varname.to_string(), format!("var_{}", varname));
                    self.bss_section.push(format!("var_{} resd 1", varname));
                }

                let var_symbol = self.variables.get(varname).unwrap().clone();

                let is_string = self.string_variables.contains(varname);

                if self.arrays.contains_key(varname) {
                    self.assembly.push(format!("    push {}", var_symbol));
                } else if is_string {
                    self.assembly.push(format!("    push {}", var_symbol));
                } else {
                    self.assembly.push(format!("    push dword [{}]", var_symbol));
                }
            } else if arg.etype() == "string" {
                let result_reg = self.compile_expression(arg)?;
                self.assembly.push(format!("    push {}", result_reg));
            } else if arg.etype() == "number" {
                if let Expr::Number { value } = arg {
                    self.assembly.push(format!("    push {}", value));
                }
            } else {
                let result_reg = self.compile_expression(arg)?;
                self.assembly.push(format!("    push {}", result_reg));
            }
        }

        self.assembly.push(format!("    call _{}", func_name));

        if !args.is_empty() {
            self.assembly
                .push(format!("    add esp, {}", 4 * args.len()));
        }
        Ok(())
    }

    pub fn compile_template_call(
        &mut self,
        func_name: &str,
        args: &[Expr],
        arg_is_output: &[bool],
    ) -> Result<(), CompileError> {
        if self.templates.iter().all(|(n, _)| n != func_name) {
            compile_err!("Template '{}' not defined", func_name);
        }

        let template_id = self.label_counter;
        self.label_counter += 1;
        let _ = template_id;

        let mut output_params: Vec<(usize, String, String)> = Vec::new();

        for i in 0..args.len() {
            let arg_index = args.len() - 1 - i;
            let is_output = arg_is_output[arg_index];
            let arg = &args[arg_index];

            if is_output {
                if arg.etype() == "varref" {
                    let varname = varref_name(arg);
                    if !self.variables.contains_key(varname) {
                        self.variables
                            .insert(varname.to_string(), format!("var_{}", varname));
                        self.bss_section.push(format!("var_{} resd 1", varname));
                    }

                    let var_symbol = self.variables.get(varname).unwrap().clone();
                    self.assembly.push(format!("    push {}", var_symbol));
                    output_params.push((arg_index, varname.to_string(), var_symbol));
                } else {
                    compile_err!(
                        "Output parameter must be a variable, got {}",
                        arg.etype()
                    );
                }
            } else {
                if arg.etype() == "varref"
                    && self.string_variables.contains(varref_name(arg))
                {
                    let var_symbol = self
                        .variables
                        .get(varref_name(arg))
                        .unwrap()
                        .clone();
                    self.assembly.push(format!("    push {}", var_symbol));
                } else {
                    let result_reg = self.compile_expression(arg)?;
                    self.assembly.push(format!("    push {}", result_reg));
                }
            }
        }
        let _ = output_params;

        let common_dlls: std::collections::HashMap<&str, &str> = crate::codegen_statements::common_dlls();
        let cdecl_functions: std::collections::HashSet<&str> = crate::codegen_statements::cdecl_functions();

        let dll_name = common_dlls
            .get(func_name)
            .map(|s| s.to_string())
            .unwrap_or_else(|| "kernel32.dll".to_string());

        let func_ptr_name = format!("ptr_{}", func_name);
        let dll_handle_name = format!("hnd_{}", dll_name.replace('.', "_"));

        if !self.variables.contains_key(&dll_handle_name) {
            self.variables
                .insert(dll_handle_name.clone(), format!("var_{}", dll_handle_name));
            self.bss_section
                .push(format!("var_{} resd 1", dll_handle_name));
            self.assembly
                .push(format!("    cmp dword [var_{}], 0", dll_handle_name));
            self.assembly.push(format!("    jne {}_loaded", dll_handle_name));

            let dll_str = format!("dll_{}", dll_handle_name);
            self.data_section
                .push(format!("{} db \"{}\", 0", dll_str, dll_name));
            self.assembly.push(format!("    push {}", dll_str));
            self.assembly.push("    call _LoadLibraryA@4".to_string());
            self.assembly
                .push(format!("    mov [var_{}], eax", dll_handle_name));
            self.assembly.push(format!("{}_loaded:", dll_handle_name));
        }

        if !self.variables.contains_key(&func_ptr_name) {
            self.variables
                .insert(func_ptr_name.clone(), format!("var_{}", func_ptr_name));
            self.bss_section
                .push(format!("var_{} resd 1", func_ptr_name));

            self.assembly
                .push(format!("    cmp dword [var_{}], 0", func_ptr_name));
            self.assembly.push(format!("    jne {}_resolved", func_ptr_name));

            let func_name_str = format!("func_{}", func_name);
            self.data_section
                .push(format!("{} db \"{}\", 0", func_name_str, func_name));

            self.assembly
                .push(format!("    push {}", func_name_str));
            self.assembly
                .push(format!("    push dword [var_{}]", dll_handle_name));
            self.assembly.push("    call _GetProcAddress@8".to_string());
            self.assembly
                .push(format!("    mov [var_{}], eax", func_ptr_name));
            self.assembly.push(format!("{}_resolved:", func_ptr_name));
        }

        self.assembly
            .push(format!("    call [var_{}]", func_ptr_name));

        if cdecl_functions.contains(func_name) {
            let stack_args = args.len() as i64 * 4;
            if stack_args > 0 {
                self.assembly.push(format!("    add esp, {}", stack_args));
            }
        }
        Ok(())
    }

    pub fn compile_exec(&mut self, command: &Expr) -> Result<(), CompileError> {
        self.compile_expression(command)?;

        self.assembly.push("    push eax".to_string());

        self.assembly.push("    call _system".to_string());
        self.assembly.push("    add esp, 4".to_string());
        Ok(())
    }

    pub fn compile_loop(&mut self, count: &Count, body: &[Stmt]) -> Result<(), CompileError> {
        let loop_id = self.label_counter;
        self.label_counter += 1;

        let start_label = format!("loop_start_{}", loop_id);
        let end_label = format!("loop_end_{}", loop_id);
        self.loop_stack.push(crate::compiler::LoopFrame {
            start: start_label.clone(),
            end: end_label.clone(),
        });

        if let Count::Forever = count {
            self.assembly.push(format!("{}:", start_label));
            for inner_stmt in body {
                self.compile_statement(inner_stmt.clone())?;
            }
            self.assembly.push(format!("    jmp {}", start_label));
        } else {
            let loop_reg = self.get_available_register(body);

            if let Count::Number { value } = count {
                self.assembly
                    .push(format!("    mov {}, {}", loop_reg, value));
            } else if let Count::Varref { name } = count {
                let var_symbol = self
                    .variables
                    .get(name)
                    .map(|s| s.clone())
                    .unwrap_or_else(|| format!("var_{}", name));
                self.assembly
                    .push(format!("    mov {}, dword [{}]", loop_reg, var_symbol));
            }

            self.assembly.push(format!("{}:", start_label));

            self.used_registers.insert(loop_reg.clone());
            for inner_stmt in body {
                self.compile_statement(inner_stmt.clone())?;
            }
            self.used_registers.remove(&loop_reg);

            self.assembly.push(format!("    dec {}", loop_reg));
            self.assembly.push(format!("    jnz {}", start_label));
        }

        self.assembly.push(format!("{}:", end_label));
        self.loop_stack.pop();
        Ok(())
    }

    pub fn compile_wait(&mut self, ms: &Expr) -> Result<(), CompileError> {
        if ms.etype() == "varref" {
            let varname = varref_name(ms);
            if !self.variables.contains_key(varname) {
                self.variables
                    .insert(varname.to_string(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
            self.assembly
                .push(format!("    push dword [var_{}]", varname));
        } else {
            if let Expr::Number { value } = ms {
                self.assembly.push(format!("    push {}", value));
            }
        }
        self.assembly.push("    call _Sleep@4".to_string());
        Ok(())
    }

    pub fn compile_newline(&mut self) -> Result<(), CompileError> {
        if self.string_pool.contains_key("\n") {
            let string_label = self.string_pool.get("\n").unwrap().clone();
            self.assembly.push(format!("    push {}", string_label));
            self.assembly.push("    call _printf".to_string());
            self.assembly.push("    add esp, 4".to_string());
        } else {
            let string_label = format!("str_{}", self.string_counter);
            self.string_counter += 1;
            self.data_section.push(format!("{} db 10, 0", string_label));
            self.string_pool.insert("\n".to_string(), string_label.clone());
            self.assembly.push(format!("    push {}", string_label));
            self.assembly.push("    call _printf".to_string());
            self.assembly.push("    add esp, 4".to_string());
        }
        Ok(())
    }

    pub fn compile_if(
        &mut self,
        conditions: &[crate::ast::Condition],
        operators: &[String],
        then: &[Stmt],
        els: &[Stmt],
    ) -> Result<(), CompileError> {
        let label_id = self.label_counter;
        self.label_counter += 1;

        let then_label = format!("if_then_{}", label_id);
        let else_label = format!("if_else_{}", label_id);
        let end_label = format!("if_end_{}", label_id);

        self.compile_compound_condition(
            conditions,
            operators,
            &then_label,
            &else_label,
        )?;

        self.assembly.push(format!("{}:", then_label));
        for s in then {
            self.compile_statement(s.clone())?;
        }
        self.assembly.push(format!("    jmp {}", end_label));

        self.assembly.push(format!("{}:", else_label));
        for s in els {
            self.compile_statement(s.clone())?;
        }

        self.assembly.push(format!("{}:", end_label));
        Ok(())
    }

    pub fn compile_while(
        &mut self,
        conditions: &[crate::ast::Condition],
        operators: &[String],
        body: &[Stmt],
    ) -> Result<(), CompileError> {
        let loop_id = self.label_counter;
        self.label_counter += 1;

        let start_label = format!("while_start_{}", loop_id);
        let end_label = format!("while_end_{}", loop_id);

        self.loop_stack.push(crate::compiler::LoopFrame {
            start: start_label.clone(),
            end: end_label.clone(),
        });

        self.assembly.push(format!("{}:", start_label));

        if conditions.is_empty() {
            compile_err!("While loop must have at least one condition");
        }

        if conditions.len() == 1 {
            let cond = &conditions[0];
            let left = &cond.left;
            let op = &cond.op;
            let right = &cond.right;

            match left {
                crate::ast::CondLeft::Token(t) => {
                    if t.ttype == "NUMBER" {
                        self.assembly
                            .push(format!("    mov eax, {}", t.value));
                    } else if t.ttype == "VARREF" || t.ttype == "IDENTIFIER" {
                        let varname = t.value.clone();
                        if !self.variables.contains_key(&varname) {
                            self.variables
                                .insert(varname.clone(), format!("var_{}", varname));
                            self.bss_section
                                .push(format!("var_{} resd 1", varname));
                        }
                        self.assembly
                            .push(format!("    mov eax, dword [var_{}]", varname));
                    } else if t.ttype == "KEYWORD"
                        && (t.value == "true" || t.value == "false")
                    {
                        self.assembly.push(format!(
                            "    mov eax, {}",
                            if t.value == "true" { 1 } else { 0 }
                        ));
                    } else {
                        compile_err!("Invalid left operand in while");
                    }
                }
                crate::ast::CondLeft::Length { .. } => {
                    compile_err!("Invalid left operand in while");
                }
            }

            if right.ttype == "NUMBER" {
                self.assembly
                    .push(format!("    mov ebx, {}", right.value));
            } else if right.ttype == "VARREF" || right.ttype == "IDENTIFIER" {
                let varname = right.value.clone();
                if !self.variables.contains_key(&varname) {
                    self.variables
                        .insert(varname.clone(), format!("var_{}", varname));
                    self.bss_section
                        .push(format!("var_{} resd 1", varname));
                }
                self.assembly
                    .push(format!("    mov ebx, dword [var_{}]", varname));
            } else if right.ttype == "KEYWORD"
                && (right.value == "true" || right.value == "false")
            {
                self.assembly.push(format!(
                    "    mov ebx, {}",
                    if right.value == "true" { 1 } else { 0 }
                ));
            } else {
                compile_err!("Invalid right operand in while");
            }

            if op.value == "equal" {
                self.assembly.push("    cmp eax, ebx".to_string());
                self.assembly.push(format!("    jne {}", end_label));
            } else if op.value == "greater" {
                self.assembly.push("    cmp eax, ebx".to_string());
                self.assembly.push(format!("    jle {}", end_label));
            } else if op.value == "less" {
                self.assembly.push("    cmp eax, ebx".to_string());
                self.assembly.push(format!("    jge {}", end_label));
            } else {
                compile_err!("Unsupported while operator: {}", op.value);
            }
        } else {
            let temp_label = format!("while_cond_{}", loop_id);
            self.compile_compound_condition(
                conditions,
                operators,
                &temp_label,
                &end_label,
            )?;
            self.assembly.push(format!("{}:", temp_label));
        }

        for inner_stmt in body {
            self.compile_statement(inner_stmt.clone())?;
        }

        self.assembly.push(format!("    jmp {}", start_label));

        self.assembly.push(format!("{}:", end_label));

        self.loop_stack.pop();
        Ok(())
    }

    pub fn compile_do(
        &mut self,
        body: &[Stmt],
        conditions: &[crate::ast::Condition],
        operators: &[String],
    ) -> Result<(), CompileError> {
        let loop_id = self.label_counter;
        self.label_counter += 1;

        let start_label = format!("do_start_{}", loop_id);
        let end_label = format!("do_end_{}", loop_id);

        self.loop_stack.push(crate::compiler::LoopFrame {
            start: start_label.clone(),
            end: end_label.clone(),
        });

        self.assembly.push(format!("{}:", start_label));

        for inner_stmt in body {
            self.compile_statement(inner_stmt.clone())?;
        }

        if conditions.is_empty() {
            compile_err!("Do-until loop must have at least one condition");
        }

        if conditions.len() == 1 {
            let cond = &conditions[0];
            let left = &cond.left;
            let op = &cond.op;
            let right = &cond.right;

            match left {
                crate::ast::CondLeft::Token(t) => {
                    if t.ttype == "NUMBER" {
                        self.assembly
                            .push(format!("    mov eax, {}", t.value));
                    } else if t.ttype == "VARREF" || t.ttype == "IDENTIFIER" {
                        let varname = t.value.clone();
                        if !self.variables.contains_key(&varname) {
                            self.variables
                                .insert(varname.clone(), format!("var_{}", varname));
                            self.bss_section
                                .push(format!("var_{} resd 1", varname));
                        }
                        self.assembly
                            .push(format!("    mov eax, dword [var_{}]", varname));
                    } else if t.ttype == "KEYWORD"
                        && (t.value == "true" || t.value == "false")
                    {
                        self.assembly.push(format!(
                            "    mov eax, {}",
                            if t.value == "true" { 1 } else { 0 }
                        ));
                    } else {
                        compile_err!("Invalid left operand in do-until");
                    }
                }
                crate::ast::CondLeft::Length { .. } => {
                    compile_err!("Invalid left operand in do-until");
                }
            }

            if right.ttype == "NUMBER" {
                self.assembly
                    .push(format!("    mov ebx, {}", right.value));
            } else if right.ttype == "VARREF" || right.ttype == "IDENTIFIER" {
                let varname = right.value.clone();
                if !self.variables.contains_key(&varname) {
                    self.variables
                        .insert(varname.clone(), format!("var_{}", varname));
                    self.bss_section
                        .push(format!("var_{} resd 1", varname));
                }
                self.assembly
                    .push(format!("    mov ebx, dword [var_{}]", varname));
            } else if right.ttype == "KEYWORD"
                && (right.value == "true" || right.value == "false")
            {
                self.assembly.push(format!(
                    "    mov ebx, {}",
                    if right.value == "true" { 1 } else { 0 }
                ));
            } else {
                compile_err!("Invalid right operand in do-until");
            }

            if op.value == "equal" {
                self.assembly.push("    cmp eax, ebx".to_string());
                self.assembly.push(format!("    jne {}", start_label));
            } else if op.value == "greater" {
                self.assembly.push("    cmp eax, ebx".to_string());
                self.assembly.push(format!("    jng {}", start_label));
            } else if op.value == "less" {
                self.assembly.push("    cmp eax, ebx".to_string());
                self.assembly.push(format!("    jnl {}", start_label));
            } else {
                compile_err!("Unsupported do-until operator: {}", op.value);
            }
        } else {
            let temp_label = format!("do_cond_{}", loop_id);
            self.compile_compound_condition_until(
                conditions,
                operators,
                &start_label,
                &temp_label,
            )?;
            self.assembly.push(format!("{}:", temp_label));
        }

        self.assembly.push(format!("{}:", end_label));

        self.loop_stack.pop();
        Ok(())
    }

    pub fn compile_switch(
        &mut self,
        varname: &str,
        cases: &[crate::ast::Case],
        default: &Option<Vec<Stmt>>,
    ) -> Result<(), CompileError> {
        let switch_id = self.label_counter;
        self.label_counter += 1;

        if !self.variables.contains_key(varname) {
            self.variables
                .insert(varname.to_string(), format!("var_{}", varname));
            self.bss_section.push(format!("var_{} resd 1", varname));
        }

        self.assembly
            .push(format!("    mov eax, dword [var_{}]", varname));

        let mut case_labels: Vec<String> = Vec::new();
        let end_label = format!("switch_end_{}", switch_id);

        for i in 0..cases.len() {
            case_labels.push(format!("case_{}_{}", switch_id, i));
        }

        let default_label = if default.is_some() {
            format!("default_{}", switch_id)
        } else {
            end_label.clone()
        };

        for (i, case) in cases.iter().enumerate() {
            self.assembly
                .push(format!("    cmp eax, {}", case.value));
            self.assembly.push(format!("    je {}", case_labels[i]));
        }

        if default.is_some() {
            self.assembly.push(format!("    jmp {}", default_label));
        } else {
            self.assembly.push(format!("    jmp {}", end_label));
        }

        for (i, case) in cases.iter().enumerate() {
            self.assembly.push(format!("{}:", case_labels[i]));
            for case_stmt in &case.body {
                self.compile_statement(case_stmt.clone())?;
            }
            self.assembly.push(format!("    jmp {}", end_label));
        }

        if let Some(default_stmts) = default {
            self.assembly.push(format!("{}:", default_label));
            for default_stmt in default_stmts {
                self.compile_statement(default_stmt.clone())?;
            }
        }

        self.assembly.push(format!("{}:", end_label));
        Ok(())
    }

    pub fn compile_beep(&mut self, freq: &Expr, duration: &Expr) -> Result<(), CompileError> {
        if freq.etype() == "varref" {
            let varname = varref_name(freq);
            if !self.variables.contains_key(varname) {
                self.variables
                    .insert(varname.to_string(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
            self.assembly
                .push(format!("    push dword [var_{}]", varname));
        } else {
            if let Expr::Number { value } = freq {
                self.assembly.push(format!("    push {}", value));
            }
        }

        if duration.etype() == "varref" {
            let varname = varref_name(duration);
            if !self.variables.contains_key(varname) {
                self.variables
                    .insert(varname.to_string(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
            self.assembly
                .push(format!("    push dword [var_{}]", varname));
        } else {
            if let Expr::Number { value } = duration {
                self.assembly.push(format!("    push {}", value));
            }
        }

        self.assembly.push("    call _Beep@8".to_string());
        Ok(())
    }

    pub fn compile_return(&mut self, value: &Option<Expr>) -> Result<(), CompileError> {
        if let Some(v) = value {
            let result_reg = self.compile_expression(v)?;

            let mut is_string_return = false;
            if v.etype() == "string" {
                is_string_return = true;
            } else if v.etype() == "varref"
                && self.string_variables.contains(varref_name(v))
            {
                is_string_return = true;
            }

            if !is_string_return {
                if result_reg != "eax" {
                    self.assembly
                        .push(format!("    mov eax, {}", result_reg));
                }
            }
        } else {
            self.assembly.push("    mov eax, 0".to_string());
        }

        self.assembly.push("    mov esp, ebp".to_string());
        self.assembly.push("    pop ebp".to_string());
        self.assembly.push("    ret".to_string());
        Ok(())
    }

    pub fn compile_swap(&mut self, var1: &str, var2: &str) -> Result<(), CompileError> {
        if !self.variables.contains_key(var1) {
            self.variables.insert(var1.to_string(), format!("var_{}", var1));
            self.bss_section
                .push(format!("var_{} resb 256", var1));
            self.string_variables.insert(var1.to_string());
        }
        if !self.variables.contains_key(var2) {
            self.variables.insert(var2.to_string(), format!("var_{}", var2));
            self.bss_section
                .push(format!("var_{} resb 256", var2));
            self.string_variables.insert(var2.to_string());
        }

        let var1_symbol = self.variables.get(var1).unwrap().clone();
        let var2_symbol = self.variables.get(var2).unwrap().clone();

        let temp_buffer = format!("swap_temp_{}", self.label_counter);
        self.label_counter += 1;
        self.bss_section
            .push(format!("{} resb 256", temp_buffer));

        self.assembly.push(format!("    mov esi, {}", var1_symbol));
        self.assembly.push(format!("    mov edi, {}", temp_buffer));
        self.assembly.push("    call _copy_string".to_string());

        self.assembly.push(format!("    mov esi, {}", var2_symbol));
        self.assembly.push(format!("    mov edi, {}", var1_symbol));
        self.assembly.push("    call _copy_string".to_string());

        self.assembly.push(format!("    mov esi, {}", temp_buffer));
        self.assembly.push(format!("    mov edi, {}", var2_symbol));
        self.assembly.push("    call _copy_string".to_string());
        Ok(())
    }
}

fn varref_name(expr: &Expr) -> &str {
    match expr {
        Expr::Varref { name } => name,
        _ => "",
    }
}

fn is_string_concat_expr(expr: &Expr, string_variables: &std::collections::HashSet<String>) -> bool {
    match expr {
        Expr::BinOp { op, left, right, .. } => op == "add"
            && (left.etype() == "string"
                || right.etype() == "string"
                || (left.etype() == "varref"
                    && string_variables.contains(varref_name(left)))
                || (right.etype() == "varref"
                    && string_variables.contains(varref_name(right)))),
        _ => false,
    }
}

fn stmt_line(stmt: &Stmt) -> usize {
    match stmt {
        Stmt::Comment { line }
        | Stmt::Break { line }
        | Stmt::Abort { line }
        | Stmt::Newline { line }
        | Stmt::Increment { line, .. }
        | Stmt::Decrement { line, .. }
        | Stmt::Assign { line, .. }
        | Stmt::GetkeyAssign { line, .. }
        | Stmt::FuncAssign { line, .. }
        | Stmt::TemplateAssign { line, .. }
        | Stmt::FunctionCall { line, .. }
        | Stmt::TemplateCall { line, .. }
        | Stmt::Print { line, .. }
        | Stmt::Input { line, .. }
        | Stmt::Sleep { line, .. }
        | Stmt::Loop { line, .. }
        | Stmt::Exec { line, .. }
        | Stmt::If { line, .. }
        | Stmt::While { line, .. }
        | Stmt::Do { line, .. }
        | Stmt::Switch { line, .. }
        | Stmt::Beep { line, .. }
        | Stmt::Return { line, .. }
        | Stmt::Swap { line, .. }
        | Stmt::FunctionDef { line, .. }
        | Stmt::TemplateDef { line, .. }
        | Stmt::ArrayAssign { line, .. }
        | Stmt::StructureDef { line, .. }
        | Stmt::FieldAssign { line, .. } => *line,
    }
}

pub(crate) fn common_dlls() -> std::collections::HashMap<&'static str, &'static str> {
    std::collections::HashMap::from([
        ("MessageBoxA", "user32.dll"),
        ("MessageBoxW", "user32.dll"),
        ("FindWindowA", "user32.dll"),
        ("FindWindowW", "user32.dll"),
        ("SetWindowTextA", "user32.dll"),
        ("SetWindowTextW", "user32.dll"),
        ("GetWindowTextA", "user32.dll"),
        ("GetWindowTextW", "user32.dll"),
        ("ShowWindow", "user32.dll"),
        ("SetForegroundWindow", "user32.dll"),
        ("GetAsyncKeyState", "user32.dll"),
        ("GetKeyState", "user32.dll"),
        ("keybd_event", "user32.dll"),
        ("mouse_event", "user32.dll"),
        ("SendInput", "user32.dll"),
        ("GetCursorPos", "user32.dll"),
        ("SetCursorPos", "user32.dll"),
        ("CreateWindowExA", "user32.dll"),
        ("CreateWindowExW", "user32.dll"),
        ("DestroyWindow", "user32.dll"),
        ("RegisterClassExA", "user32.dll"),
        ("RegisterClassExW", "user32.dll"),
        ("GetMessageA", "user32.dll"),
        ("GetMessageW", "user32.dll"),
        ("PeekMessageA", "user32.dll"),
        ("PeekMessageW", "user32.dll"),
        ("DispatchMessageA", "user32.dll"),
        ("DispatchMessageW", "user32.dll"),
        ("TranslateMessage", "user32.dll"),
        ("EnumWindows", "user32.dll"),
        ("EnumChildWindows", "user32.dll"),
        ("GetWindowThreadProcessId", "user32.dll"),
        ("GetSystemMetrics", "user32.dll"),
        ("OpenClipboard", "user32.dll"),
        ("CloseClipboard", "user32.dll"),
        ("EmptyClipboard", "user32.dll"),
        ("GetClipboardData", "user32.dll"),
        ("SetClipboardData", "user32.dll"),
        ("TrackPopupMenu", "user32.dll"),
        ("CreatePopupMenu", "user32.dll"),
        ("GetWindowPlacement", "user32.dll"),
        ("SetWindowPlacement", "user32.dll"),
        ("DefWindowProcA", "user32.dll"),
        ("DefWindowProcW", "user32.dll"),
        ("PostMessageA", "user32.dll"),
        ("PostMessageW", "user32.dll"),
        ("SendMessageA", "user32.dll"),
        ("SendMessageW", "user32.dll"),
        ("CreateFileA", "kernel32.dll"),
        ("CreateFileW", "kernel32.dll"),
        ("ReadFile", "kernel32.dll"),
        ("WriteFile", "kernel32.dll"),
        ("CloseHandle", "kernel32.dll"),
        ("GetFileSizeEx", "kernel32.dll"),
        ("SetFilePointerEx", "kernel32.dll"),
        ("CreateFileMappingA", "kernel32.dll"),
        ("CreateFileMappingW", "kernel32.dll"),
        ("MapViewOfFile", "kernel32.dll"),
        ("UnmapViewOfFile", "kernel32.dll"),
        ("CreateProcessA", "kernel32.dll"),
        ("CreateProcessW", "kernel32.dll"),
        ("OpenProcess", "kernel32.dll"),
        ("TerminateProcess", "kernel32.dll"),
        ("GetExitCodeProcess", "kernel32.dll"),
        ("GetCurrentProcessId", "kernel32.dll"),
        ("GetCurrentThreadId", "kernel32.dll"),
        ("CreateToolhelp32Snapshot", "kernel32.dll"),
        ("Process32First", "kernel32.dll"),
        ("Process32Next", "kernel32.dll"),
        ("Module32First", "kernel32.dll"),
        ("Module32Next", "kernel32.dll"),
        ("Thread32First", "kernel32.dll"),
        ("Thread32Next", "kernel32.dll"),
        ("VirtualAlloc", "kernel32.dll"),
        ("VirtualFree", "kernel32.dll"),
        ("VirtualAllocEx", "kernel32.dll"),
        ("VirtualFreeEx", "kernel32.dll"),
        ("VirtualProtect", "kernel32.dll"),
        ("ReadProcessMemory", "kernel32.dll"),
        ("WriteProcessMemory", "kernel32.dll"),
        ("CreateRemoteThread", "kernel32.dll"),
        ("WaitForSingleObject", "kernel32.dll"),
        ("WaitForMultipleObjects", "kernel32.dll"),
        ("CreateEventA", "kernel32.dll"),
        ("CreateEventW", "kernel32.dll"),
        ("SetEvent", "kernel32.dll"),
        ("ResetEvent", "kernel32.dll"),
        ("CreateMutexA", "kernel32.dll"),
        ("CreateMutexW", "kernel32.dll"),
        ("ReleaseMutex", "kernel32.dll"),
        ("Sleep", "kernel32.dll"),
        ("GetTickCount", "kernel32.dll"),
        ("GetTickCount64", "kernel32.dll"),
        ("QueryPerformanceCounter", "kernel32.dll"),
        ("QueryPerformanceFrequency", "kernel32.dll"),
        ("GetLastError", "kernel32.dll"),
        ("SetLastError", "kernel32.dll"),
        ("FormatMessageA", "kernel32.dll"),
        ("FormatMessageW", "kernel32.dll"),
        ("GetModuleHandleA", "kernel32.dll"),
        ("GetModuleHandleW", "kernel32.dll"),
        ("GetProcAddress", "kernel32.dll"),
        ("LoadLibraryA", "kernel32.dll"),
        ("LoadLibraryW", "kernel32.dll"),
        ("FreeLibrary", "kernel32.dll"),
        ("Beep", "kernel32.dll"),
        ("GetCommandLineA", "kernel32.dll"),
        ("GetCommandLineW", "kernel32.dll"),
        ("GetEnvironmentVariableA", "kernel32.dll"),
        ("GetEnvironmentVariableW", "kernel32.dll"),
        ("SetEnvironmentVariableA", "kernel32.dll"),
        ("SetEnvironmentVariableW", "kernel32.dll"),
        ("CreateThread", "kernel32.dll"),
        ("OpenThread", "kernel32.dll"),
        ("SuspendThread", "kernel32.dll"),
        ("ResumeThread", "kernel32.dll"),
        ("GetThreadContext", "kernel32.dll"),
        ("SetThreadContext", "kernel32.dll"),
        ("InitializeCriticalSection", "kernel32.dll"),
        ("EnterCriticalSection", "kernel32.dll"),
        ("LeaveCriticalSection", "kernel32.dll"),
        ("DeleteCriticalSection", "kernel32.dll"),
        ("GetSystemTime", "kernel32.dll"),
        ("GetLocalTime", "kernel32.dll"),
        ("SystemTimeToFileTime", "kernel32.dll"),
        ("FileTimeToSystemTime", "kernel32.dll"),
        ("GetComputerNameA", "kernel32.dll"),
        ("GetComputerNameW", "kernel32.dll"),
        ("GetVersionExA", "kernel32.dll"),
        ("GetVersionExW", "kernel32.dll"),
        ("RegOpenKeyExA", "advapi32.dll"),
        ("RegOpenKeyExW", "advapi32.dll"),
        ("RegQueryValueExA", "advapi32.dll"),
        ("RegQueryValueExW", "advapi32.dll"),
        ("RegSetValueExA", "advapi32.dll"),
        ("RegSetValueExW", "advapi32.dll"),
        ("RegCreateKeyExA", "advapi32.dll"),
        ("RegCreateKeyExW", "advapi32.dll"),
        ("RegDeleteKeyA", "advapi32.dll"),
        ("RegDeleteKeyW", "advapi32.dll"),
        ("OpenProcessToken", "advapi32.dll"),
        ("GetTokenInformation", "advapi32.dll"),
        ("AdjustTokenPrivileges", "advapi32.dll"),
        ("LookupPrivilegeValueA", "advapi32.dll"),
        ("LookupPrivilegeValueW", "advapi32.dll"),
        ("LogonUserA", "advapi32.dll"),
        ("LogonUserW", "advapi32.dll"),
        ("CreateProcessWithTokenW", "advapi32.dll"),
        ("ImpersonateLoggedOnUser", "advapi32.dll"),
        ("ShellExecuteA", "shell32.dll"),
        ("ShellExecuteW", "shell32.dll"),
        ("ShellExecuteExA", "shell32.dll"),
        ("ShellExecuteExW", "shell32.dll"),
        ("SHGetKnownFolderPath", "shell32.dll"),
        ("SHCreateDirectoryExA", "shell32.dll"),
        ("SHCreateDirectoryExW", "shell32.dll"),
        ("PathCombineA", "shlwapi.dll"),
        ("PathCombineW", "shlwapi.dll"),
        ("PathFileExistsA", "shlwapi.dll"),
        ("PathFileExistsW", "shlwapi.dll"),
        ("EnumProcesses", "psapi.dll"),
        ("EnumProcessModules", "psapi.dll"),
        ("GetModuleBaseNameA", "psapi.dll"),
        ("GetModuleBaseNameW", "psapi.dll"),
        ("GetModuleFileNameExA", "psapi.dll"),
        ("GetModuleFileNameExW", "psapi.dll"),
        ("InternetOpenA", "wininet.dll"),
        ("InternetOpenUrlA", "wininet.dll"),
        ("InternetReadFile", "wininet.dll"),
        ("WinHttpOpen", "winhttp.dll"),
        ("WinHttpConnect", "winhttp.dll"),
        ("WinHttpOpenRequest", "winhttp.dll"),
        ("WinHttpSendRequest", "winhttp.dll"),
        ("WinHttpReceiveResponse", "winhttp.dll"),
        ("WinHttpReadData", "winhttp.dll"),
        ("system", "msvcrt.dll"),
        ("printf", "msvcrt.dll"),
        ("scanf", "msvcrt.dll"),
        ("time", "msvcrt.dll"),
        ("sprintf", "msvcrt.dll"),
        ("sscanf", "msvcrt.dll"),
        ("malloc", "msvcrt.dll"),
        ("free", "msvcrt.dll"),
        ("atoi", "msvcrt.dll"),
        ("atof", "msvcrt.dll"),
        ("strlen", "msvcrt.dll"),
        ("strcpy", "msvcrt.dll"),
        ("strcat", "msvcrt.dll"),
        ("strcmp", "msvcrt.dll"),
    ])
}

pub(crate) fn cdecl_functions() -> std::collections::HashSet<&'static str> {
    std::collections::HashSet::from([
        "system", "printf", "scanf", "time", "sprintf", "sscanf", "malloc", "free",
        "atoi", "atof", "strlen", "strcpy", "strcat", "strcmp",
    ])
}

fn split_field_access(value: &str) -> (String, String) {
    let mut parts = value.splitn(2, '.');
    let var = parts.next().unwrap_or("").to_string();
    let field = parts.next().unwrap_or("").to_string();
    (var, field)
}


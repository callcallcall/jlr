use crate::ast::Expr;
use crate::compiler::Compiler;
use crate::error::CompileError;
use crate::compile_err;

impl Compiler {
    pub fn compile_expression(&mut self, expr: &Expr) -> Result<String, CompileError> {
        match expr {
            Expr::Number { value } => {
                self.assembly
                    .push(format!("    mov eax, {}", value));
                Ok("eax".to_string())
            }
            Expr::String { value: string_value } => {
                let string_value = string_value.clone();
                let string_label = if let Some(l) = self.string_pool.get(&string_value) {
                    l.clone()
                } else {
                    let string_label = format!("str_{}", self.string_counter);
                    self.string_counter += 1;
                    let escaped_string = string_value
                        .replace('\\', "\\\\")
                        .replace('"', "\\\"");
                    if string_value == "\n" {
                        self.data_section
                            .push(format!("{} db 10, 0", string_label));
                    } else {
                        let processed_string = string_value.replace('\n', "\", 10, \"");
                        let _ = processed_string;
                        if string_value.contains('\n') {
                            let parts: Vec<&str> = string_value.split('\n').collect();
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
                            self.data_section
                                .push(format!("{} db \"{}\", 0", string_label, escaped_string));
                        }
                    }
                    self.string_pool.insert(string_value, string_label.clone());
                    string_label
                };
                self.assembly
                    .push(format!("    mov eax, {}", string_label));
                Ok("eax".to_string())
            }
            Expr::NewlineString => {
                if self.string_pool.contains_key("\n") {
                    let string_label = self.string_pool.get("\n").unwrap().clone();
                    self.assembly
                        .push(format!("    mov eax, {}", string_label));
                } else {
                    let string_label = format!("str_newline_{}", self.string_counter);
                    self.string_counter += 1;
                    self.data_section
                        .push(format!("{} db 10, 0", string_label));
                    self.string_pool.insert("\n".to_string(), string_label.clone());
                    self.assembly
                        .push(format!("    mov eax, {}", string_label));
                }
                Ok("eax".to_string())
            }
            Expr::Boolean { value } => {
                self.assembly
                    .push(format!("    mov eax, {}", value));
                Ok("eax".to_string())
            }
            Expr::Varref { name } => {
                let varname = name.clone();
                if !self.variables.contains_key(&varname) {
                    self.variables
                        .insert(varname.clone(), format!("var_{}", varname));
                    self.bss_section.push(format!("var_{} resd 1", varname));
                }

                let var_symbol = self.variables.get(&varname).unwrap().clone();

                let is_string = self.string_variables.contains(&varname);

                if is_string {
                    self.assembly
                        .push(format!("    mov eax, {}", var_symbol));
                } else {
                    self.assembly
                        .push(format!("    mov eax, dword [{}]", var_symbol));
                }
                Ok("eax".to_string())
            }
            Expr::Length { .. } => {
                self.compile_length(expr)
            }
            Expr::ArrayCreate { .. } => {
                compile_err!("Array creation is only allowed in an assignment")
            }
            Expr::StructureCreate { .. } => compile_err!("StructureCreate is only allowed in an assignment"),
            Expr::FieldAccess { var, field } => {
                self.compile_field_access(var, field)
            }
            Expr::ArrayIndex { array, index } => {
                self.compile_array_index(array, index)
            }
            Expr::ReadWord { .. } => self.compile_readword(expr),
            Expr::ReadChar { .. } => self.compile_readchar(expr),
            Expr::Random { .. } => self.compile_random(expr),
            Expr::Factorial { operand } => {
                let operand_reg = self.compile_expression(operand)?;

                let fact_var_name = format!("fact_input_{}", self.label_counter);
                self.label_counter += 1;

                if !self.variables.contains_key(&fact_var_name) {
                    self.variables
                        .insert(fact_var_name.clone(), format!("var_{}", fact_var_name));
                    self.bss_section
                        .push(format!("var_{} resd 1", fact_var_name));
                }

                let fact_var_symbol = self.variables.get(&fact_var_name).unwrap().clone();
                self.assembly
                    .push(format!("    mov dword [{}], {}", fact_var_symbol, operand_reg));

                self.assembly.push("    mov eax, 1".to_string());

                let loop_label = format!("fact_loop_{}", self.label_counter);
                let end_label = format!("fact_end_{}", self.label_counter);
                self.label_counter += 1;

                self.assembly.push(format!("{}:", loop_label));
                self.assembly
                    .push(format!("    cmp dword [{}], 1", fact_var_symbol));
                self.assembly.push(format!("    jbe {}", end_label));
                self.assembly
                    .push(format!("    imul eax, dword [{}]", fact_var_symbol));
                self.assembly
                    .push(format!("    dec dword [{}]", fact_var_symbol));
                self.assembly.push(format!("    jmp {}", loop_label));
                self.assembly.push(format!("{}:", end_label));

                Ok("eax".to_string())
            }
            Expr::BinOp { left, op, right } => {
                let left_is_string = left.etype() == "string"
                    || left.etype() == "newline_string"
                    || (left.etype() == "varref"
                        && self.string_variables.contains(varref_name(left)));
                let right_is_string = right.etype() == "string"
                    || right.etype() == "newline_string"
                    || (right.etype() == "varref"
                        && self.string_variables.contains(varref_name(right)));

                if (left_is_string || right_is_string) && op == "add" {
                    self.compile_string_concat(left, right)
                } else {
                    self.compile_numeric_binop(left, op, right)
                }
            }
        }
    }

    pub fn compile_readword(&mut self, expr: &Expr) -> Result<String, CompileError> {
        let readword_id = self.label_counter;
        self.label_counter += 1;

        let buffer_name = match expr {
            Expr::ReadWord { buffer, .. } => buffer.clone(),
            _ => unreachable!(),
        };

        if !self.variables.contains_key(&buffer_name) {
            compile_err!("Variable '{}' not found in readword", buffer_name);
        }

        let buffer_symbol = self.variables.get(&buffer_name).unwrap().clone();

        let position: &Expr = match expr {
            Expr::ReadWord { position, .. } => position.as_ref(),
            _ => unreachable!(),
        };

        if position.etype() == "number" {
            if let Expr::Number { value } = position {
                self.assembly
                    .push(format!("    mov ecx, {}", value));
            }
        } else {
            let pos_var = varref_name(position).to_string();
            if !self.variables.contains_key(&pos_var) {
                self.variables
                    .insert(pos_var.clone(), format!("var_{}", pos_var));
                self.bss_section.push(format!("var_{} resd 1", pos_var));
            }
            self.assembly
                .push(format!("    mov ecx, dword [var_{}]", pos_var));
        }

        let temp_buffer = format!("readword_temp_{}", readword_id);
        self.bss_section
            .push(format!("{} resb 256", temp_buffer));

        self.assembly
            .push(format!("    mov esi, {}", buffer_symbol));
        self.assembly
            .push(format!("    mov edi, {}", temp_buffer));
        self.assembly.push("    xor edx, edx".to_string());

        let skip_spaces = format!("readword_skip_{}", readword_id);
        let find_word = format!("readword_find_{}", readword_id);
        let copy_word = format!("readword_copy_{}", readword_id);
        let done = format!("readword_done_{}", readword_id);

        self.assembly.push(format!("{}:", skip_spaces));
        self.assembly.push("    mov al, [esi]".to_string());
        self.assembly.push("    test al, al".to_string());
        self.assembly.push(format!("    jz {}", done));
        self.assembly.push("    cmp al, 32".to_string());
        self.assembly.push(format!("    je .skip_char_{}", readword_id));
        self.assembly.push("    cmp al, 9".to_string());
        self.assembly.push(format!("    je .skip_char_{}", readword_id));
        self.assembly.push("    cmp al, 10".to_string());
        self.assembly.push(format!("    je .skip_char_{}", readword_id));
        self.assembly.push("    cmp al, 13".to_string());
        self.assembly.push(format!("    je .skip_char_{}", readword_id));
        self.assembly.push(format!("    jmp {}", find_word));

        self.assembly.push(format!(".skip_char_{}:", readword_id));
        self.assembly.push("    inc esi".to_string());
        self.assembly.push(format!("    jmp {}", skip_spaces));

        self.assembly.push(format!("{}:", find_word));
        self.assembly.push("    inc edx".to_string());
        self.assembly.push("    cmp edx, ecx".to_string());
        self.assembly.push(format!("    je {}", copy_word));

        self.assembly.push(format!(".skip_word_{}:", readword_id));
        self.assembly.push("    mov al, [esi]".to_string());
        self.assembly.push("    test al, al".to_string());
        self.assembly.push(format!("    jz {}", done));
        self.assembly.push("    cmp al, 32".to_string());
        self.assembly.push(format!("    je {}", skip_spaces));
        self.assembly.push("    cmp al, 9".to_string());
        self.assembly.push(format!("    je {}", skip_spaces));
        self.assembly.push("    cmp al, 10".to_string());
        self.assembly.push(format!("    je {}", skip_spaces));
        self.assembly.push("    cmp al, 13".to_string());
        self.assembly.push(format!("    je {}", skip_spaces));
        self.assembly.push("    inc esi".to_string());
        self.assembly.push(format!("    jmp .skip_word_{}", readword_id));

        self.assembly.push(format!("{}:", copy_word));
        self.assembly.push("    mov al, [esi]".to_string());
        self.assembly.push("    test al, al".to_string());
        self.assembly.push(format!("    jz {}", done));
        self.assembly.push("    cmp al, 32".to_string());
        self.assembly.push(format!("    je {}", done));
        self.assembly.push("    cmp al, 9".to_string());
        self.assembly.push(format!("    je {}", done));
        self.assembly.push("    cmp al, 10".to_string());
        self.assembly.push(format!("    je {}", done));
        self.assembly.push("    cmp al, 13".to_string());
        self.assembly.push(format!("    je {}", done));
        self.assembly.push("    mov [edi], al".to_string());
        self.assembly.push("    inc esi".to_string());
        self.assembly.push("    inc edi".to_string());
        self.assembly.push(format!("    jmp {}", copy_word));

        self.assembly.push(format!("{}:", done));
        self.assembly.push("    mov byte [edi], 0".to_string());
        self.assembly
            .push(format!("    mov eax, {}", temp_buffer));

        Ok("eax".to_string())
    }

    pub fn compile_readchar(&mut self, expr: &Expr) -> Result<String, CompileError> {
        let readchar_id = self.label_counter;
        self.label_counter += 1;

        let buffer_name = match expr {
            Expr::ReadChar { buffer, .. } => buffer.clone(),
            _ => unreachable!(),
        };

        if !self.variables.contains_key(&buffer_name) {
            compile_err!("Variable '{}' not found in readchar", buffer_name);
        }

        let buffer_symbol = self.variables.get(&buffer_name).unwrap().clone();

        let position: &Expr = match expr {
            Expr::ReadChar { position, .. } => position.as_ref(),
            _ => unreachable!(),
        };

        if position.etype() == "number" {
            if let Expr::Number { value } = position {
                self.assembly
                    .push(format!("    mov ecx, {}", value));
            }
        } else {
            let pos_var = varref_name(position).to_string();
            if !self.variables.contains_key(&pos_var) {
                self.variables
                    .insert(pos_var.clone(), format!("var_{}", pos_var));
                self.bss_section.push(format!("var_{} resd 1", pos_var));
            }
            self.assembly
                .push(format!("    mov ecx, dword [var_{}]", pos_var));
        }

        let temp_buffer = format!("readchar_temp_{}", readchar_id);
        self.bss_section.push(format!("{} resb 2", temp_buffer));

        self.assembly
            .push(format!("    mov esi, {}", buffer_symbol));
        self.assembly.push("    add esi, ecx".to_string());

        self.assembly.push("    mov al, [esi]".to_string());

        self.assembly
            .push(format!("    mov edi, {}", temp_buffer));
        self.assembly.push("    mov [edi], al".to_string());

        self.assembly.push("    mov byte [edi+1], 0".to_string());

        self.assembly
            .push(format!("    mov eax, {}", temp_buffer));

        Ok("eax".to_string())
    }

    pub fn get_available_register(&self, body_stmts: &[crate::ast::Stmt]) -> String {
        let _ = body_stmts;
        let preferred_regs = ["ebx", "esi", "edi", "edx"];

        for reg in preferred_regs.iter() {
            if !self.used_registers.contains(*reg) {
                return reg.to_string();
            }
        }

        "ebx".to_string()
    }

    pub fn compile_random(&mut self, expr: &Expr) -> Result<String, CompileError> {
        let random_id = self.label_counter;
        self.label_counter += 1;

        let state_var_name = format!("rand_state_{}", random_id);

        if !self.variables.contains_key(&state_var_name) {
            self.variables
                .insert(state_var_name.clone(), format!("var_{}", state_var_name));
            self.bss_section
                .push(format!("var_{} resd 1", state_var_name));
        }

        let state_var_symbol = self.variables.get(&state_var_name).unwrap().clone();

        let init_label = format!("rand_init_{}", random_id);
        let done_label = format!("rand_done_{}", random_id);
        let _ = done_label;

        self.assembly
            .push(format!("    cmp dword [{}], 0", state_var_symbol));
        self.assembly.push(format!("    jne {}", init_label));
        self.assembly.push("    push 0".to_string());
        self.assembly.push("    call _time".to_string());
        self.assembly.push("    add esp, 4".to_string());
        self.assembly
            .push(format!("    mov dword [{}], eax", state_var_symbol));
        self.assembly.push(format!("{}:", init_label));

        self.assembly
            .push(format!("    mov eax, dword [{}]", state_var_symbol));
        self.assembly.push("    xor eax, eax".to_string());

        self.assembly.push("    rdtsc".to_string());
        self.assembly.push("    xor edx, edx".to_string());
        self.assembly
            .push(format!("    mov ecx, dword [{}]", state_var_symbol));
        self.assembly.push("    add eax, ecx".to_string());
        self.assembly.push("    rol eax, 7".to_string());

        self.assembly
            .push(format!("    add dword [{}], eax", state_var_symbol));
        self.assembly
            .push(format!("    mov dword [{}], eax", state_var_symbol));

        let min: &Expr = match expr {
            Expr::Random { min, .. } => min.as_ref(),
            _ => unreachable!(),
        };
        let max: &Expr = match expr {
            Expr::Random { max, .. } => max.as_ref(),
            _ => unreachable!(),
        };

        if min.etype() == "number" {
            if let Expr::Number { value } = min {
                self.assembly
                    .push(format!("    mov ecx, {}", value));
            }
        } else {
            let varname = varref_name(min).to_string();
            if !self.variables.contains_key(&varname) {
                self.variables
                    .insert(varname.clone(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
            let var_symbol = self.variables.get(&varname).unwrap().clone();
            self.assembly
                .push(format!("    mov ecx, dword [{}]", var_symbol));
        }

        if max.etype() == "number" {
            if let Expr::Number { value } = max {
                self.assembly
                    .push(format!("    mov ebx, {}", value));
            }
        } else {
            let varname = varref_name(max).to_string();
            if !self.variables.contains_key(&varname) {
                self.variables
                    .insert(varname.clone(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
            let var_symbol = self.variables.get(&varname).unwrap().clone();
            self.assembly
                .push(format!("    mov ebx, dword [{}]", var_symbol));
        }

        self.assembly.push("    sub ebx, ecx".to_string());
        self.assembly.push("    inc ebx".to_string());

        self.assembly.push("    xor edx, edx".to_string());
        self.assembly.push("    div ebx".to_string());
        self.assembly.push("    mov eax, edx".to_string());
        self.assembly.push("    add eax, ecx".to_string());

        Ok("eax".to_string())
    }

    pub fn compile_string_binop(
        &mut self,
        left: &Expr,
        op: &str,
        right: &Expr,
    ) -> Result<String, CompileError> {
        let left_addr = self.compile_expression(left)?;
        let right_addr = self.compile_expression(right)?;

        self.assembly.push("    push eax".to_string());

        if op == "add" {
            self.compile_string_concat(left, right)
        } else if op == "equal" {
            self.compile_string_compare(&left_addr, &right_addr, "equal")
        } else if op == "greater" {
            self.compile_string_compare(&left_addr, &right_addr, "greater")
        } else if op == "less" {
            self.compile_string_compare(&left_addr, &right_addr, "less")
        } else {
            compile_err!("Operation '{}' not supported with strings", op);
        }
    }

    pub fn compile_string_concat(&mut self, left: &Expr, right: &Expr) -> Result<String, CompileError> {
        let concat_id = self.label_counter;
        self.label_counter += 1;

        self.compile_expression(left)?;
        self.assembly.push("    mov ebx, eax".to_string());
        self.assembly.push("    mov esi, ebx".to_string());
        self.assembly.push("    xor ecx, ecx".to_string());
        let len_loop1 = format!("len_loop1_{}", concat_id);
        let len_loop1_done = format!("len_loop1_done_{}", concat_id);
        self.assembly.push(format!("{}:", len_loop1));
        self.assembly.push("    cmp byte [esi], 0".to_string());
        self.assembly.push(format!("    je {}", len_loop1_done));
        self.assembly.push("    inc esi".to_string());
        self.assembly.push("    inc ecx".to_string());
        self.assembly.push(format!("    jmp {}", len_loop1));
        self.assembly.push(format!("{}:", len_loop1_done));

        self.compile_expression(right)?;
        self.assembly.push("    mov esi, eax".to_string());
        self.assembly.push("    xor edx, edx".to_string());
        let len_loop2 = format!("len_loop2_{}", concat_id);
        let len_loop2_done = format!("len_loop2_done_{}", concat_id);
        self.assembly.push(format!("{}:", len_loop2));
        self.assembly.push("    cmp byte [esi], 0".to_string());
        self.assembly.push(format!("    je {}", len_loop2_done));
        self.assembly.push("    inc esi".to_string());
        self.assembly.push("    inc edx".to_string());
        self.assembly.push(format!("    jmp {}", len_loop2));
        self.assembly.push(format!("{}:", len_loop2_done));

        self.assembly.push("    add ecx, edx".to_string());
        self.assembly.push("    inc ecx".to_string());

        self.assembly.push("    push ecx".to_string());
        self.assembly.push("    push 0x40".to_string());
        self.assembly.push("    push 0x1000".to_string());
        self.assembly.push("    push ecx".to_string());
        self.assembly.push("    push 0".to_string());
        self.assembly.push("    call _VirtualAlloc@16".to_string());
        self.assembly.push("    mov edi, eax".to_string());
        self.assembly.push("    pop ecx".to_string());

        self.assembly.push("    push edi".to_string());

        self.assembly.push("    mov esi, ebx".to_string());
        let copy_loop1 = format!("copy_loop1_{}", concat_id);
        self.assembly.push(format!("{}:", copy_loop1));
        self.assembly.push("    mov al, [esi]".to_string());
        self.assembly.push("    mov [edi], al".to_string());
        self.assembly.push("    inc esi".to_string());
        self.assembly.push("    inc edi".to_string());
        self.assembly.push("    test al, al".to_string());
        self.assembly.push(format!("    jnz {}", copy_loop1));

        self.assembly.push("    dec edi".to_string());

        self.compile_expression(right)?;
        self.assembly.push("    mov esi, eax".to_string());
        let copy_loop2 = format!("copy_loop2_{}", concat_id);
        self.assembly.push(format!("{}:", copy_loop2));
        self.assembly.push("    mov al, [esi]".to_string());
        self.assembly.push("    mov [edi], al".to_string());
        self.assembly.push("    inc esi".to_string());
        self.assembly.push("    inc edi".to_string());
        self.assembly.push("    test al, al".to_string());
        self.assembly.push(format!("    jnz {}", copy_loop2));

        self.assembly.push("    pop eax".to_string());
        Ok("eax".to_string())
    }

    pub fn compile_string_compare(
        &mut self,
        left_addr: &str,
        right_addr: &str,
        comparison_type: &str,
    ) -> Result<String, CompileError> {
        let compare_id = self.label_counter;
        self.label_counter += 1;

        let compare_loop = format!("compare_loop_{}", compare_id);
        let compare_equal = format!("compare_equal_{}", compare_id);
        let compare_greater = format!("compare_greater_{}", compare_id);
        let compare_less = format!("compare_less_{}", compare_id);
        let compare_done = format!("compare_done_{}", compare_id);

        self.assembly
            .push(format!("    mov esi, {}", left_addr));
        self.assembly
            .push(format!("    mov edi, {}", right_addr));

        self.assembly.push(format!("{}:", compare_loop));
        self.assembly.push("    mov al, [esi]".to_string());
        self.assembly.push("    mov bl, [edi]".to_string());
        self.assembly.push("    cmp al, bl".to_string());
        self.assembly.push(format!("    jne {}", compare_done));
        self.assembly.push("    test al, al".to_string());
        self.assembly.push(format!("    jz {}", compare_equal));
        self.assembly.push("    inc esi".to_string());
        self.assembly.push("    inc edi".to_string());
        self.assembly.push(format!("    jmp {}", compare_loop));

        self.assembly.push(format!("{}:", compare_equal));
        if comparison_type == "equal" {
            self.assembly.push("    mov eax, 1".to_string());
        } else {
            self.assembly.push("    mov eax, 0".to_string());
        }
        self.assembly
            .push(format!("    jmp {}_final", compare_done));

        self.assembly.push(format!("{}:", compare_done));
        if comparison_type == "equal" {
            self.assembly.push("    mov eax, 0".to_string());
        } else if comparison_type == "greater" {
            self.assembly.push("    cmp al, bl".to_string());
            self.assembly.push(format!("    ja {}", compare_greater));
            self.assembly.push("    mov eax, 0".to_string());
            self.assembly
                .push(format!("    jmp {}_final", compare_done));
            self.assembly.push(format!("{}:", compare_greater));
            self.assembly.push("    mov eax, 1".to_string());
        } else if comparison_type == "less" {
            self.assembly.push("    cmp al, bl".to_string());
            self.assembly.push(format!("    jb {}", compare_less));
            self.assembly.push("    mov eax, 0".to_string());
            self.assembly
                .push(format!("    jmp {}_final", compare_done));
            self.assembly.push(format!("{}:", compare_less));
            self.assembly.push("    mov eax, 1".to_string());
        }

        self.assembly
            .push(format!("{}:", format!("{}_final", compare_done)));
        Ok("eax".to_string())
    }

    pub fn compile_numeric_binop(
        &mut self,
        left: &Expr,
        op: &str,
        right: &Expr,
    ) -> Result<String, CompileError> {
        self.compile_expression(left)?;

        self.assembly.push("    push eax".to_string());

        self.compile_expression(right)?;

        self.assembly.push("    pop ebx".to_string());

        if right.etype() == "number" || right.etype() == "boolean" {
            if op == "add" {
                self.assembly.push("    add ebx, eax".to_string());
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "minus" {
                self.assembly.push("    sub ebx, eax".to_string());
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "times" {
                self.assembly.push("    imul ebx, eax".to_string());
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "divide" {
                self.assembly.push("    mov eax, ebx".to_string());
                self.assembly.push("    mov ebx, eax".to_string());
                self.assembly.push("    mov eax, ebx".to_string());
                if let Expr::Number { value } = right {
                    self.assembly
                        .push(format!("    mov ebx, {}", value));
                }
                self.assembly.push("    cdq".to_string());
                self.assembly.push("    idiv ebx".to_string());
            } else if op == "mod" {
                self.assembly.push("    mov eax, ebx".to_string());
                if let Expr::Number { value } = right {
                    self.assembly
                        .push(format!("    mov ebx, {}", value));
                }
                self.assembly.push("    cdq".to_string());
                self.assembly.push("    idiv ebx".to_string());
                self.assembly.push("    mov eax, edx".to_string());
            } else if op == "equal" {
                self.assembly.push("    cmp ebx, eax".to_string());
                self.assembly.push("    sete al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            } else if op == "greater" {
                self.assembly.push("    cmp ebx, eax".to_string());
                self.assembly.push("    setg al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            } else if op == "less" {
                self.assembly.push("    cmp ebx, eax".to_string());
                self.assembly.push("    setl al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            } else if op == "power" {
                self.assembly.push("    push ebx".to_string());
                self.assembly.push("    mov ecx, eax".to_string());
                self.assembly.push("    mov eax, 1".to_string());
                self.assembly.push("    pop ebx".to_string());

                let power_loop = format!("power_loop_{}", self.label_counter);
                let power_end = format!("power_end_{}", self.label_counter);
                self.label_counter += 1;

                self.assembly.push(format!("{}:", power_loop));
                self.assembly.push("    test ecx, ecx".to_string());
                self.assembly.push(format!("    jz {}", power_end));
                self.assembly.push("    imul eax, ebx".to_string());
                self.assembly.push("    dec ecx".to_string());
                self.assembly.push(format!("    jmp {}", power_loop));
                self.assembly.push(format!("{}:", power_end));
            }
        } else if right.etype() == "varref" {
            let varname = varref_name(right).to_string();
            if !self.variables.contains_key(&varname) {
                self.variables
                    .insert(varname.clone(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
            let var_symbol = self.variables.get(&varname).unwrap().clone();

            if op == "add" {
                self.assembly
                    .push(format!("    add ebx, dword [{}]", var_symbol));
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "minus" {
                self.assembly
                    .push(format!("    sub ebx, dword [{}]", var_symbol));
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "times" {
                self.assembly
                    .push(format!("    imul ebx, dword [{}]", var_symbol));
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "divide" {
                self.assembly.push("    mov eax, ebx".to_string());
                self.assembly
                    .push(format!("    mov ebx, dword [{}]", var_symbol));
                self.assembly.push("    cdq".to_string());
                self.assembly.push("    idiv ebx".to_string());
            } else if op == "mod" {
                self.assembly.push("    mov eax, ebx".to_string());
                self.assembly
                    .push(format!("    mov ebx, dword [{}]", var_symbol));
                self.assembly.push("    cdq".to_string());
                self.assembly.push("    idiv ebx".to_string());
                self.assembly.push("    mov eax, edx".to_string());
            } else if op == "equal" {
                self.assembly
                    .push(format!("    cmp ebx, dword [{}]", var_symbol));
                self.assembly.push("    sete al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            } else if op == "greater" {
                self.assembly
                    .push(format!("    cmp ebx, dword [{}]", var_symbol));
                self.assembly.push("    setg al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            } else if op == "less" {
                self.assembly
                    .push(format!("    cmp ebx, dword [{}]", var_symbol));
                self.assembly.push("    setl al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            } else if op == "power" {
                self.assembly.push("    push ebx".to_string());
                self.assembly
                    .push(format!("    mov ecx, dword [{}]", var_symbol));
                self.assembly.push("    mov eax, 1".to_string());
                self.assembly.push("    pop ebx".to_string());

                let power_loop = format!("power_loop_{}", self.label_counter);
                let power_end = format!("power_end_{}", self.label_counter);
                self.label_counter += 1;

                self.assembly.push(format!("{}:", power_loop));
                self.assembly.push("    test ecx, ecx".to_string());
                self.assembly.push(format!("    jz {}", power_end));
                self.assembly.push("    imul eax, ebx".to_string());
                self.assembly.push("    dec ecx".to_string());
                self.assembly.push(format!("    jmp {}", power_loop));
                self.assembly.push(format!("{}:", power_end));
            }
        } else if right.etype() == "binop" || right.etype() == "array_index" {
            if op == "add" {
                self.assembly.push("    add ebx, eax".to_string());
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "minus" {
                self.assembly.push("    sub ebx, eax".to_string());
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "times" {
                self.assembly.push("    imul ebx, eax".to_string());
                self.assembly.push("    mov eax, ebx".to_string());
            } else if op == "divide" {
                self.assembly.push("    mov eax, ebx".to_string());
                self.assembly.push("    cdq".to_string());
                self.assembly.push("    idiv ebx".to_string());
            } else if op == "mod" {
                self.assembly.push("    mov eax, ebx".to_string());
                self.assembly.push("    cdq".to_string());
                self.assembly.push("    idiv ebx".to_string());
                self.assembly.push("    mov eax, edx".to_string());
            } else if op == "equal" {
                self.assembly.push("    cmp ebx, eax".to_string());
                self.assembly.push("    sete al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            } else if op == "greater" {
                self.assembly.push("    cmp ebx, eax".to_string());
                self.assembly.push("    setg al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            } else if op == "less" {
                self.assembly.push("    cmp ebx, eax".to_string());
                self.assembly.push("    setl al".to_string());
                self.assembly.push("    movzx eax, al".to_string());
            }
        }

        Ok("eax".to_string())
    }

    pub fn compile_field_access(&mut self, var: &str, field: &str) -> Result<String, CompileError> {
        let struct_name = self.structure_vars.get(var).cloned()
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' not defined", var)))?;
        let fields = self.structures.get(&struct_name)
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' not defined", struct_name)))?;
        let offset = fields
            .iter()
            .position(|f| f == field)
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' has no field '{}'", struct_name, field)))?;

        let var_symbol = self.variables.get(var)
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' not defined", var)))?
            .clone();

        self.assembly.push(format!("    mov eax, dword [{} + {}]", var_symbol, offset * 4));
        Ok("eax".to_string())
    }

    pub fn compile_structure_create(&mut self, target_var: &str, name: &str, fields: &[Expr]) -> Result<(), CompileError> {
        let decl_fields = self.structures.get(name).cloned()
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' not defined", name)))?;
        if fields.len() != decl_fields.len() {
            compile_err!(
                "Structure '{}' expects {} fields, got {}",
                name, decl_fields.len(), fields.len()
            );
        }

        if !self.variables.contains_key(target_var) {
            self.variables.insert(target_var.to_string(), format!("var_{}", target_var));
            self.bss_section.push(format!("var_{} resd {}", target_var, decl_fields.len()));
        }
        self.structure_vars.insert(target_var.to_string(), name.to_string());

        let var_symbol = self.variables.get(target_var).unwrap().clone();

        for (i, field_expr) in fields.iter().enumerate() {
            let _ = self.compile_expression(field_expr)?;
            self.assembly.push(format!("    mov dword [{} + {}], eax", var_symbol, i * 4));
        }

        Ok(())
    }

    pub fn compile_field_assign(&mut self, var: &str, field: &str, value: &Expr) -> Result<(), CompileError> {
        let struct_name = self.structure_vars.get(var).cloned()
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' not defined", var)))?;
        let fields = self.structures.get(&struct_name)
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' not defined", struct_name)))?;
        let offset = fields
            .iter()
            .position(|f| f == field)
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' has no field '{}'", struct_name, field)))?;

        let var_symbol = self.variables.get(var)
            .ok_or_else(|| crate::error::CompileError::new(format!("Structure '{}' not defined", var)))?
            .clone();

        let _ = self.compile_expression(value)?;
        self.assembly.push(format!("    mov dword [{} + {}], eax", var_symbol, offset * 4));
        Ok(())
    }

    pub fn compile_array_index(&mut self, array: &str, index: &Expr) -> Result<String, CompileError> {
        if !self.arrays.contains_key(array) {
            compile_err!("Array '{}' not defined", array);
        }
        let var_symbol = self.variables.get(array).unwrap().clone();

        let _ = self.compile_expression(index)?;
        self.assembly.push("    mov ecx, eax".to_string());
        self.assembly
            .push(format!("    mov eax, dword [{} + ecx*4]", var_symbol));

        Ok("eax".to_string())
    }

    pub fn compile_length(&mut self, expr: &Expr) -> Result<String, CompileError> {
        let varname = match expr {
            Expr::Length { var } => var.clone(),
            _ => unreachable!(),
        };

        if let Some(size) = self.arrays.get(&varname) {
            self.assembly.push(format!("    mov eax, {}", size));
            return Ok("eax".to_string());
        }

        if let Some(struct_name) = self.structure_vars.get(&varname) {
            if let Some(fields) = self.structures.get(struct_name) {
                self.assembly.push(format!("    mov eax, {}", fields.len()));
                return Ok("eax".to_string());
            }
        }

        if !self.variables.contains_key(&varname) {
            compile_err!(
                "Variable '{}' not found in length operation",
                varname
            );
        }

        let var_symbol = self.variables.get(&varname).unwrap().clone();

        let is_string = self.string_variables.contains(&varname);

        if !is_string {
            compile_err!(
                "Length operation can only be used on string variables, '{}' is not a string",
                varname
            );
        }

        let length_id = self.label_counter;
        self.label_counter += 1;

        self.assembly
            .push(format!("    mov esi, {}", var_symbol));
        self.assembly.push("    xor eax, eax".to_string());

        let loop_label = format!("length_loop_{}", length_id);
        let done_label = format!("length_done_{}", length_id);

        self.assembly.push(format!("{}:", loop_label));
        self.assembly.push("    cmp byte [esi+eax], 0".to_string());
        self.assembly.push(format!("    je {}", done_label));
        self.assembly.push("    inc eax".to_string());
        self.assembly.push(format!("    jmp {}", loop_label));

        self.assembly.push(format!("{}:", done_label));

        Ok("eax".to_string())
    }
}

fn varref_name(expr: &Expr) -> &str {
    match expr {
        Expr::Varref { name } => name,
        _ => "",
    }
}

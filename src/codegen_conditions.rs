use crate::ast::{CondLeft, Condition, Expr};
use crate::compiler::Compiler;
use crate::error::CompileError;
use crate::compile_err;

impl Compiler {
    pub fn compile_compound_condition_until(
        &mut self,
        conditions: &[Condition],
        operators: &[String],
        true_label: &str,
        false_label: &str,
    ) -> Result<(), CompileError> {
        if conditions.is_empty() {
            return Ok(());
        }

        if conditions.len() == 1 {
            self.compile_single_condition_until(&conditions[0], true_label, false_label)?;
            return Ok(());
        }

        let mut temp_labels: Vec<String> = Vec::new();
        for _ in 0..conditions.len() - 1 {
            temp_labels.push(format!("do_cond_temp_{}", self.label_counter));
            self.label_counter += 1;
        }

        for (i, condition) in conditions.iter().enumerate() {
            if i == 0 {
                if operators[0] == "and" {
                    self.compile_single_condition_until(condition, true_label, &temp_labels[0])?;
                } else {
                    self.compile_single_condition_until(condition, &temp_labels[0], false_label)?;
                }
            } else if i == conditions.len() - 1 {
                if operators[i - 1] == "and" {
                    self.compile_single_condition_until(condition, true_label, false_label)?;
                } else {
                    self.compile_single_condition_until(condition, false_label, true_label)?;
                }
            } else {
                if operators[i - 1] == "and" {
                    if operators[i] == "and" {
                        self.compile_single_condition_until(condition, true_label, &temp_labels[i])?;
                    } else {
                        self.compile_single_condition_until(condition, &temp_labels[i], false_label)?;
                    }
                } else {
                    if operators[i] == "and" {
                        self.compile_single_condition_until(condition, true_label, &temp_labels[i])?;
                    } else {
                        self.compile_single_condition_until(condition, &temp_labels[i], false_label)?;
                    }
                }
            }

            if i < conditions.len() - 1 {
                self.assembly.push(format!("{}:", temp_labels[i]));
            }
        }
        Ok(())
    }

    pub fn compile_single_condition_until(
        &mut self,
        condition: &Condition,
        true_label: &str,
        false_label: &str,
    ) -> Result<(), CompileError> {
        let left = &condition.left;
        let op = &condition.op;
        let right = &condition.right;

        match left {
            CondLeft::Token(t) => {
                if t.ttype == "NUMBER" {
                    self.assembly.push(format!("    mov eax, {}", t.value));
                } else if t.ttype == "VARREF" {
                    let varname = t.value.clone();
                    if !self.variables.contains_key(&varname) {
                        self.variables
                            .insert(varname.clone(), format!("var_{}", varname));
                        self.bss_section.push(format!("var_{} resd 1", varname));
                    }
                    let var_symbol = self.variables.get(&varname).unwrap().clone();
                    self.assembly
                        .push(format!("    mov eax, dword [{}]", var_symbol));
                } else if t.ttype == "KEYWORD" && (t.value == "true" || t.value == "false") {
                    self.assembly.push(format!(
                        "    mov eax, {}",
                        if t.value == "true" { 1 } else { 0 }
                    ));
                } else {
                    compile_err!("Invalid left operand in do-until condition");
                }
            }
            CondLeft::Length { var } => {
                let _ = var;
                compile_err!("Invalid left operand in do-until condition");
            }
        }

        if right.ttype == "NUMBER" {
            self.assembly.push(format!("    mov ebx, {}", right.value));
        } else if right.ttype == "VARREF" {
            let varname = right.value.clone();
            if !self.variables.contains_key(&varname) {
                self.variables
                    .insert(varname.clone(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
            }
            let var_symbol = self.variables.get(&varname).unwrap().clone();
            self.assembly
                .push(format!("    mov ebx, dword [{}]", var_symbol));
        } else if right.ttype == "KEYWORD" && (right.value == "true" || right.value == "false") {
            self.assembly.push(format!(
                "    mov ebx, {}",
                if right.value == "true" { 1 } else { 0 }
            ));
        } else {
            compile_err!("Invalid right operand in do-until condition");
        }

        if op.value == "equal" {
            self.assembly.push("    cmp eax, ebx".to_string());
            self.assembly.push(format!("    jne {}", true_label));
            self.assembly.push(format!("    jmp {}", false_label));
        } else if op.value == "greater" {
            self.assembly.push("    cmp eax, ebx".to_string());
            self.assembly.push(format!("    jng {}", true_label));
            self.assembly.push(format!("    jmp {}", false_label));
        } else if op.value == "less" {
            self.assembly.push("    cmp eax, ebx".to_string());
            self.assembly.push(format!("    jnl {}", true_label));
            self.assembly.push(format!("    jmp {}", false_label));
        } else {
            compile_err!("Unsupported do-until operator: {}", op.value);
        }
        Ok(())
    }

    pub fn compile_compound_condition(
        &mut self,
        conditions: &[Condition],
        operators: &[String],
        then_label: &str,
        else_label: &str,
    ) -> Result<(), CompileError> {
        if conditions.is_empty() {
            return Ok(());
        }

        if conditions.len() == 1 {
            self.compile_single_condition(&conditions[0], then_label, else_label)?;
            return Ok(());
        }

        let mut temp_labels: Vec<String> = Vec::new();
        for _ in 0..conditions.len() - 1 {
            temp_labels.push(format!("cond_temp_{}", self.label_counter));
            self.label_counter += 1;
        }

        for (i, condition) in conditions.iter().enumerate() {
            if i == 0 {
                if operators[0] == "and" {
                    self.compile_single_condition(condition, &temp_labels[0], else_label)?;
                } else {
                    self.compile_single_condition(condition, then_label, &temp_labels[0])?;
                }
            } else if i == conditions.len() - 1 {
                if operators[i - 1] == "and" {
                    self.compile_single_condition(condition, then_label, else_label)?;
                } else {
                    self.compile_single_condition(condition, then_label, else_label)?;
                }
            } else {
                if operators[i - 1] == "and" {
                    if operators[i] == "and" {
                        self.compile_single_condition(condition, &temp_labels[i], else_label)?;
                    } else {
                        self.compile_single_condition(condition, then_label, &temp_labels[i])?;
                    }
                } else {
                    if operators[i] == "and" {
                        self.compile_single_condition(condition, &temp_labels[i], else_label)?;
                    } else {
                        self.compile_single_condition(condition, then_label, &temp_labels[i])?;
                    }
                }
            }

            if i < conditions.len() - 1 {
                self.assembly.push(format!("{}:", temp_labels[i]));
            }
        }
        Ok(())
    }

    pub fn compile_single_condition(
        &mut self,
        condition: &Condition,
        true_label: &str,
        false_label: &str,
    ) -> Result<(), CompileError> {
        let left = &condition.left;
        let op = &condition.op;
        let right = &condition.right;

        match left {
            CondLeft::Length { var } => {
                let left_reg = self.compile_length(&Expr::Length {
                    var: var.clone(),
                })?;
                self.assembly.push(format!("    mov eax, {}", left_reg));
            }
            CondLeft::Token(t) => {
                if t.ttype == "NUMBER" {
                    self.assembly.push(format!("    mov eax, {}", t.value));
                } else if t.ttype == "VARREF" {
                    let varname = t.value.clone();
                    if !self.variables.contains_key(&varname) {
                        self.variables
                            .insert(varname.clone(), format!("var_{}", varname));
                        self.bss_section.push(format!("var_{} resd 1", varname));
                        let var_symbol = self.variables.get(&varname).unwrap().clone();
                        self.assembly
                            .push(format!("    mov dword [{}], 0", var_symbol));
                    }
                    let var_symbol = self.variables.get(&varname).unwrap().clone();

                    let is_string = self.string_variables.contains(&varname);

                    if is_string {
                        self.assembly.push(format!("    mov eax, {}", var_symbol));
                    } else {
                        self.assembly
                            .push(format!("    mov eax, dword [{}]", var_symbol));
                    }
                } else if t.ttype == "KEYWORD" && (t.value == "true" || t.value == "false") {
                    self.assembly.push(format!(
                        "    mov eax, {}",
                        if t.value == "true" { 1 } else { 0 }
                    ));
                } else {
                    compile_err!("Invalid left operand in condition");
                }
            }
        }

        if right.ttype == "NUMBER" {
            self.assembly.push(format!("    mov ebx, {}", right.value));
        } else if right.ttype == "VARREF" {
            let varname = right.value.clone();
            if !self.variables.contains_key(&varname) {
                self.variables
                    .insert(varname.clone(), format!("var_{}", varname));
                self.bss_section.push(format!("var_{} resd 1", varname));
                let var_symbol = self.variables.get(&varname).unwrap().clone();
                self.assembly
                    .push(format!("    mov dword [{}], 0", var_symbol));
            }
            let var_symbol = self.variables.get(&varname).unwrap().clone();

            let is_string = self.string_variables.contains(&varname);

            if is_string {
                self.assembly.push(format!("    mov ebx, {}", var_symbol));
            } else {
                self.assembly
                    .push(format!("    mov ebx, dword [{}]", var_symbol));
            }
        } else if right.ttype == "KEYWORD" && (right.value == "true" || right.value == "false") {
            self.assembly.push(format!(
                "    mov ebx, {}",
                if right.value == "true" { 1 } else { 0 }
            ));
        } else if right.ttype == "STRING" {
            let string_value = right.value.clone();
            let string_label = if let Some(l) = self.string_pool.get(&string_value) {
                l.clone()
            } else {
                let string_label = format!("str_{}", self.string_counter);
                self.string_counter += 1;
                self.data_section
                    .push(format!("{} db \"{}\", 0", string_label, string_value));
                self.string_pool.insert(string_value, string_label.clone());
                string_label
            };
            self.assembly.push(format!("    mov ebx, {}", string_label));
        } else if let Some(right_expr) = &condition.right_expr {
            self.assembly.push("    push eax".to_string());
            let reg = self.compile_expression(right_expr)?;
            self.assembly.push(format!("    mov ebx, {}", reg));
            self.assembly.push("    pop eax".to_string());
        } else {
            compile_err!("Invalid right operand in condition");
        }

        if op.value == "equal" {
            let left_is_string = match left {
                CondLeft::Length { .. } => false,
                CondLeft::Token(t) => (t.ttype == "VARREF")
                    && self.string_variables.contains(&t.value),
            };
            let right_is_string = right.ttype == "STRING"
                || (right.ttype == "VARREF")
                    && self.string_variables.contains(&right.value);

            if condition.right_expr.is_some() && (left_is_string || right_is_string) {
                compile_err!(
                    "Cannot compare a string with an arithmetic expression at line {}",
                    op.line
                );
            }

            if left_is_string || right_is_string {
                self.assembly.push("    push ebx".to_string());
                self.assembly.push("    push eax".to_string());
                self.assembly.push("    call _compare_strings".to_string());
                self.assembly.push("    add esp, 8".to_string());
                self.assembly.push("    test eax, eax".to_string());
                self.assembly.push(format!("    jz {}", true_label));
                self.assembly.push(format!("    jmp {}", false_label));
            } else {
                self.assembly.push("    cmp eax, ebx".to_string());
                self.assembly.push(format!("    je {}", true_label));
                self.assembly.push(format!("    jmp {}", false_label));
            }
        } else if op.value == "greater" {
            self.assembly.push("    cmp eax, ebx".to_string());
            self.assembly.push(format!("    jg {}", true_label));
            self.assembly.push(format!("    jmp {}", false_label));
        } else if op.value == "less" {
            self.assembly.push("    cmp eax, ebx".to_string());
            self.assembly.push(format!("    jl {}", true_label));
            self.assembly.push(format!("    jmp {}", false_label));
        } else {
            compile_err!("Unsupported condition operator: {}", op.value);
        }
        Ok(())
    }
}

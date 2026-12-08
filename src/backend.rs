use crate::compiler::Compiler;
use std::path::{Path, PathBuf};

static NASM_EXE: &[u8] = include_bytes!("../tools/nasm.exe");
static GOLINK_EXE: &[u8] = include_bytes!("../tools/GoLink.exe");
static STRIP_EXE: &[u8] = include_bytes!("../tools/strip.exe");
static LIBGCC_S_DW2_1_DLL: &[u8] = include_bytes!("../tools/libgcc_s_dw2-1.dll");
static LIBICONV_2_DLL: &[u8] = include_bytes!("../tools/libiconv-2.dll");
static LIBINTL_8_DLL: &[u8] = include_bytes!("../tools/libintl-8.dll");
static LIBWINPTHREAD_1_DLL: &[u8] = include_bytes!("../tools/libwinpthread-1.dll");
static LIBZSTD_DLL: &[u8] = include_bytes!("../tools/libzstd.dll");
static ZLIB1_DLL: &[u8] = include_bytes!("../tools/zlib1.dll");

fn extract_embedded_tools() -> PathBuf {
    let temp_dir = std::env::temp_dir().join("jlr-tools");
    std::fs::create_dir_all(&temp_dir).ok();
    let entries: &[(&str, &[u8])] = &[
        ("nasm.exe", NASM_EXE),
        ("GoLink.exe", GOLINK_EXE),
        ("strip.exe", STRIP_EXE),
        ("libgcc_s_dw2-1.dll", LIBGCC_S_DW2_1_DLL),
        ("libiconv-2.dll", LIBICONV_2_DLL),
        ("libintl-8.dll", LIBINTL_8_DLL),
        ("libwinpthread-1.dll", LIBWINPTHREAD_1_DLL),
        ("libzstd.dll", LIBZSTD_DLL),
        ("zlib1.dll", ZLIB1_DLL),
    ];
    for (name, data) in entries {
        let path = temp_dir.join(name);
        if !path.exists() {
            std::fs::write(&path, data).ok();
        }
    }
    temp_dir
}

impl Compiler {
    pub fn generate_asm(&mut self) -> String {
        let mut asm_output: Vec<String> = Vec::new();

        let asm_lines: Vec<String> = self.assembly.clone();

        let mut function_asm: Vec<String> = Vec::new();
        let functions_snapshot: Vec<(String, crate::compiler::FuncDef)> =
            self.functions.clone();
        for (func_name, func_def) in functions_snapshot.iter() {
            function_asm.push(format!("_{}:", func_name));
            function_asm.push("    push ebp".to_string());
            function_asm.push("    mov ebp, esp".to_string());

            let mut param_offset = 8;
            for param in func_def.params.iter() {
                if self.arrays.contains_key(param) {
                    param_offset += 4;
                    continue;
                }
                if !self.variables.contains_key(param) {
                    self.variables
                        .insert(param.clone(), format!("var_{}", param));
                    let mut is_string_param = false;
                    for stmt in func_def.body.iter() {
                        if self.parameter_usage_suggests_string(stmt, param) {
                            is_string_param = true;
                            break;
                        }
                    }

                    if is_string_param {
                        self.bss_section
                            .push(format!("var_{} resb 256", param));
                        self.string_variables.insert(param.clone());
                    } else {
                        self.bss_section
                            .push(format!("var_{} resd 1", param));
                    }
                }

                let var_symbol = self.variables.get(param).unwrap().clone();

                let is_string = self.string_variables.contains(param);

                if is_string {
                    function_asm
                        .push(format!("    mov esi, dword [ebp+{}]", param_offset));
                    function_asm.push(format!("    mov edi, {}", var_symbol));
                    function_asm.push("    call _copy_string".to_string());
                } else {
                    function_asm
                        .push(format!("    mov eax, dword [ebp+{}]", param_offset));
                    function_asm
                        .push(format!("    mov dword [{}], eax", var_symbol));
                }

                param_offset += 4;
            }

            let old_current_function = self.current_function.clone();
            let old_asm_code: Vec<String> = self.assembly.clone();
            self.current_function = Some(func_name.clone());
            self.assembly = Vec::new();

            for stmt in func_def.body.iter() {
                if let Err(e) = self.compile_statement(stmt.clone()) {
                    eprintln!("Exception in function '{}': {}", func_name, e);
                    std::process::exit(1);
                }
            }

            function_asm.extend(self.assembly.iter().cloned());

            let last5: Vec<&String> = self.assembly.iter().rev().take(5).collect();
            let has_ret = last5.iter().any(|l| l.trim() == "ret");
            if self.assembly.is_empty() || !has_ret {
                function_asm.push("    mov eax, 0".to_string());
                function_asm.push("    mov esp, ebp".to_string());
                function_asm.push("    pop ebp".to_string());
                function_asm.push("    ret".to_string());
            }

            function_asm.push("".to_string());

            self.assembly = old_asm_code;
            self.current_function = old_current_function;
        }

        let mut all_lines: Vec<String> = asm_lines.clone();
        all_lines.extend(function_asm.iter().cloned());

        let mut string_functions_needed = false;
        if all_lines.iter().any(|l| l.contains("call _copy_string")) {
            string_functions_needed = true;
        }
        if all_lines.iter().any(|l| l.contains("call _compare_strings")) {
            string_functions_needed = true;
        }

        if string_functions_needed {
            asm_output.push("_copy_string:".to_string());
            asm_output.push("    mov al, [esi]".to_string());
            asm_output.push("    mov [edi], al".to_string());
            asm_output.push("    test al, al".to_string());
            asm_output.push("    jz .done".to_string());
            asm_output.push("    inc esi".to_string());
            asm_output.push("    inc edi".to_string());
            asm_output.push("    jmp _copy_string".to_string());
            asm_output.push(".done:".to_string());
            asm_output.push("    ret".to_string());
            asm_output.push("".to_string());

            asm_output.push("_compare_strings:".to_string());
            asm_output.push("    push ebp".to_string());
            asm_output.push("    mov ebp, esp".to_string());
            asm_output.push("    push esi".to_string());
            asm_output.push("    push edi".to_string());
            asm_output.push("    mov esi, [ebp+8]".to_string());
            asm_output.push("    mov edi, [ebp+12]".to_string());
            asm_output.push(".compare_loop:".to_string());
            asm_output.push("    mov al, [esi]".to_string());
            asm_output.push("    mov bl, [edi]".to_string());
            asm_output.push("    cmp al, bl".to_string());
            asm_output.push("    jne .not_equal".to_string());
            asm_output.push("    test al, al".to_string());
            asm_output.push("    jz .equal".to_string());
            asm_output.push("    inc esi".to_string());
            asm_output.push("    inc edi".to_string());
            asm_output.push("    jmp .compare_loop".to_string());
            asm_output.push(".equal:".to_string());
            asm_output.push("    xor eax, eax".to_string());
            asm_output.push("    jmp .done".to_string());
            asm_output.push(".not_equal:".to_string());
            asm_output.push("    mov eax, 1".to_string());
            asm_output.push(".done:".to_string());
            asm_output.push("    pop edi".to_string());
            asm_output.push("    pop esi".to_string());
            asm_output.push("    pop ebp".to_string());
            asm_output.push("    ret".to_string());
            asm_output.push("".to_string());
        }

        asm_output.extend(function_asm);

        let mut externs: std::collections::HashSet<String> = std::collections::HashSet::new();

        if all_lines.iter().any(|l| l.contains("call _printf")) {
            externs.insert("_printf".to_string());
        }
        if all_lines.iter().any(|l| l.contains("call _Sleep@4")) {
            externs.insert("_Sleep@4".to_string());
        }
        if all_lines.iter().any(|l| l.contains("call _Beep@8")) {
            externs.insert("_Beep@8".to_string());
        }
        if all_lines.iter().any(|l| l.contains("call _scanf")) {
            externs.insert("_scanf".to_string());
        }
        if all_lines.iter().any(|l| l.contains("call _system")) {
            externs.insert("_system".to_string());
        }
        if all_lines.iter().any(|l| l.contains("call _time")) {
            externs.insert("_time".to_string());
        }
        if all_lines.iter().any(|l| l.contains("call _GetAsyncKeyState@4")) {
            externs.insert("_GetAsyncKeyState@4".to_string());
        }
        if all_lines.iter().any(|l| l.contains("call _LoadLibraryA@4"))
            || all_lines.iter().any(|l| l.contains("call _GetProcAddress@8"))
        {
            externs.insert("_LoadLibraryA@4".to_string());
            externs.insert("_GetProcAddress@8".to_string());
        }
        if all_lines.iter().any(|l| l.contains("call _VirtualAlloc@16")) {
            externs.insert("_VirtualAlloc@16".to_string());
        }

        if !externs.is_empty() {
            let mut sorted: Vec<String> = externs.iter().cloned().collect();
            sorted.sort();
            for ext in sorted {
                asm_output.push(format!("extern {}", ext));
                asm_output.push("".to_string());
            }
        }

        asm_output.push("section .data".to_string());
        asm_output.extend(self.data_section.iter().cloned());
        asm_output.push("".to_string());
        asm_output.push("section .bss".to_string());
        asm_output.extend(self.bss_section.iter().cloned());
        asm_output.push("".to_string());
        asm_output.push("section .text".to_string());
        asm_output.push("global _main".to_string());
        asm_output.push("_main:".to_string());

        asm_output.extend(asm_lines);
        asm_output.push("    ret".to_string());

        asm_output.join("\n")
    }

    pub fn createbinary(&mut self, asm_file: &str, exe_file: Option<&str>) -> bool {
        use std::process::Command;

        let output_dir = std::env::current_dir().unwrap_or_default();
        let tools_dir = extract_embedded_tools();

        let mut asm_file: String = asm_file.to_string();
        if !Path::new(&asm_file).exists() {
            let base = Path::new(&asm_file)
                .file_name()
                .map(|b| b.to_os_string())
                .unwrap_or_default();
            let asm_candidate = output_dir.join(base);
            if asm_candidate.exists() {
                asm_file = asm_candidate.to_string_lossy().into_owned();
            } else {
                println!("Error: ASM file not found: {}", asm_file);
                return false;
            }
        }

        let find_tool = |name: &str| -> Option<PathBuf> {
            let p = tools_dir.join(name);
            if p.exists() {
                return Some(p);
            }
            let p2 = output_dir.join("link").join(name);
            if p2.exists() {
                return Some(p2);
            }
            if let Ok(path_var) = std::env::var("PATH") {
                for dir in path_var.split(';') {
                    let cand = Path::new(dir).join(name);
                    if cand.exists() {
                        return Some(cand);
                    }
                }
            }
            None
        };

        let nasm = match find_tool("nasm.exe") {
            Some(p) => p,
            None => {
                println!("Error: NASM not found");
                return false;
            }
        };
        let strip = find_tool("strip.exe");
        let golink = match find_tool("GoLink.exe") {
            Some(p) => p,
            None => {
                println!("Error: GoLink not found");
                return false;
            }
        };
        if strip.is_none() {
            println!("Warning: strip.exe not found; binary won't be stripped :(.");
        }

        let asm_basename_noext = {
            let base = Path::new(&asm_file)
                .file_name()
                .map(|b| b.to_os_string())
                .unwrap_or_default();
            let s = base.to_string_lossy().to_string();
            match s.rfind('.') {
                Some(pos) if pos > 0 => s[..pos].to_string(),
                _ => s,
            }
        };
        let obj_file: PathBuf = output_dir.join(format!("{}.obj", asm_basename_noext));
        let produced_exe: PathBuf = output_dir.join(format!("{}.exe", asm_basename_noext));

        let requested_exe: PathBuf = match exe_file {
            None => produced_exe.clone(),
            Some(e) => output_dir.join(
                Path::new(e)
                    .file_name()
                    .map(|s| s.to_os_string())
                    .unwrap_or_else(|| e.into()),
            ),
        };

        match Command::new(&nasm)
            .arg("-f")
            .arg("win32")
            .arg(&asm_file)
            .arg("-o")
            .arg(&obj_file)
            .output()
        {
            Ok(result) => {
                if !result.status.success() {
                    println!(
                        "Assembly failed: {} {}",
                        String::from_utf8_lossy(&result.stdout),
                        String::from_utf8_lossy(&result.stderr)
                    );
                    let _ = std::fs::remove_file(&obj_file);
                    return false;
                }
            }
            Err(e) => {
                println!("Error running NASM: {}", e);
                return false;
            }
        }

        let dlls = [
            "kernel32.dll",
            "msvcrt.dll",
            "user32.dll",
            "advapi32.dll",
            "shell32.dll",
            "shlwapi.dll",
            "psapi.dll",
            "wininet.dll",
            "winhttp.dll",
        ];
        let mut golink_cmd = Command::new(&golink);
        golink_cmd
            .arg("/entry")
            .arg("_main")
            .arg("/console")
            .arg(&obj_file);
        for d in &dlls {
            golink_cmd.arg(d);
        }
        golink_cmd.arg("/mix");
        match golink_cmd.output() {
            Ok(result) => {
                if !result.status.success() {
                    println!(
                        "Linking failed: {} {}",
                        String::from_utf8_lossy(&result.stdout),
                        String::from_utf8_lossy(&result.stderr)
                    );
                    let _ = std::fs::remove_file(&obj_file);
                    return false;
                }
            }
            Err(e) => {
                println!("Error running GoLink: {}", e);
                let _ = std::fs::remove_file(&obj_file);
                return false;
            }
        }

        if produced_exe.exists() {
            if let Some(strip) = &strip {
                if let Err(e) = Command::new(strip)
                    .arg("--strip-all")
                    .arg(&produced_exe)
                    .output()
                {
                    println!("Warning: stripping failed: {}", e);
                }
            }
        }

        if obj_file.exists() {
            let _ = std::fs::remove_file(&obj_file);
        }
        if produced_exe.exists() {
            if produced_exe != requested_exe {
                if requested_exe.exists() {
                    let _ = std::fs::remove_file(&requested_exe);
                }
                let _ = std::fs::rename(&produced_exe, &requested_exe);
            }
        }

        true
    }
}

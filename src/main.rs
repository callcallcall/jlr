use std::env;
use std::fs;
use std::path::Path;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        println!("Usage: asm.exe <input.jl> [output.asm] [output.exe] [showasm] [comments]");
        process::exit(1);
    }

    let input_file = args[1].clone();
    let project_dir = env::current_dir().unwrap_or_default();

    let extra_args: Vec<String> = args[2..].iter().map(|a| a.to_lowercase()).collect();
    let showasm_enabled = extra_args.iter().any(|a| a == "showasm");
    let comments_enabled = extra_args.iter().any(|a| a == "comments");

    let mut asm_arg: Option<String> = None;
    let mut exe_arg: Option<String> = None;
    for a in args[2..].iter() {
        let low = a.to_lowercase();
        if low == "showasm" || low == "comments" {
            continue;
        }
        if low.ends_with(".exe") {
            exe_arg = Some(a.clone());
        } else if low.ends_with(".asm") {
            asm_arg = Some(a.clone());
        }
    }

    let input_base = {
        let basename = Path::new(&input_file)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| input_file.clone());
        splitext_base(&basename)
    };

    let asm_basename = asm_arg
        .clone()
        .unwrap_or_else(|| format!("{}.asm", input_base));
    let exe_basename = exe_arg
        .clone()
        .unwrap_or_else(|| format!("{}.exe", input_base));

    let source_code = match fs::read_to_string(&input_file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Error: cannot read input file '{}': {}", input_file, e);
            process::exit(1);
        }
    };

    let start = std::time::Instant::now();

    let mut compiler = jlr::JLCompiler::new();
    compiler.preserve_comments = comments_enabled;
    if let Err(e) = compiler.parse(&source_code) {
        if compiler.errors.is_empty() {
            eprintln!("{}", e);
        } else {
            eprintln!("Found {} error(s):", compiler.errors.len());
            for err in &compiler.errors {
                eprintln!("  {}", err);
            }
        }
        process::exit(1);
    }
    let asm = compiler.generate_asm();

    let asm_file_path = project_dir.join(
        Path::new(&asm_basename)
            .file_name()
            .map(|s| s.to_os_string())
            .unwrap_or_else(|| asm_basename.clone().into()),
    );
    if let Err(e) = fs::write(&asm_file_path, asm) {
        eprintln!("Error: cannot write asm file: {}", e);
        process::exit(1);
    }

    let exe_file_path = project_dir.join(
        Path::new(&exe_basename)
            .file_name()
            .map(|s| s.to_os_string())
            .unwrap_or_else(|| exe_basename.clone().into()),
    );

    let exe_file_path_str = exe_file_path.to_string_lossy();
    if compiler.createbinary(&asm_file_path.to_string_lossy(), Some(&exe_file_path_str)) {
        println!(
            "{} -> {}",
            Path::new(&input_file).file_name().map(|s| s.to_string_lossy()).unwrap_or_default(),
            exe_file_path.display()
        );

        if !showasm_enabled && asm_file_path.exists() {
            let _ = fs::remove_file(&asm_file_path);
        }
    } else {
        println!("Build failed");
        process::exit(1);
    }

    let elapsed = start.elapsed().as_secs_f64();
    let now = std::time::SystemTime::now();
    let timeofday = format_hh_mm(&now);
    println!(
        "Build completed at {} and elapsed {:.4} seconds",
        timeofday, elapsed
    );
}

fn splitext_base(basename: &str) -> String {
    match basename.rfind('.') {
        Some(pos) if pos > 0 => basename[..pos].to_string(),
        _ => basename.to_string(),
    }
}

fn format_hh_mm(now: &std::time::SystemTime) -> String {
    let secs = now
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let hours = (secs / 3600) % 24;
    let minutes = (secs / 60) % 60;
    format!("{:02}:{:02}", hours, minutes)
}

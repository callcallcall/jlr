pub mod ast;
pub mod backend;
pub mod codegen_conditions;
pub mod codegen_expressions;
pub mod codegen_statements;
pub mod compiler;
pub mod error;
pub mod lexer;
pub mod parser;
pub mod token;

pub use compiler::Compiler as JLCompiler;
pub use token::JLToken;

pub fn generate_asm_from_source(source: &str, preserve_comments: bool) -> Result<String, error::CompileError> {
    let mut compiler = JLCompiler::new();
    compiler.preserve_comments = preserve_comments;
    compiler.parse(source)?;
    Ok(compiler.generate_asm())
}

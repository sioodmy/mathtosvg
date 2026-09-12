//! Parse Wolfram|Alpha-style mathematical notation and render it as LaTeX or
//! standalone SVG.

pub mod ast;
mod lexer;
pub mod math;
pub mod parser;
mod symbols;

pub use math::process_query;
pub use parser::{Expr, Parser, parse_and_convert, to_latex};

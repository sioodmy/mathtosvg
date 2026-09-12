//! Parser and LaTeX backend for Wolfram|Alpha-style mathematical input.
//!
//! This is deliberately a presentation parser: it preserves the expression a
//! user typed and turns it into mathematical notation, but it does not attempt
//! to evaluate or simplify it.

pub use crate::ast::Expr;

use crate::ast::{Accent, BigOp, DelOp, Fence, IntegralKind, IntegralVar, LimitDir, RelOp};
use crate::lexer::{Lexed, Token, tokenize};
use crate::symbols;

const PREC_REL: u8 = 10;
const PREC_ADD: u8 = 20;
const PREC_MUL: u8 = 30;
const PREC_UNARY: u8 = 40;
const PREC_POWER: u8 = 50;
const PREC_ATOM: u8 = 60;

type RangeSpec = (Option<Expr>, Option<Expr>, Option<Expr>);

/// Recursive-descent parser over the whitespace-aware token stream.
#[derive(Debug, Clone)]
pub struct Parser {
    tokens: Vec<Lexed>,
    pos: usize,
    integral_depth: usize,
    delimiter_closers: Vec<Token>,
}

impl Parser {
    pub fn new(input: &str) -> Self {
        Self {
            tokens: tokenize(input),
            pos: 0,
            integral_depth: 0,
            delimiter_closers: Vec::new(),
        }
    }

    /// Parse one complete query.
    pub fn parse(&mut self) -> Result<Expr, String> {
        self.skip_query_fillers();
        if matches!(self.current(), Token::Eof) {
            return Err("empty mathematical expression".into());
        }
        let expr = self.parse_sequence()?;
        self.skip_query_fillers();
        if !matches!(self.current(), Token::Eof) {
            return Err(self.error_here("unexpected token at end of input"));
        }
        Ok(expr)
    }

    fn current(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len().saturating_sub(1))].token
    }

    fn current_spaced(&self) -> bool {
        self.tokens
            .get(self.pos)
            .map(|token| token.spaced)
            .unwrap_or(true)
    }

    fn peek(&self, offset: usize) -> &Token {
        &self.tokens[self
            .pos
            .saturating_add(offset)
            .min(self.tokens.len().saturating_sub(1))]
        .token
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, token: &Token) -> bool {
        if self.current() == token {
            self.advance();
            true
        } else {
            false
        }
    }

    fn at_word(&self, word: &str) -> bool {
        self.current().is_word(word)
    }

    fn eat_word(&mut self, word: &str) -> bool {
        if self.at_word(word) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn error_here(&self, message: &str) -> String {
        format!("{message}: {:?}", self.current())
    }

    fn expect(&mut self, token: Token, message: &str) -> Result<(), String> {
        if self.eat(&token) {
            Ok(())
        } else {
            Err(self.error_here(message))
        }
    }

    fn skip_query_fillers(&mut self) {
        while matches!(self.current(), Token::Ident(word) if symbols::is_filler(word)) {
            self.advance();
        }
    }

    fn parse_sequence(&mut self) -> Result<Expr, String> {
        let mut expressions = vec![self.parse_relation()?];
        while matches!(self.current(), Token::Comma | Token::Semicolon) {
            self.advance();
            if matches!(
                self.current(),
                Token::Eof | Token::RParen | Token::RBracket | Token::RBrace
            ) {
                break;
            }
            expressions.push(self.parse_relation()?);
        }
        if expressions.len() == 1 {
            Ok(expressions.pop().unwrap())
        } else {
            Ok(Expr::Seq(expressions))
        }
    }

    fn parse_relation(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_addition()?;
        while let Token::Rel(op) = self.current().clone() {
            self.advance();
            let right = self.parse_addition()?;
            left = Expr::Rel(Box::new(left), op, Box::new(right));
        }
        Ok(left)
    }

    fn parse_addition(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplication()?;
        loop {
            left = match self.current().clone() {
                Token::Plus => {
                    self.advance();
                    Expr::Add(Box::new(left), Box::new(self.parse_multiplication()?))
                }
                Token::Minus => {
                    self.advance();
                    Expr::Sub(Box::new(left), Box::new(self.parse_multiplication()?))
                }
                Token::PlusMinus => {
                    self.advance();
                    Expr::PlusMinus(Some(Box::new(left)), Box::new(self.parse_multiplication()?))
                }
                Token::MinusPlus => {
                    self.advance();
                    Expr::MinusPlus(Some(Box::new(left)), Box::new(self.parse_multiplication()?))
                }
                Token::Ident(ref word) if word.eq_ignore_ascii_case("plus") => {
                    self.advance();
                    Expr::Add(Box::new(left), Box::new(self.parse_multiplication()?))
                }
                Token::Ident(ref word) if word.eq_ignore_ascii_case("minus") => {
                    self.advance();
                    Expr::Sub(Box::new(left), Box::new(self.parse_multiplication()?))
                }
                Token::Ident(ref word) if word.eq_ignore_ascii_case("choose") => {
                    self.advance();
                    Expr::Binomial(Box::new(left), Box::new(self.parse_multiplication()?))
                }
                _ => break,
            };
        }
        Ok(left)
    }

    fn parse_multiplication(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            left = match self.current().clone() {
                Token::Star | Token::Cdot => {
                    self.advance();
                    Expr::Times(Box::new(left), Box::new(self.parse_unary()?))
                }
                Token::Cross => {
                    self.advance();
                    Expr::Cross(Box::new(left), Box::new(self.parse_unary()?))
                }
                Token::Slash => {
                    self.advance();
                    Expr::Div(Box::new(left), Box::new(self.parse_unary()?))
                }
                Token::Ident(ref word)
                    if word.eq_ignore_ascii_case("times") || word.eq_ignore_ascii_case("dot") =>
                {
                    self.advance();
                    Expr::Times(Box::new(left), Box::new(self.parse_unary()?))
                }
                Token::Ident(ref word) if word.eq_ignore_ascii_case("cross") => {
                    self.advance();
                    Expr::Cross(Box::new(left), Box::new(self.parse_unary()?))
                }
                Token::Ident(ref word) if word.eq_ignore_ascii_case("divided") => {
                    self.advance();
                    self.eat_word("by");
                    Expr::Div(Box::new(left), Box::new(self.parse_unary()?))
                }
                _ if self.can_start_implicit_factor() => {
                    Expr::Mul(Box::new(left), Box::new(self.parse_unary()?))
                }
                _ => break,
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        match self.current() {
            Token::Plus => {
                self.advance();
                Ok(Expr::Pos(Box::new(self.parse_unary()?)))
            }
            Token::Minus => {
                self.advance();
                Ok(Expr::Neg(Box::new(self.parse_unary()?)))
            }
            Token::PlusMinus => {
                self.advance();
                Ok(Expr::PlusMinus(None, Box::new(self.parse_unary()?)))
            }
            Token::MinusPlus => {
                self.advance();
                Ok(Expr::MinusPlus(None, Box::new(self.parse_unary()?)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<Expr, String> {
        let mut base = self.parse_postfix()?;
        if self.eat(&Token::Caret) {
            let exponent = self.parse_exponent_arg()?;
            base = match base {
                Expr::Eval {
                    body,
                    lower,
                    upper: None,
                } => Expr::Eval {
                    body,
                    lower,
                    upper: Some(Box::new(exponent)),
                },
                other => Expr::Pow(Box::new(other), Box::new(exponent)),
            };
        } else if self.eat_word("squared") {
            base = Expr::Pow(Box::new(base), Box::new(Expr::num("2")));
        } else if self.eat_word("cubed") {
            base = Expr::Pow(Box::new(base), Box::new(Expr::num("3")));
        }
        Ok(base)
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_atom()?;
        loop {
            expr = match self.current().clone() {
                Token::Underscore => {
                    self.advance();
                    let sub = self.parse_script_arg()?;
                    match expr {
                        Expr::Fenced(Fence::Bracket, mut values) => {
                            let body = if values.len() == 1 {
                                values.remove(0)
                            } else {
                                Expr::Seq(values)
                            };
                            Expr::Eval {
                                body: Box::new(body),
                                lower: Some(Box::new(sub)),
                                upper: None,
                            }
                        }
                        Expr::Eval {
                            body,
                            lower: None,
                            upper,
                        } => Expr::Eval {
                            body,
                            lower: Some(Box::new(sub)),
                            upper,
                        },
                        other => Expr::Subscript(Box::new(other), Box::new(sub)),
                    }
                }
                Token::Bang => {
                    self.advance();
                    Expr::Factorial(Box::new(expr))
                }
                Token::Percent => {
                    self.advance();
                    Expr::Percent(Box::new(expr))
                }
                Token::Degree => {
                    self.advance();
                    Expr::Degree(Box::new(expr))
                }
                Token::Prime(count) => {
                    self.advance();
                    add_primes(expr, count)
                }
                Token::Ident(ref word) if word.eq_ignore_ascii_case("factorial") => {
                    self.advance();
                    Expr::Factorial(Box::new(expr))
                }
                Token::Ident(ref word) if word.eq_ignore_ascii_case("percent") => {
                    self.advance();
                    Expr::Percent(Box::new(expr))
                }
                Token::Ident(ref word)
                    if word.eq_ignore_ascii_case("degree")
                        || word.eq_ignore_ascii_case("degrees") =>
                {
                    self.advance();
                    Expr::Degree(Box::new(expr))
                }
                Token::LParen | Token::LBracket if callable(&expr) => {
                    let args = self.parse_call_args()?;
                    make_call(expr, args)?
                }
                _ => break,
            };
        }
        Ok(expr)
    }

    fn parse_atom(&mut self) -> Result<Expr, String> {
        match self.current().clone() {
            Token::Number(number) => {
                self.advance();
                Ok(Expr::Number(number))
            }
            Token::Ident(name) => {
                self.advance();
                self.parse_identifier(name)
            }
            Token::LParen => self.parse_group(Token::LParen, Token::RParen, Fence::Paren),
            Token::LBracket => self.parse_group(Token::LBracket, Token::RBracket, Fence::Bracket),
            Token::LBrace => self.parse_braces(),
            Token::Pipe => self.parse_group(Token::Pipe, Token::Pipe, Fence::Abs),
            Token::DoublePipe => {
                self.parse_group(Token::DoublePipe, Token::DoublePipe, Fence::Norm)
            }
            Token::LFloor => self.parse_group(Token::LFloor, Token::RFloor, Fence::Floor),
            Token::LCeil => self.parse_group(Token::LCeil, Token::RCeil, Fence::Ceil),
            Token::Rel(RelOp::Lt) => self.parse_angle_group(),
            Token::DotDot => {
                self.advance();
                Ok(Expr::Text("…".into()))
            }
            _ => Err(self.error_here("expected a mathematical expression")),
        }
    }

    fn parse_identifier(&mut self, name: String) -> Result<Expr, String> {
        let lower = name.to_lowercase();

        let ordinary_derivative = self.at_word("derivative") || self.at_word("derivatives");
        let partial_derivative = self.at_word("partial")
            && (self.peek(1).is_word("derivative") || self.peek(1).is_word("derivatives"));
        if let Some(order) = symbols::ordinal(&lower)
            && (ordinary_derivative || partial_derivative)
        {
            if partial_derivative {
                self.advance();
            }
            self.advance();
            return self.parse_named_derivative(partial_derivative, Expr::num(order.to_string()));
        }

        match lower.as_str() {
            "double" if self.at_word("integral") || self.at_word("integrate") => {
                self.advance();
                return self.parse_integral(IntegralKind::Double);
            }
            "triple" if self.at_word("integral") || self.at_word("integrate") => {
                self.advance();
                return self.parse_integral(IntegralKind::Triple);
            }
            "contour" if self.at_word("integral") || self.at_word("integrate") => {
                self.advance();
                return self.parse_integral(IntegralKind::Contour);
            }
            "surface" if self.at_word("integral") || self.at_word("integrate") => {
                self.advance();
                return self.parse_integral(IntegralKind::Surface);
            }
            "integrate" | "integral" | "int" => {
                return self.parse_integral(IntegralKind::Single);
            }
            "iint" => return self.parse_integral(IntegralKind::Double),
            "iiint" => return self.parse_integral(IntegralKind::Triple),
            "oint" => return self.parse_integral(IntegralKind::Contour),
            "oiint" => return self.parse_integral(IntegralKind::Surface),
            "sum" | "summation" => return self.parse_big_op(BigOp::Sum),
            "series" if matches!(self.current(), Token::LParen | Token::LBracket) => {
                let args = self.parse_call_args()?;
                return Ok(Expr::func("Series", args));
            }
            "series" => return self.parse_big_op(BigOp::Sum),
            "product" | "prod" => return self.parse_big_op(BigOp::Product),
            "limit" | "lim" => return self.parse_limit(),
            "derivative" | "derivatives" => {
                return self.parse_named_derivative(false, Expr::num("1"));
            }
            "differentiate" | "diff" => {
                if self.is_explicit_call() {
                    return self.parse_d_call(false);
                }
                return self.parse_named_derivative(false, Expr::num("1"));
            }
            "partial" if self.at_word("derivative") || self.at_word("derivatives") => {
                self.advance();
                return self.parse_named_derivative(true, Expr::num("1"));
            }
            "partial" if self.looks_like_leibniz() => {
                return self.parse_leibniz(true);
            }
            "d" if self.is_explicit_call() => return self.parse_d_call(false),
            "d" if self.looks_like_leibniz() => return self.parse_leibniz(false),
            "sqrt" => return Ok(Expr::Sqrt(Box::new(self.parse_one_argument()?))),
            "square" if self.at_word("root") => {
                self.advance();
                return Ok(Expr::Sqrt(Box::new(self.parse_one_argument()?)));
            }
            "cbrt" => {
                return Ok(Expr::Root(
                    Box::new(Expr::num("3")),
                    Box::new(self.parse_one_argument()?),
                ));
            }
            "cube" if self.at_word("root") => {
                self.advance();
                return Ok(Expr::Root(
                    Box::new(Expr::num("3")),
                    Box::new(self.parse_one_argument()?),
                ));
            }
            "root" | "surd" => return self.parse_root(lower == "surd"),
            "abs" | "absolute" => {
                return Ok(Expr::Fenced(Fence::Abs, vec![self.parse_one_argument()?]));
            }
            "norm" | "magnitude" => return self.parse_norm(),
            "floor" => {
                return Ok(Expr::Fenced(Fence::Floor, vec![self.parse_one_argument()?]));
            }
            "ceil" | "ceiling" => {
                return Ok(Expr::Fenced(Fence::Ceil, vec![self.parse_one_argument()?]));
            }
            "binomial" => return self.parse_binomial(),
            "det" | "determinant" => {
                let value = self.parse_one_argument()?;
                return Ok(match value {
                    Expr::Matrix { rows, .. } => Expr::Matrix {
                        rows,
                        fence: Fence::Abs,
                    },
                    other => Expr::func("det", vec![other]),
                });
            }
            "piecewise" | "cases" => return self.parse_piecewise(),
            "matrix" => return self.parse_matrix(),
            "matrixform" => return self.parse_matrix(),
            "subscript" => return self.parse_subscript_call(),
            "superscript" => return self.parse_superscript_call(),
            "subsuperscript" => return self.parse_subsuperscript_call(),
            "overvector" => return self.parse_accent(Accent::Vec),
            "overhat" => return self.parse_accent(Accent::Hat),
            "overbar" => return self.parse_accent(Accent::Bar),
            "overdot" => return self.parse_overdot(),
            "element" => return self.parse_element(),
            "vector" | "vec" => return self.parse_accent(Accent::Vec),
            "hat" | "unit" => return self.parse_accent(Accent::Hat),
            "bar" | "conjugate" => return self.parse_accent(Accent::Bar),
            "dot" => return self.parse_dot(),
            "cross" => return self.parse_cross(),
            "ddot" => return self.parse_accent(Accent::DDot),
            "tilde" => return self.parse_accent(Accent::Tilde),
            "gradient" | "grad" => return self.parse_del(DelOp::Grad),
            "divergence" | "div" => return self.parse_del(DelOp::Div),
            "curl" => return self.parse_del(DelOp::Curl),
            "laplacian" => return self.parse_del(DelOp::Laplacian),
            "nabla" | "del" => return self.parse_nabla(),
            "evaluate" => return self.parse_evaluation(),
            _ => {}
        }

        if is_differential_name(&name) {
            if self.eat(&Token::Slash) {
                return self.parse_differential_quotient(name);
            }
            return Ok(Expr::Differential(Box::new(Expr::var(
                differential_variable(&name),
            ))));
        }

        if matches!(self.current(), Token::LParen | Token::LBracket)
            && symbols::function_name(&name).is_some()
        {
            return self.parse_named_function(name);
        }
        if symbols::is_prefix_function(&name) {
            return self.parse_named_function(name);
        }
        if matches!(self.current(), Token::LBracket) {
            let args = self.parse_call_args()?;
            return Ok(Expr::func(name, args));
        }
        if matches!(self.current(), Token::Prime(_)) {
            return Ok(Expr::Var(name));
        }

        if symbols::greek(&name).is_some() || symbols::constant(&name).is_some() {
            return Ok(Expr::Var(name));
        }
        if symbols::is_unit(&name) {
            return Ok(Expr::Text(name));
        }
        if name.chars().count() > 1 {
            Ok(Expr::Text(name))
        } else {
            Ok(Expr::Var(name))
        }
    }

    fn parse_group(&mut self, open: Token, close: Token, fence: Fence) -> Result<Expr, String> {
        self.expect(open, "expected opening delimiter")?;
        self.delimiter_closers.push(close.clone());
        let mut values = Vec::new();
        while self.current() != &close {
            if matches!(self.current(), Token::Eof) {
                return Err("unclosed delimiter".into());
            }
            values.push(self.parse_relation()?);
            if matches!(self.current(), Token::Comma | Token::Semicolon) {
                self.advance();
            } else if self.current() != &close {
                return Err(self.error_here("expected a separator or closing delimiter"));
            }
        }
        self.delimiter_closers.pop();
        self.advance();
        Ok(Expr::Fenced(fence, values))
    }

    fn parse_angle_group(&mut self) -> Result<Expr, String> {
        self.advance();
        let mut values = Vec::new();
        while !matches!(self.current(), Token::Rel(RelOp::Gt)) {
            if matches!(self.current(), Token::Eof) {
                return Err("unclosed angle delimiter".into());
            }
            values.push(self.parse_addition()?);
            if self.eat(&Token::Comma) {
                continue;
            }
            if !matches!(self.current(), Token::Rel(RelOp::Gt)) {
                return Err(self.error_here("expected ',' or '>' in vector"));
            }
        }
        self.advance();
        Ok(Expr::Fenced(Fence::Angle, values))
    }

    fn parse_braces(&mut self) -> Result<Expr, String> {
        self.expect(Token::LBrace, "expected '{'")?;
        let mut values = Vec::new();
        while !matches!(self.current(), Token::RBrace) {
            if matches!(self.current(), Token::Eof) {
                return Err("unclosed '{'".into());
            }
            values.push(self.parse_relation()?);
            if matches!(self.current(), Token::Comma | Token::Semicolon) {
                self.advance();
            } else if !matches!(self.current(), Token::RBrace) {
                return Err(self.error_here("expected ',' or '}'"));
            }
        }
        self.advance();

        let rows: Option<Vec<Vec<Expr>>> = values
            .iter()
            .map(|value| match value {
                Expr::Fenced(Fence::Brace, row) => Some(row.clone()),
                _ => None,
            })
            .collect();
        if let Some(rows) = rows.filter(|rows| !rows.is_empty()) {
            Ok(Expr::Matrix {
                rows,
                fence: Fence::Bracket,
            })
        } else {
            Ok(Expr::Fenced(Fence::Brace, values))
        }
    }

    fn parse_script_arg(&mut self) -> Result<Expr, String> {
        match self.current() {
            Token::LBrace => {
                self.advance();
                let value = self.parse_relation()?;
                self.expect(Token::RBrace, "expected '}' after script")?;
                Ok(value)
            }
            Token::LParen => {
                let group = self.parse_group(Token::LParen, Token::RParen, Fence::Paren)?;
                Ok(unwrap_single_fence(group))
            }
            Token::Plus => {
                self.advance();
                Ok(Expr::Pos(Box::new(self.parse_script_arg()?)))
            }
            Token::Minus => {
                self.advance();
                Ok(Expr::Neg(Box::new(self.parse_script_arg()?)))
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_exponent_arg(&mut self) -> Result<Expr, String> {
        match self.current() {
            Token::LBrace => {
                self.advance();
                let value = self.parse_relation()?;
                self.expect(Token::RBrace, "expected '}' after exponent")?;
                Ok(value)
            }
            Token::LParen => {
                let group = self.parse_group(Token::LParen, Token::RParen, Fence::Paren)?;
                Ok(unwrap_single_fence(group))
            }
            Token::Plus => {
                self.advance();
                Ok(Expr::Pos(Box::new(self.parse_exponent_arg()?)))
            }
            Token::Minus => {
                self.advance();
                Ok(Expr::Neg(Box::new(self.parse_exponent_arg()?)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_call_args(&mut self) -> Result<Vec<Expr>, String> {
        let (open, close) = match self.current() {
            Token::LParen => (Token::LParen, Token::RParen),
            Token::LBracket => (Token::LBracket, Token::RBracket),
            _ => return Err(self.error_here("expected function arguments")),
        };
        self.expect(open, "expected function call")?;
        let mut args = Vec::new();
        while self.current() != &close {
            if matches!(self.current(), Token::Eof) {
                return Err("unclosed function call".into());
            }
            args.push(self.parse_relation()?);
            if self.eat(&Token::Comma) || self.eat(&Token::Semicolon) {
                continue;
            }
            if self.current() != &close {
                return Err(self.error_here("expected ',' or closing delimiter"));
            }
        }
        self.advance();
        Ok(args)
    }

    fn parse_one_argument(&mut self) -> Result<Expr, String> {
        if matches!(self.current(), Token::LParen | Token::LBracket) {
            let mut args = self.parse_call_args()?;
            if args.len() != 1 {
                return Err("expected exactly one argument".into());
            }
            return Ok(args.remove(0));
        }
        self.eat_word("value");
        self.eat_word("of");
        self.parse_function_argument()
    }

    fn parse_function_argument(&mut self) -> Result<Expr, String> {
        if !self.can_start_implicit_factor() {
            return Err(self.error_here("expected a function argument"));
        }
        let mut value = self.parse_unary()?;
        while self.can_start_function_factor() {
            let factor = self.parse_unary()?;
            value = Expr::Mul(Box::new(value), Box::new(factor));
        }
        Ok(value)
    }

    fn parse_named_function(&mut self, name: String) -> Result<Expr, String> {
        let mut sub = None;
        let mut power = None;
        let mut primes = 0u8;

        if matches!(name.to_lowercase().as_str(), "log" | "lg")
            && matches!(self.current(), Token::Number(_))
            && !self.current_spaced()
        {
            sub = Some(Box::new(self.parse_script_arg()?));
        }

        loop {
            match self.current().clone() {
                Token::Underscore => {
                    self.advance();
                    sub = Some(Box::new(self.parse_script_arg()?));
                }
                Token::Caret => {
                    self.advance();
                    power = Some(Box::new(self.parse_script_arg()?));
                }
                Token::Prime(count) => {
                    self.advance();
                    primes = primes.saturating_add(count);
                }
                _ => break,
            }
        }

        let mut args = if matches!(self.current(), Token::LParen | Token::LBracket) {
            self.parse_call_args()?
        } else if self.can_start_implicit_factor() {
            vec![self.parse_function_argument()?]
        } else {
            Vec::new()
        };
        if sub.is_none() && name.eq_ignore_ascii_case("log") && args.len() == 2 {
            sub = Some(Box::new(args.remove(0)));
        }
        Ok(Expr::Func {
            name,
            args,
            sub,
            power,
            primes,
        })
    }

    fn parse_root(&mut self, wolfram_surd: bool) -> Result<Expr, String> {
        if matches!(self.current(), Token::LParen | Token::LBracket) {
            let mut args = self.parse_call_args()?;
            if args.len() != 2 {
                return Err("root expects an index and a radicand".into());
            }
            if wolfram_surd {
                let index = args.remove(1);
                let radicand = args.remove(0);
                Ok(Expr::Root(Box::new(index), Box::new(radicand)))
            } else {
                let index = args.remove(0);
                let radicand = args.remove(0);
                Ok(Expr::Root(Box::new(index), Box::new(radicand)))
            }
        } else {
            let index = self.parse_unary()?;
            self.eat_word("of");
            let radicand = self.parse_function_argument()?;
            Ok(Expr::Root(Box::new(index), Box::new(radicand)))
        }
    }

    fn parse_binomial(&mut self) -> Result<Expr, String> {
        let args = if matches!(self.current(), Token::LParen | Token::LBracket) {
            self.parse_call_args()?
        } else {
            let n = self.parse_unary()?;
            self.eat_word("choose");
            let k = self.parse_unary()?;
            vec![n, k]
        };
        if args.len() != 2 {
            return Err("binomial expects two arguments".into());
        }
        Ok(Expr::Binomial(
            Box::new(args[0].clone()),
            Box::new(args[1].clone()),
        ))
    }

    fn parse_norm(&mut self) -> Result<Expr, String> {
        let mut args = if matches!(self.current(), Token::LParen | Token::LBracket) {
            self.parse_call_args()?
        } else {
            vec![self.parse_one_argument()?]
        };
        match args.len() {
            1 => Ok(Expr::Fenced(Fence::Norm, args)),
            2 => {
                let order = args.remove(1);
                let value = args.remove(0);
                Ok(Expr::Subscript(
                    Box::new(Expr::Fenced(Fence::Norm, vec![value])),
                    Box::new(order),
                ))
            }
            _ => Err("norm expects one value and an optional order".into()),
        }
    }

    fn parse_subscript_call(&mut self) -> Result<Expr, String> {
        let args = self.parse_call_args()?;
        if args.len() != 2 {
            return Err("Subscript expects two arguments".into());
        }
        Ok(Expr::Subscript(
            Box::new(args[0].clone()),
            Box::new(args[1].clone()),
        ))
    }

    fn parse_superscript_call(&mut self) -> Result<Expr, String> {
        let args = self.parse_call_args()?;
        if args.len() != 2 {
            return Err("Superscript expects two arguments".into());
        }
        Ok(Expr::Pow(
            Box::new(args[0].clone()),
            Box::new(args[1].clone()),
        ))
    }

    fn parse_subsuperscript_call(&mut self) -> Result<Expr, String> {
        let args = self.parse_call_args()?;
        if args.len() != 3 {
            return Err("Subsuperscript expects three arguments".into());
        }
        Ok(Expr::Pow(
            Box::new(Expr::Subscript(
                Box::new(args[0].clone()),
                Box::new(args[1].clone()),
            )),
            Box::new(args[2].clone()),
        ))
    }

    fn parse_overdot(&mut self) -> Result<Expr, String> {
        let args = self.parse_call_args()?;
        match args.as_slice() {
            [value] => Ok(Expr::Accent(Accent::Dot, Box::new(value.clone()))),
            [value, order] if order == &Expr::num("2") => {
                Ok(Expr::Accent(Accent::DDot, Box::new(value.clone())))
            }
            _ => Ok(Expr::func("OverDot", args)),
        }
    }

    fn parse_element(&mut self) -> Result<Expr, String> {
        let args = self.parse_call_args()?;
        if args.len() != 2 {
            return Err("Element expects two arguments".into());
        }
        Ok(Expr::Rel(
            Box::new(args[0].clone()),
            RelOp::In,
            Box::new(args[1].clone()),
        ))
    }

    fn parse_dot(&mut self) -> Result<Expr, String> {
        if self.is_explicit_call() {
            let args = self.parse_call_args()?;
            if args.len() < 2 {
                return Err("Dot expects at least two arguments".into());
            }
            let mut iter = args.into_iter();
            let mut value = iter.next().unwrap();
            for right in iter {
                value = Expr::Times(Box::new(value), Box::new(right));
            }
            Ok(value)
        } else {
            self.parse_accent(Accent::Dot)
        }
    }

    fn parse_cross(&mut self) -> Result<Expr, String> {
        if !matches!(self.current(), Token::LParen | Token::LBracket) {
            return Err("prefix cross expects two bracketed vectors".into());
        }
        let args = self.parse_call_args()?;
        if args.len() != 2 {
            return Err("Cross expects exactly two arguments".into());
        }
        Ok(Expr::Cross(
            Box::new(args[0].clone()),
            Box::new(args[1].clone()),
        ))
    }

    fn parse_accent(&mut self, accent: Accent) -> Result<Expr, String> {
        Ok(Expr::Accent(accent, Box::new(self.parse_one_argument()?)))
    }

    fn parse_del(&mut self, op: DelOp) -> Result<Expr, String> {
        if matches!(self.current(), Token::LBracket) {
            let mut args = self.parse_call_args()?;
            if args.is_empty() {
                return Err("vector-calculus operator expects an expression".into());
            }
            let body = args.remove(0);
            let vars = args
                .into_iter()
                .flat_map(|arg| match arg {
                    Expr::Fenced(Fence::Brace, values) => values,
                    other => vec![other],
                })
                .collect();
            return Ok(Expr::Del {
                op,
                body: Box::new(body),
                vars,
            });
        }
        Ok(Expr::Del {
            op,
            body: Box::new(self.parse_vector_argument()?),
            vars: Vec::new(),
        })
    }

    fn parse_vector_argument(&mut self) -> Result<Expr, String> {
        if matches!(self.current(), Token::LParen | Token::LBracket) {
            let fence = if matches!(self.current(), Token::LBracket) {
                Fence::Bracket
            } else {
                Fence::Paren
            };
            let mut args = self.parse_call_args()?;
            return if args.len() == 1 {
                Ok(args.remove(0))
            } else {
                Ok(Expr::Fenced(fence, args))
            };
        }
        self.eat_word("of");
        self.parse_function_argument()
    }

    fn parse_nabla(&mut self) -> Result<Expr, String> {
        let op = if self.eat(&Token::Cdot) || self.eat_word("dot") {
            DelOp::Div
        } else if self.eat(&Token::Cross) || self.eat_word("cross") {
            DelOp::Curl
        } else if self.eat(&Token::Caret) {
            let power = self.parse_script_arg()?;
            if power != Expr::num("2") {
                return Ok(Expr::Pow(Box::new(Expr::var("nabla")), Box::new(power)));
            }
            DelOp::Laplacian
        } else {
            DelOp::Grad
        };
        Ok(Expr::Del {
            op,
            body: Box::new(self.parse_vector_argument()?),
            vars: Vec::new(),
        })
    }

    fn parse_matrix(&mut self) -> Result<Expr, String> {
        let arg = self.parse_one_argument()?;
        Ok(match arg {
            Expr::Matrix { rows, .. } => Expr::Matrix {
                rows,
                fence: Fence::Bracket,
            },
            Expr::Fenced(_, values) => Expr::Matrix {
                rows: vec![values],
                fence: Fence::Bracket,
            },
            value => Expr::Matrix {
                rows: vec![vec![value]],
                fence: Fence::Bracket,
            },
        })
    }

    fn parse_piecewise(&mut self) -> Result<Expr, String> {
        let args = if matches!(self.current(), Token::LParen | Token::LBracket) {
            self.parse_call_args()?
        } else {
            vec![self.parse_one_argument()?]
        };
        if args.is_empty() {
            return Err("piecewise expects at least one argument".into());
        }
        let rows = expression_rows(&args[0])
            .ok_or_else(|| "piecewise expects rows of {value, condition}".to_string())?;
        let mut arms = Vec::new();
        for row in rows {
            match row.as_slice() {
                [value, condition, ..] => arms.push((value.clone(), Some(condition.clone()))),
                [value] => arms.push((value.clone(), None)),
                _ => {}
            }
        }
        if let Some(default) = args.get(1) {
            arms.push((default.clone(), None));
        }
        if arms.is_empty() {
            return Err("piecewise contains no branches".into());
        }
        Ok(Expr::Cases(arms))
    }

    fn parse_integral(&mut self, requested_kind: IntegralKind) -> Result<Expr, String> {
        if self.is_explicit_call() {
            let mut args = self.parse_call_args()?;
            if args.is_empty() {
                return Err("Integrate expects an integrand".into());
            }
            let body = args.remove(0);
            let mut vars = Vec::new();
            for arg in args {
                vars.push(integral_spec_from_expr(arg)?);
            }
            if vars.is_empty() {
                vars.push(IntegralVar {
                    var: body.infer_var(),
                    lower: None,
                    upper: None,
                });
            }
            let kind = inferred_integral_kind(requested_kind, vars.len());
            return Ok(Expr::Integral {
                kind,
                vars,
                body: Box::new(body),
            });
        }

        let mut script_lower = None;
        let mut script_upper = None;
        for _ in 0..2 {
            if self.eat(&Token::Underscore) {
                script_lower = Some(Box::new(self.parse_script_arg()?));
            } else if self.eat(&Token::Caret) {
                script_upper = Some(Box::new(self.parse_script_arg()?));
            }
        }

        self.eat_word("of");
        self.integral_depth += 1;
        let body = match self.parse_relation() {
            Ok(body) => body,
            Err(error) => {
                self.integral_depth = self.integral_depth.saturating_sub(1);
                return Err(error);
            }
        };

        let mut vars = Vec::<IntegralVar>::new();
        while let Some(var) = self.take_differential() {
            vars.push(IntegralVar {
                var,
                lower: None,
                upper: None,
            });
        }

        let mut ranges = Vec::new();
        if self.at_word("from") {
            ranges.push(self.parse_range_spec(true)?);
        }
        while self.eat(&Token::Comma) || self.eat_word("and") {
            if self.range_spec_ahead() {
                ranges.push(self.parse_range_spec(false)?);
            } else {
                break;
            }
        }
        while let Some(var) = self.take_differential() {
            vars.push(IntegralVar {
                var,
                lower: None,
                upper: None,
            });
        }
        if self.at_word("from") {
            ranges.push(self.parse_range_spec(true)?);
        }

        if vars.is_empty() {
            for (var, lower, upper) in &ranges {
                if let Some(var) = var {
                    vars.push(IntegralVar {
                        var: var.clone(),
                        lower: lower.clone().map(Box::new),
                        upper: upper.clone().map(Box::new),
                    });
                }
            }
        }
        if vars.is_empty() {
            vars.push(IntegralVar {
                var: body.infer_var(),
                lower: None,
                upper: None,
            });
        }

        for (var, lower, upper) in ranges {
            let index = var
                .as_ref()
                .and_then(|wanted| vars.iter().position(|spec| spec.var == *wanted))
                .unwrap_or(0);
            if let Some(spec) = vars.get_mut(index) {
                spec.lower = lower.map(Box::new);
                spec.upper = upper.map(Box::new);
            }
        }
        if let Some(first) = vars.first_mut() {
            if script_lower.is_some() {
                first.lower = script_lower;
            }
            if script_upper.is_some() {
                first.upper = script_upper;
            }
        }

        // In conventional "dx dy" notation x is the inner variable and y the
        // outer variable. Store outer-to-inner, matching Wolfram iterators.
        if vars.len() > 1 {
            vars.reverse();
        }
        let kind = inferred_integral_kind(requested_kind, vars.len());
        self.integral_depth = self.integral_depth.saturating_sub(1);
        Ok(Expr::Integral {
            kind,
            vars,
            body: Box::new(body),
        })
    }

    fn parse_big_op(&mut self, op: BigOp) -> Result<Expr, String> {
        if self.is_explicit_call() {
            let mut args = self.parse_call_args()?;
            if args.is_empty() {
                return Err("sum/product expects a body".into());
            }
            let mut body = args.remove(0);
            let mut specs = Vec::new();
            for arg in args {
                specs.push(big_op_spec_from_expr(arg)?);
            }
            if specs.is_empty() {
                specs.push((Some(body.infer_var()), None, None));
            }
            for (var, lower, upper) in specs.into_iter().rev() {
                body = Expr::BigOp {
                    op,
                    var: var.map(Box::new),
                    lower: lower.map(Box::new),
                    upper: upper.map(Box::new),
                    body: Box::new(body),
                };
            }
            return Ok(body);
        }

        let mut var = None;
        let mut lower = None;
        let mut upper = None;

        if self.eat(&Token::Underscore) {
            let script = self.parse_script_arg()?;
            let (v, l, _) = big_op_spec_from_expr(script)?;
            var = v;
            lower = l;
        }
        if self.eat(&Token::Caret) {
            upper = Some(self.parse_script_arg()?);
        }

        self.eat_word("of");
        let leading_range = if self.at_word("from") {
            Some(self.parse_range_spec(true)?)
        } else {
            None
        };
        let body = self.parse_relation()?;

        let trailing_range = if self.eat(&Token::Comma) {
            if self.range_spec_ahead() {
                Some(self.parse_range_spec(false)?)
            } else {
                None
            }
        } else if self.at_word("from") {
            Some(self.parse_range_spec(true)?)
        } else {
            None
        };

        if let Some((range_var, range_lower, range_upper)) = trailing_range.or(leading_range) {
            var = range_var.or(var);
            lower = range_lower.or(lower);
            upper = range_upper.or(upper);
        }
        if var.is_none() {
            var = Some(infer_index_var(&body));
        }
        Ok(Expr::BigOp {
            op,
            var: var.map(Box::new),
            lower: lower.map(Box::new),
            upper: upper.map(Box::new),
            body: Box::new(body),
        })
    }

    fn parse_limit(&mut self) -> Result<Expr, String> {
        if self.is_explicit_call() {
            let args = self.parse_call_args()?;
            if args.len() < 2 {
                return Err("Limit expects a body and a variable rule".into());
            }
            let (var, target, dir) = limit_rule_from_expr(args[1].clone())?;
            return Ok(Expr::Limit {
                var: Box::new(var),
                target: Box::new(target),
                dir,
                body: Box::new(args[0].clone()),
            });
        }

        let mut rule = None;
        if self.eat(&Token::Underscore) {
            let specification = self.parse_script_arg()?;
            rule = Some(limit_rule_from_expr(specification)?);
        }

        self.eat_word("of");
        let body = self.parse_relation()?;
        let (var, target, mut dir) = if let Some(rule) = rule {
            rule
        } else {
            if !self.eat_word("as") {
                return Err(self.error_here("expected 'as' before the limit variable"));
            }
            let var = match self.current() {
                Token::LParen => self.parse_group(Token::LParen, Token::RParen, Fence::Paren)?,
                Token::Ident(_) => match self.advance() {
                    Token::Ident(var) => symbol_expr(var),
                    _ => unreachable!(),
                },
                token => return Err(format!("expected limit variable, found {token:?}")),
            };
            if matches!(self.current(), Token::Rel(RelOp::To)) {
                self.advance();
            } else {
                let _ = self.eat_word("approaches")
                    || self.eat_word("approach")
                    || self.eat_word("tends");
                self.eat_word("to");
            }
            let target = self.parse_unary()?;
            (var, target, LimitDir::Both)
        };

        if self.eat(&Token::Plus) {
            dir = LimitDir::Above;
        } else if self.eat(&Token::Minus) {
            dir = LimitDir::Below;
        } else if self.eat_word("from") {
            self.eat_word("the");
            if self.eat_word("right") || self.eat_word("above") {
                dir = LimitDir::Above;
            } else if self.eat_word("left") || self.eat_word("below") {
                dir = LimitDir::Below;
            }
        }

        Ok(Expr::Limit {
            var: Box::new(var),
            target: Box::new(target),
            dir,
            body: Box::new(body),
        })
    }

    fn parse_named_derivative(&mut self, partial: bool, order: Expr) -> Result<Expr, String> {
        if self.is_explicit_call() {
            return self.parse_d_call(partial);
        }
        self.eat_word("of");
        let body = self.parse_relation()?;
        let mut vars = Vec::new();

        if self.eat_word("with") {
            self.eat_word("respect");
            self.eat_word("to");
        } else {
            self.eat_word("wrt");
        }
        while let Token::Ident(var) = self.current().clone() {
            if symbols::is_stop_word(&var) {
                break;
            }
            self.advance();
            vars.push((symbol_expr(var), order.clone()));
            if !self.eat(&Token::Comma) && !self.eat_word("and") {
                break;
            }
        }
        if vars.is_empty() {
            vars.push((body.infer_var(), order.clone()));
        }
        Ok(Expr::Derivative {
            order: Box::new(order),
            vars,
            body: Some(Box::new(body)),
            partial,
        })
    }

    fn parse_d_call(&mut self, force_partial: bool) -> Result<Expr, String> {
        let mut args = self.parse_call_args()?;
        if args.is_empty() {
            return Err("D expects an expression".into());
        }
        let body = args.remove(0);
        let mut vars = Vec::new();
        for arg in args {
            match arg {
                Expr::Fenced(Fence::Brace, values) if !values.is_empty() => {
                    let var = values[0].clone();
                    let order = values.get(1).cloned().unwrap_or_else(|| Expr::num("1"));
                    vars.push((var, order));
                }
                var => vars.push((var, Expr::num("1"))),
            }
        }
        if vars.is_empty() {
            vars.push((body.infer_var(), Expr::num("1")));
        }
        let order = sum_orders(vars.iter().map(|(_, order)| order.clone()).collect());
        let distinct_vars = vars
            .iter()
            .map(|(var, _)| format!("{var:?}"))
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        Ok(Expr::Derivative {
            order: Box::new(order),
            vars,
            body: Some(Box::new(body)),
            partial: force_partial || distinct_vars > 1,
        })
    }

    fn looks_like_leibniz(&self) -> bool {
        for offset in 0..10 {
            match self.peek(offset) {
                Token::Slash => return true,
                Token::Plus | Token::Minus | Token::Comma | Token::Semicolon | Token::Eof => {
                    return false;
                }
                _ => {}
            }
        }
        false
    }

    fn parse_leibniz(&mut self, partial: bool) -> Result<Expr, String> {
        let mut numerator_order = Expr::num("1");
        if self.eat(&Token::Caret) {
            numerator_order = self.parse_script_arg()?;
        }
        let numerator_body = if matches!(self.current(), Token::Slash) {
            None
        } else {
            Some(self.parse_power()?)
        };
        self.expect(Token::Slash, "expected '/' in derivative")?;
        let vars = self.parse_derivative_denominator(partial)?;
        let body = if numerator_body.is_some() {
            numerator_body
        } else if self.can_start_implicit_factor() {
            Some(self.parse_relation()?)
        } else {
            None
        };
        let order = if numerator_order == Expr::num("1") {
            sum_orders(vars.iter().map(|(_, order)| order.clone()).collect())
        } else {
            numerator_order
        };
        Ok(Expr::Derivative {
            order: Box::new(order),
            vars,
            body: body.map(Box::new),
            partial,
        })
    }

    fn parse_differential_quotient(&mut self, numerator: String) -> Result<Expr, String> {
        let partial = numerator.to_lowercase().starts_with("partial");
        let body_name = differential_variable(&numerator);
        let vars = self.parse_derivative_denominator(partial)?;
        let order = sum_orders(vars.iter().map(|(_, order)| order.clone()).collect());
        Ok(Expr::Derivative {
            order: Box::new(order),
            vars,
            body: Some(Box::new(symbol_expr(body_name))),
            partial,
        })
    }

    fn parse_derivative_denominator(&mut self, partial: bool) -> Result<Vec<(Expr, Expr)>, String> {
        let mut vars = Vec::new();
        loop {
            let var = match self.current().clone() {
                Token::Ident(word) if is_differential_name(&word) => {
                    self.advance();
                    symbol_expr(differential_variable(&word))
                }
                Token::Ident(word)
                    if word.eq_ignore_ascii_case("d") || word.eq_ignore_ascii_case("partial") =>
                {
                    self.advance();
                    match self.advance() {
                        Token::Ident(var) => symbol_expr(var),
                        token => {
                            return Err(format!(
                                "expected variable after differential, found {token:?}"
                            ));
                        }
                    }
                }
                _ => break,
            };
            let order = if self.eat(&Token::Caret) {
                self.parse_script_arg()?
            } else {
                Expr::num("1")
            };
            vars.push((var, order));

            let starts_next = matches!(
                self.current(),
                Token::Ident(word)
                    if is_differential_name(word)
                        || word.eq_ignore_ascii_case("d")
                        || (partial && word.eq_ignore_ascii_case("partial"))
            );
            if !starts_next {
                break;
            }
        }
        if vars.is_empty() {
            Err(self.error_here("expected derivative denominator"))
        } else {
            Ok(vars)
        }
    }

    fn parse_evaluation(&mut self) -> Result<Expr, String> {
        let body = self.parse_relation()?;
        if !self.at_word("from") {
            return Ok(body);
        }
        let (_, lower, upper) = self.parse_range_spec(true)?;
        Ok(Expr::Eval {
            body: Box::new(body),
            lower: lower.map(Box::new),
            upper: upper.map(Box::new),
        })
    }

    fn take_differential(&mut self) -> Option<Expr> {
        match self.current().clone() {
            Token::Ident(name) if is_differential_name(&name) => {
                self.advance();
                Some(symbol_expr(differential_variable(&name)))
            }
            Token::Ident(name) if name.eq_ignore_ascii_case("d") => {
                if let Token::Ident(var) = self.peek(1).clone() {
                    self.advance();
                    self.advance();
                    Some(symbol_expr(var))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn range_spec_ahead(&self) -> bool {
        self.at_word("from")
            || matches!(
                (self.current(), self.peek(1)),
                (Token::Ident(_), Token::Rel(RelOp::Eq))
            )
    }

    fn parse_range_spec(&mut self, require_from: bool) -> Result<RangeSpec, String> {
        let had_from = self.eat_word("from");
        if require_from && !had_from {
            return Err(self.error_here("expected 'from'"));
        }

        let mut var = None;
        if matches!(
            (self.current(), self.peek(1)),
            (Token::Ident(_), Token::Rel(RelOp::Eq))
        ) {
            if let Token::Ident(name) = self.advance() {
                var = Some(symbol_expr(name));
            }
            self.advance();
        }

        let lower = self.parse_relation()?;
        if self.eat(&Token::DotDot) {
            let upper = self.parse_relation()?;
            return Ok((var, Some(lower), Some(upper)));
        }
        if self.eat_word("to") || matches!(self.current(), Token::Rel(RelOp::To)) {
            if matches!(self.current(), Token::Rel(RelOp::To)) {
                self.advance();
            }
            let upper = self.parse_relation()?;
            return Ok((var, Some(lower), Some(upper)));
        }
        Err(self.error_here("expected 'to' or '..' in range"))
    }

    fn is_explicit_call(&self) -> bool {
        matches!(self.current(), Token::LBracket)
            || (matches!(self.current(), Token::LParen) && self.group_has_top_level_comma())
    }

    fn group_has_top_level_comma(&self) -> bool {
        if !matches!(self.current(), Token::LParen) {
            return false;
        }
        let mut depth = 0usize;
        for token in self.tokens.iter().skip(self.pos) {
            match token.token {
                Token::LParen | Token::LBracket | Token::LBrace => depth += 1,
                Token::RParen | Token::RBracket | Token::RBrace => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return false;
                    }
                }
                Token::Comma if depth == 1 => return true,
                Token::Eof => return false,
                _ => {}
            }
        }
        false
    }

    fn can_start_implicit_factor(&self) -> bool {
        if self
            .delimiter_closers
            .last()
            .is_some_and(|close| close == self.current())
        {
            return false;
        }
        match self.current() {
            Token::Number(_)
            | Token::LParen
            | Token::LBracket
            | Token::LBrace
            | Token::Pipe
            | Token::DoublePipe
            | Token::LFloor
            | Token::LCeil => true,
            Token::Ident(word) => {
                let separated_differential =
                    word.eq_ignore_ascii_case("d") && matches!(self.peek(1), Token::Ident(_));
                if self.integral_depth > 0 && (is_differential_name(word) || separated_differential)
                {
                    return false;
                }
                !symbols::is_stop_word(word)
                    && !matches!(
                        word.to_lowercase().as_str(),
                        "factorial" | "percent" | "degree" | "degrees" | "squared" | "cubed"
                    )
            }
            _ => false,
        }
    }

    fn can_start_function_factor(&self) -> bool {
        match self.current() {
            Token::Number(_) => true,
            Token::Ident(word) => {
                let separated_differential =
                    word.eq_ignore_ascii_case("d") && matches!(self.peek(1), Token::Ident(_));
                !symbols::is_prefix_function(word)
                    && !symbols::is_stop_word(word)
                    && !(self.integral_depth > 0
                        && (is_differential_name(word) || separated_differential))
            }
            _ => false,
        }
    }
}

fn symbol_expr(name: String) -> Expr {
    if symbols::greek(&name).is_some() || symbols::constant(&name).is_some() {
        Expr::Var(name)
    } else if name.chars().count() > 1 {
        Expr::Text(name)
    } else {
        Expr::Var(name)
    }
}

fn is_differential_name(name: &str) -> bool {
    symbols::DIFFERENTIALS
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(name))
}

fn differential_variable(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower.starts_with("partial") {
        return name.chars().skip("partial".chars().count()).collect();
    }
    name.strip_prefix('d')
        .or_else(|| name.strip_prefix('D'))
        .unwrap_or(name)
        .to_string()
}

fn callable(expr: &Expr) -> bool {
    match expr {
        Expr::Var(name) => {
            symbols::function_name(name).is_some()
                || matches!(
                    name.to_lowercase().as_str(),
                    "f" | "g" | "h" | "p" | "q" | "u" | "v" | "w"
                )
        }
        Expr::Func { .. } | Expr::Primed(_, _) => true,
        Expr::Subscript(base, _) => callable(base),
        _ => false,
    }
}

fn add_primes(expr: Expr, count: u8) -> Expr {
    match expr {
        Expr::Func {
            name,
            args,
            sub,
            power,
            primes,
        } => Expr::Func {
            name,
            args,
            sub,
            power,
            primes: primes.saturating_add(count),
        },
        Expr::Primed(base, old) => Expr::Primed(base, old.saturating_add(count)),
        other => Expr::Primed(Box::new(other), count),
    }
}

fn make_call(expr: Expr, args: Vec<Expr>) -> Result<Expr, String> {
    match expr {
        Expr::Var(name) => Ok(Expr::Func {
            name,
            args,
            sub: None,
            power: None,
            primes: 0,
        }),
        Expr::Primed(base, primes) => match *base {
            Expr::Var(name) => Ok(Expr::Func {
                name,
                args,
                sub: None,
                power: None,
                primes,
            }),
            other => Ok(Expr::Mul(
                Box::new(Expr::Primed(Box::new(other), primes)),
                Box::new(Expr::Fenced(Fence::Paren, args)),
            )),
        },
        Expr::Subscript(base, sub) => match *base {
            Expr::Var(name) => Ok(Expr::Func {
                name,
                args,
                sub: Some(sub),
                power: None,
                primes: 0,
            }),
            other => Ok(Expr::Mul(
                Box::new(Expr::Subscript(Box::new(other), sub)),
                Box::new(Expr::Fenced(Fence::Paren, args)),
            )),
        },
        _ => Err("expression is not callable".into()),
    }
}

fn unwrap_single_fence(expr: Expr) -> Expr {
    match expr {
        Expr::Fenced(_, mut values) if values.len() == 1 => values.remove(0),
        other => other,
    }
}

fn expression_rows(expr: &Expr) -> Option<Vec<Vec<Expr>>> {
    match expr {
        Expr::Matrix { rows, .. } => Some(rows.clone()),
        Expr::Fenced(Fence::Brace, values) => {
            let nested: Option<Vec<Vec<Expr>>> = values
                .iter()
                .map(|value| match value {
                    Expr::Fenced(Fence::Brace, row) => Some(row.clone()),
                    _ => None,
                })
                .collect();
            nested.or_else(|| Some(vec![values.clone()]))
        }
        _ => None,
    }
}

fn integral_spec_from_expr(expr: Expr) -> Result<IntegralVar, String> {
    match expr {
        Expr::Fenced(Fence::Brace, values) => match values.as_slice() {
            [var] => Ok(IntegralVar {
                var: var.clone(),
                lower: None,
                upper: None,
            }),
            [var, upper] => Ok(IntegralVar {
                var: var.clone(),
                lower: None,
                upper: Some(Box::new(upper.clone())),
            }),
            [var, lower, upper, ..] => Ok(IntegralVar {
                var: var.clone(),
                lower: Some(Box::new(lower.clone())),
                upper: Some(Box::new(upper.clone())),
            }),
            [] => Err("empty integration iterator".into()),
        },
        var => Ok(IntegralVar {
            var,
            lower: None,
            upper: None,
        }),
    }
}

fn big_op_spec_from_expr(expr: Expr) -> Result<RangeSpec, String> {
    match expr {
        Expr::Fenced(Fence::Brace, values) => match values.as_slice() {
            [var] => Ok((Some(var.clone()), None, None)),
            [var, upper] => Ok((Some(var.clone()), None, Some(upper.clone()))),
            [var, lower, upper, ..] => {
                Ok((Some(var.clone()), Some(lower.clone()), Some(upper.clone())))
            }
            [] => Err("empty iterator".into()),
        },
        Expr::Rel(var, RelOp::Eq, lower) => Ok((Some(*var), Some(*lower), None)),
        other => Ok((Some(other), None, None)),
    }
}

fn limit_rule_from_expr(expr: Expr) -> Result<(Expr, Expr, LimitDir), String> {
    match expr {
        Expr::Rel(var, RelOp::To, target) => {
            let (target, dir) = match *target {
                Expr::Pos(value) => (*value, LimitDir::Above),
                Expr::Neg(value) => (Expr::Neg(value), LimitDir::Both),
                other => (other, LimitDir::Both),
            };
            Ok((*var, target, dir))
        }
        Expr::Fenced(Fence::Brace, rules) if !rules.is_empty() => {
            let parsed = rules
                .into_iter()
                .map(limit_rule_from_expr)
                .collect::<Result<Vec<_>, _>>()?;
            let direction = parsed
                .first()
                .map(|(_, _, direction)| *direction)
                .filter(|direction| {
                    parsed
                        .iter()
                        .all(|(_, _, candidate)| candidate == direction)
                })
                .unwrap_or(LimitDir::Both);
            let vars = parsed.iter().map(|(var, _, _)| var.clone()).collect();
            let targets = parsed.into_iter().map(|(_, target, _)| target).collect();
            Ok((
                Expr::Fenced(Fence::Paren, vars),
                Expr::Fenced(Fence::Paren, targets),
                direction,
            ))
        }
        Expr::Fenced(_, mut values) if values.len() == 1 => limit_rule_from_expr(values.remove(0)),
        _ => Err("limit specification must look like x -> a".into()),
    }
}

fn inferred_integral_kind(requested: IntegralKind, variables: usize) -> IntegralKind {
    if requested != IntegralKind::Single {
        return requested;
    }
    match variables {
        2 => IntegralKind::Double,
        3.. => IntegralKind::Triple,
        _ => IntegralKind::Single,
    }
}

fn infer_index_var(body: &Expr) -> Expr {
    fn contains(expr: &Expr, wanted: &str) -> bool {
        expr.infer_var() == Expr::var(wanted)
    }
    for name in ["n", "k", "i", "j"] {
        if contains(body, name) {
            return Expr::var(name);
        }
    }
    body.infer_var()
}

fn sum_orders(mut orders: Vec<Expr>) -> Expr {
    if orders.is_empty() {
        return Expr::num("1");
    }
    let numeric_total = orders
        .iter()
        .map(|order| match order {
            Expr::Number(number) => number.parse::<u32>().ok(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .map(|values| values.into_iter().sum::<u32>());
    if let Some(total) = numeric_total {
        return Expr::num(total.to_string());
    }
    let mut total = orders.remove(0);
    for order in orders {
        total = Expr::Add(Box::new(total), Box::new(order));
    }
    total
}

fn latex_escape_text(text: &str) -> String {
    text.replace('\\', "\\textbackslash{}")
        .replace('&', "\\&")
        .replace('%', "\\%")
        .replace('$', "\\$")
        .replace('#', "\\#")
        .replace('_', "\\_")
        .replace('{', "\\{")
        .replace('}', "\\}")
}

fn scientific_parts(number: &str) -> Option<(&str, &str)> {
    let index = number.find(['e', 'E'])?;
    let (mantissa, exponent_with_marker) = number.split_at(index);
    let exponent = exponent_with_marker.get(1..)?;
    (!mantissa.is_empty() && !exponent.is_empty()).then_some((mantissa, exponent))
}

fn latex_decorated_value(expr: &Expr) -> String {
    match expr {
        // In Wolfram input bare E and I are constants, but decorated forms are
        // overwhelmingly field/current symbols in textbook physics.
        Expr::Var(name) if matches!(name.as_str(), "E" | "I") => name.clone(),
        _ => to_latex(expr),
    }
}

fn precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::Rel(..) | Expr::Seq(_) => PREC_REL,
        Expr::Add(..)
        | Expr::Sub(..)
        | Expr::PlusMinus(Some(_), _)
        | Expr::MinusPlus(Some(_), _) => PREC_ADD,
        Expr::Mul(..) | Expr::Times(..) | Expr::Cross(..) | Expr::Div(..) => PREC_MUL,
        Expr::Neg(..) | Expr::Pos(..) | Expr::PlusMinus(None, _) | Expr::MinusPlus(None, _) => {
            PREC_UNARY
        }
        Expr::Pow(..) => PREC_POWER,
        _ => PREC_ATOM,
    }
}

fn latex_child(expr: &Expr, parent_precedence: u8) -> String {
    latex_at(expr, parent_precedence)
}

fn latex_at(expr: &Expr, parent_precedence: u8) -> String {
    let own_precedence = precedence(expr);
    let value = match expr {
        Expr::Number(number) => scientific_parts(number)
            .map(|(mantissa, exponent)| format!("{mantissa} \\times 10^{{{exponent}}}"))
            .unwrap_or_else(|| number.clone()),
        Expr::Var(name) => symbols::constant(name)
            .map(|(latex, _)| latex.to_string())
            .or_else(|| symbols::greek(name).map(|(latex, _)| latex.to_string()))
            .unwrap_or_else(|| latex_escape_text(name)),
        Expr::Text(text) => format!("\\mathrm{{{}}}", latex_escape_text(text)),
        Expr::Differential(var) => format!("\\mathrm{{d}}{}", latex_at(var, PREC_ATOM)),
        Expr::Add(left, right) => format!(
            "{} + {}",
            latex_child(left, PREC_ADD),
            latex_child(right, PREC_ADD)
        ),
        Expr::Sub(left, right) => format!(
            "{} - {}",
            latex_child(left, PREC_ADD),
            latex_child(right, PREC_ADD + 1)
        ),
        Expr::Mul(left, right) => format!(
            "{} \\cdot {}",
            latex_child(left, PREC_MUL),
            latex_child(right, PREC_MUL)
        ),
        Expr::Times(left, right) => format!(
            "{} \\cdot {}",
            latex_child(left, PREC_MUL),
            latex_child(right, PREC_MUL)
        ),
        Expr::Cross(left, right) => format!(
            "{} \\times {}",
            latex_child(left, PREC_MUL),
            latex_child(right, PREC_MUL)
        ),
        Expr::Div(top, bottom) => {
            format!("\\frac{{{}}}{{{}}}", to_latex(top), to_latex(bottom))
        }
        Expr::Pow(base, exponent) => format!(
            "{}^{{{}}}",
            latex_child(base, PREC_POWER),
            to_latex(exponent)
        ),
        Expr::Neg(value) => format!("-{}", latex_child(value, PREC_UNARY)),
        Expr::Pos(value) => format!("+{}", latex_child(value, PREC_UNARY)),
        Expr::PlusMinus(left, right) => match left {
            Some(left) => format!(
                "{} \\pm {}",
                latex_child(left, PREC_ADD),
                latex_child(right, PREC_ADD)
            ),
            None => format!("\\pm {}", latex_child(right, PREC_UNARY)),
        },
        Expr::MinusPlus(left, right) => match left {
            Some(left) => format!(
                "{} \\mp {}",
                latex_child(left, PREC_ADD),
                latex_child(right, PREC_ADD)
            ),
            None => format!("\\mp {}", latex_child(right, PREC_UNARY)),
        },
        Expr::Rel(left, op, right) => {
            format!("{} {} {}", to_latex(left), op.latex(), to_latex(right))
        }
        Expr::Seq(values) => values
            .iter()
            .map(to_latex)
            .collect::<Vec<_>>()
            .join(",\\quad "),
        Expr::Subscript(base, sub) => {
            format!("{}_{{{}}}", latex_decorated_value(base), to_latex(sub))
        }
        Expr::Factorial(value) => format!("{}!", latex_child(value, PREC_ATOM)),
        Expr::Percent(value) => format!("{}\\%", latex_child(value, PREC_ATOM)),
        Expr::Degree(value) => format!("{}^\\circ", latex_child(value, PREC_ATOM)),
        Expr::Fenced(fence, values) => {
            let inner = values.iter().map(to_latex).collect::<Vec<_>>().join(", ");
            let (left, right) = match fence {
                Fence::Paren => ("\\left(", "\\right)"),
                Fence::Bracket => ("\\left[", "\\right]"),
                Fence::Brace => ("\\left\\{", "\\right\\}"),
                Fence::Abs => ("\\left|", "\\right|"),
                Fence::Norm => ("\\left\\lVert", "\\right\\rVert"),
                Fence::Floor => ("\\left\\lfloor", "\\right\\rfloor"),
                Fence::Ceil => ("\\left\\lceil", "\\right\\rceil"),
                Fence::Angle => ("\\left\\langle", "\\right\\rangle"),
                Fence::None => ("", ""),
            };
            format!("{left}{inner}{right}")
        }
        Expr::Func {
            name,
            args,
            sub,
            power,
            primes,
        } => {
            let mut operator = if let Some((canonical, macro_name)) = symbols::function_name(name) {
                if canonical.starts_with('\\') {
                    canonical.to_string()
                } else if macro_name {
                    format!("\\{canonical}")
                } else {
                    format!("\\operatorname{{{canonical}}}")
                }
            } else if name.chars().count() == 1 {
                latex_escape_text(name)
            } else {
                format!("\\operatorname{{{}}}", latex_escape_text(name))
            };
            if let Some(sub) = sub {
                operator.push_str(&format!("_{{{}}}", to_latex(sub)));
            }
            if let Some(power) = power {
                operator.push_str(&format!("^{{{}}}", to_latex(power)));
            }
            operator.push_str(&"'".repeat(*primes as usize));
            if args.is_empty() {
                operator
            } else {
                let args = args.iter().map(to_latex).collect::<Vec<_>>().join(", ");
                format!("{operator}\\left({args}\\right)")
            }
        }
        Expr::Sqrt(value) => format!("\\sqrt{{{}}}", to_latex(value)),
        Expr::Root(index, value) => {
            format!("\\sqrt[{}]{{{}}}", to_latex(index), to_latex(value))
        }
        Expr::Binomial(n, k) => format!("\\binom{{{}}}{{{}}}", to_latex(n), to_latex(k)),
        Expr::Accent(accent, value) => {
            let command = match accent {
                Accent::Vec => "vec",
                Accent::Hat => "hat",
                Accent::Bar => "bar",
                Accent::Dot => "dot",
                Accent::DDot => "ddot",
                Accent::Tilde => "tilde",
            };
            format!("\\{command}{{{}}}", latex_decorated_value(value))
        }
        Expr::Matrix { rows, fence } => {
            let environment = match fence {
                Fence::Paren => "pmatrix",
                Fence::Abs => "vmatrix",
                Fence::Norm => "Vmatrix",
                Fence::None => "matrix",
                _ => "bmatrix",
            };
            let rows = rows
                .iter()
                .map(|row| row.iter().map(to_latex).collect::<Vec<_>>().join(" & "))
                .collect::<Vec<_>>()
                .join(" \\\\ ");
            format!("\\begin{{{environment}}} {rows} \\end{{{environment}}}")
        }
        Expr::Cases(arms) => {
            let rows = arms
                .iter()
                .map(|(value, condition)| match condition {
                    Some(condition) => {
                        format!("{} & {}", to_latex(value), to_latex(condition))
                    }
                    None => format!("{} & \\text{{otherwise}}", to_latex(value)),
                })
                .collect::<Vec<_>>()
                .join(" \\\\ ");
            format!("\\begin{{cases}} {rows} \\end{{cases}}")
        }
        Expr::Limit {
            var,
            target,
            dir,
            body,
        } => {
            let direction = match dir {
                LimitDir::Both => String::new(),
                LimitDir::Below => "^{-}".into(),
                LimitDir::Above => "^{+}".into(),
            };
            format!(
                "\\lim_{{{}\\to {}{}}} {}",
                to_latex(var),
                to_latex(target),
                direction,
                to_latex(body)
            )
        }
        Expr::Derivative {
            order,
            vars,
            body,
            partial,
        } => {
            let differential = if *partial { "\\partial" } else { "\\mathrm{d}" };
            let order_one = order.as_ref() == &Expr::num("1");
            let numerator = if order_one {
                differential.to_string()
            } else {
                format!("{differential}^{{{}}}", to_latex(order))
            };
            let denominator = vars
                .iter()
                .map(|(var, var_order)| {
                    if var_order == &Expr::num("1") {
                        if *partial {
                            format!("{differential} {}", to_latex(var))
                        } else {
                            format!("{differential}{}", to_latex(var))
                        }
                    } else {
                        if *partial {
                            format!(
                                "{differential} {}^{{{}}}",
                                to_latex(var),
                                to_latex(var_order)
                            )
                        } else {
                            format!(
                                "{differential}{}^{{{}}}",
                                to_latex(var),
                                to_latex(var_order)
                            )
                        }
                    }
                })
                .collect::<Vec<_>>()
                .join("\\,");
            let operator = format!("\\frac{{{numerator}}}{{{denominator}}}");
            match body {
                Some(body) => format!("{operator} {}", to_latex(body)),
                None => operator,
            }
        }
        Expr::Primed(value, count) => {
            format!(
                "{}{}",
                latex_child(value, PREC_ATOM),
                "'".repeat(*count as usize)
            )
        }
        Expr::Integral { kind, vars, body } => {
            let has_individual_bounds = vars
                .iter()
                .any(|var| var.lower.is_some() || var.upper.is_some());
            let combined = !has_individual_bounds
                && matches!(kind, IntegralKind::Double | IntegralKind::Triple);
            let signs = if combined {
                match kind {
                    IntegralKind::Double => "\\iint".to_string(),
                    IntegralKind::Triple => "\\iiint".to_string(),
                    _ => "\\int".to_string(),
                }
            } else {
                let individual = vars
                    .iter()
                    .enumerate()
                    .map(|(index, var)| {
                        let sign = match (kind, index) {
                            (IntegralKind::Contour, 0) => "\\oint",
                            (IntegralKind::Surface, 0) => "\\oiint",
                            _ => "\\int",
                        };
                        let lower = var
                            .lower
                            .as_ref()
                            .map(|value| format!("_{{{}}}", to_latex(value)))
                            .unwrap_or_default();
                        let upper = var
                            .upper
                            .as_ref()
                            .map(|value| format!("^{{{}}}", to_latex(value)))
                            .unwrap_or_default();
                        format!("{sign}{lower}{upper}")
                    })
                    .collect::<Vec<_>>()
                    .join("\\!");
                if !individual.is_empty() {
                    individual
                } else {
                    match kind {
                        IntegralKind::Contour => "\\oint".into(),
                        IntegralKind::Surface => "\\oiint".into(),
                        IntegralKind::Double => "\\iint".into(),
                        IntegralKind::Triple => "\\iiint".into(),
                        IntegralKind::Single => "\\int".into(),
                    }
                }
            };
            let differentials = vars
                .iter()
                .rev()
                .map(|var| format!("\\,\\mathrm{{d}}{}", to_latex(&var.var)))
                .collect::<String>();
            format!("{signs} {}{differentials}", to_latex(body))
        }
        Expr::BigOp {
            op,
            var,
            lower,
            upper,
            body,
        } => {
            let symbol = match op {
                BigOp::Sum => "\\sum",
                BigOp::Product => "\\prod",
            };
            let lower = match (var, lower) {
                (Some(var), Some(lower)) => {
                    format!("_{{{}={}}}", to_latex(var), to_latex(lower))
                }
                (Some(var), None) => format!("_{{{}}}", to_latex(var)),
                (None, Some(lower)) => format!("_{{{}}}", to_latex(lower)),
                (None, None) => String::new(),
            };
            let upper = upper
                .as_ref()
                .map(|upper| format!("^{{{}}}", to_latex(upper)))
                .unwrap_or_default();
            format!("{symbol}{lower}{upper} {}", to_latex(body))
        }
        Expr::Del { op, body, vars } => {
            let coordinates = if vars.is_empty() {
                String::new()
            } else {
                format!(
                    "_{{{}}}",
                    vars.iter().map(to_latex).collect::<Vec<_>>().join(",")
                )
            };
            match op {
                DelOp::Grad => format!("\\nabla{coordinates} {}", to_latex(body)),
                DelOp::Div => {
                    format!("\\nabla{coordinates}\\!\\cdot {}", to_latex(body))
                }
                DelOp::Curl => {
                    format!("\\nabla{coordinates}\\!\\times {}", to_latex(body))
                }
                DelOp::Laplacian => {
                    format!("\\nabla{coordinates}^2 {}", to_latex(body))
                }
            }
        }
        Expr::Eval { body, lower, upper } => {
            let lower = lower
                .as_ref()
                .map(|value| format!("_{{{}}}", to_latex(value)))
                .unwrap_or_default();
            let upper = upper
                .as_ref()
                .map(|value| format!("^{{{}}}", to_latex(value)))
                .unwrap_or_default();
            format!("\\left[{}\\right]{lower}{upper}", to_latex(body))
        }
    };
    if own_precedence < parent_precedence && !matches!(expr, Expr::Fenced(..)) {
        format!("\\left({value}\\right)")
    } else {
        value
    }
}

/// Convert a parsed expression to LaTeX.
pub fn to_latex(expr: &Expr) -> String {
    latex_at(expr, 0)
}

/// Parse a query and return its LaTeX representation.
pub fn parse_and_convert(input: &str) -> Result<String, String> {
    let mut parser = Parser::new(input);
    parser.parse().map(|expr| to_latex(&expr))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn latex(input: &str) -> String {
        parse_and_convert(input).unwrap_or_else(|error| panic!("{input:?}: {error}"))
    }

    #[test]
    fn arithmetic_precedence_and_scripts() {
        assert_eq!(latex("1 + 2 * 3"), "1 + 2 \\cdot 3");
        assert_eq!(latex("-x^2"), "-x^{2}");
        assert_eq!(latex("2^-3"), "2^{-3}");
        assert!(latex("F_net = ma").contains("F_{\\mathrm{net}}"));
    }

    #[test]
    fn elementary_functions_and_fences() {
        assert_eq!(latex("sin^2 x"), "\\sin^{2}\\left(x\\right)");
        assert_eq!(latex("log_2 8"), "\\log_{2}\\left(8\\right)");
        assert_eq!(latex("sqrt(1-x^2)"), "\\sqrt{1 - x^{2}}");
        assert_eq!(
            latex("|x| + ||v||"),
            "\\left|x\\right| + \\left\\lVertv\\right\\rVert"
        );
    }

    #[test]
    fn wolfram_calculus_forms() {
        assert_eq!(
            latex("Integrate[x^2, {x, 0, 1}]"),
            "\\int_{0}^{1} x^{2}\\,\\mathrm{d}x"
        );
        assert_eq!(
            latex("D[x^3, {x, 2}]"),
            "\\frac{\\mathrm{d}^{2}}{\\mathrm{d}x^{2}} x^{3}"
        );
        assert_eq!(
            latex("Limit[Sin[x]/x, x -> 0]"),
            "\\lim_{x\\to 0} \\frac{\\sin\\left(x\\right)}{x}"
        );
        assert_eq!(
            latex("Sum[1/n^2, {n, 1, infinity}]"),
            "\\sum_{n=1}^{\\infty} \\frac{1}{n^{2}}"
        );
        assert_eq!(latex("Product[k, {k, 1, n}]"), "\\prod_{k=1}^{n} k");
    }

    #[test]
    fn wolfram_alpha_natural_calculus_forms() {
        assert_eq!(
            latex("integrate x^2 sin^3 x dx"),
            "\\int x^{2} \\cdot \\sin^{3}\\left(x\\right)\\,\\mathrm{d}x"
        );
        assert_eq!(
            latex("int sinx/x dx, x=0..infinity"),
            "\\int_{0}^{\\infty} \\frac{\\sin\\left(x\\right)}{x}\\,\\mathrm{d}x"
        );
        assert_eq!(
            latex("second derivative of sin(2x)"),
            "\\frac{\\mathrm{d}^{2}}{\\mathrm{d}x^{2}} \\sin\\left(2 \\cdot x\\right)"
        );
        assert_eq!(
            latex("lim x/|x| as x->0+"),
            "\\lim_{x\\to 0^{+}} \\frac{x}{\\left|x\\right|}"
        );
        assert_eq!(
            latex("sum 1/n^2, n=1 to infinity"),
            "\\sum_{n=1}^{\\infty} \\frac{1}{n^{2}}"
        );
    }

    #[test]
    fn multivariable_and_physics_notation() {
        assert!(latex("∂^2 f/∂x∂y").contains("\\partial x\\,\\partial y"));
        assert!(latex("iint x y dx dy, x=0..1, y=0..2").contains("\\int"));
        assert_eq!(latex("nabla dot F"), "\\nabla\\!\\cdot F");
        assert_eq!(latex("v cross B"), "v \\times B");
        assert_eq!(latex("vec(F)_net"), "\\vec{F}_{\\mathrm{net}}");
        assert!(latex("1.5e-3 m/s^2").contains("1.5 \\times 10^{-3}"));
    }

    #[test]
    fn matrices_piecewise_and_combinatorics() {
        assert!(latex("{{1,2},{3,4}}").contains("\\begin{bmatrix}"));
        assert!(latex("det {{1,2},{3,4}}").contains("\\begin{vmatrix}"));
        assert_eq!(latex("n choose k"), "\\binom{n}{k}");
        assert!(latex("Piecewise[{{x^2, x<0}, {x, x>=0}}]").contains("\\begin{cases}"));
    }

    #[test]
    fn invalid_input_is_reported() {
        assert!(parse_and_convert("").is_err());
        assert!(parse_and_convert("sin(").is_err());
        assert!(parse_and_convert("Integrate[]").is_err());
        assert!(parse_and_convert("x @ y").is_err());
    }
}

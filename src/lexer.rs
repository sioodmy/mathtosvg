//! Tokeniser for Wolfram|Alpha-style math input.

use crate::ast::RelOp;
use crate::symbols;

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Number(String),
    Ident(String),

    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Underscore,
    Cdot,
    Cross,
    PlusMinus,
    MinusPlus,

    Bang,
    Prime(u8),
    Percent,
    Degree,

    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Pipe,
    DoublePipe,
    LFloor,
    RFloor,
    LCeil,
    RCeil,

    Comma,
    Semicolon,
    Colon,
    /// `..` range, as in `x=0..infinity`.
    DotDot,

    Rel(RelOp),
    /// An unsupported character, retained so the parser cannot silently
    /// change the meaning of an input by dropping it.
    Invalid(char),
    Eof,
}

impl Token {
    /// True when the identifier equals `word`, ignoring case.
    pub fn is_word(&self, word: &str) -> bool {
        matches!(self, Token::Ident(s) if s.eq_ignore_ascii_case(word))
    }
}

/// A token plus whether whitespace preceded it. The flag distinguishes
/// `log2 x` (base 2) from `log 2x` (argument `2x`).
#[derive(Debug, Clone)]
pub struct Lexed {
    pub token: Token,
    pub spaced: bool,
}

pub fn tokenize(input: &str) -> Vec<Lexed> {
    Lexer::new(input).run()
}

struct Lexer<'a> {
    chars: Vec<char>,
    pos: usize,
    out: Vec<Lexed>,
    /// Depth of a brace/paren group opened directly after `_` or `^`, inside
    /// which identifiers keep their spelling (`F_{net}`).
    literal_depth: Option<usize>,
    group_depth: usize,
    _marker: std::marker::PhantomData<&'a ()>,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            chars: input.chars().collect(),
            pos: 0,
            out: Vec::new(),
            literal_depth: None,
            group_depth: 0,
            _marker: std::marker::PhantomData,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, k: usize) -> Option<char> {
        self.chars.get(self.pos + k).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn push(&mut self, token: Token, spaced: bool) {
        self.out.push(Lexed { token, spaced });
    }

    /// Identifiers keep their spelling right after `_` and inside a group opened
    /// immediately after one, so `F_net` stays one label. Exponents are ordinary
    /// math and still get split (`e^ix` is `e^{i x}`).
    fn in_literal_context(&self) -> bool {
        if self.literal_depth.is_some() {
            return true;
        }
        matches!(self.out.last().map(|l| &l.token), Some(Token::Underscore))
    }

    fn followed_by_function_bracket(&self) -> bool {
        let mut position = self.pos;
        while matches!(self.chars.get(position), Some(character) if character.is_whitespace()) {
            position += 1;
        }
        while matches!(
            self.chars.get(position),
            Some('\'') | Some('\u{2032}') | Some('\u{2033}') | Some('\u{2034}')
        ) {
            position += 1;
        }
        while matches!(self.chars.get(position), Some(character) if character.is_whitespace()) {
            position += 1;
        }
        self.chars.get(position) == Some(&'[')
    }

    fn run(mut self) -> Vec<Lexed> {
        loop {
            let mut spaced = self.out.is_empty();
            while matches!(self.peek(), Some(c) if c.is_whitespace()) {
                self.bump();
                spaced = true;
            }
            let Some(c) = self.peek() else { break };

            if c == '\\' && self.peek_at(1) == Some('[') {
                self.pos += 2;
                let start = self.pos;
                while !matches!(self.peek(), Some(']') | None) {
                    self.pos += 1;
                }
                if self.peek() == Some(']') {
                    let name: String = self.chars[start..self.pos].iter().collect();
                    self.pos += 1;
                    self.push(
                        named_character_token(&name).unwrap_or(Token::Invalid('\\')),
                        spaced,
                    );
                } else {
                    self.push(Token::Invalid('\\'), spaced);
                }
                continue;
            }

            // Multi-character operators first.
            if c == '-' && self.peek_at(1) == Some('>') {
                self.pos += 2;
                self.push(Token::Rel(RelOp::To), spaced);
                continue;
            }
            if c == '=' && self.peek_at(1) == Some('=') {
                self.pos += 2;
                self.push(Token::Rel(RelOp::Eq), spaced);
                continue;
            }
            if c == '<' && self.peek_at(1) == Some('=') {
                self.pos += 2;
                self.push(Token::Rel(RelOp::Le), spaced);
                continue;
            }
            if c == '>' && self.peek_at(1) == Some('=') {
                self.pos += 2;
                self.push(Token::Rel(RelOp::Ge), spaced);
                continue;
            }
            if c == '!' && self.peek_at(1) == Some('=') {
                self.pos += 2;
                self.push(Token::Rel(RelOp::Ne), spaced);
                continue;
            }
            if c == '<' && self.peek_at(1) == Some('>') {
                self.pos += 2;
                self.push(Token::Rel(RelOp::Ne), spaced);
                continue;
            }
            if c == '~' && self.peek_at(1) == Some('~') {
                self.pos += 2;
                self.push(Token::Rel(RelOp::Approx), spaced);
                continue;
            }
            if c == '~' && self.peek_at(1) == Some('=') {
                self.pos += 2;
                self.push(Token::Rel(RelOp::Approx), spaced);
                continue;
            }
            if c == '+' && self.peek_at(1) == Some('-') {
                self.pos += 2;
                self.push(Token::PlusMinus, spaced);
                continue;
            }
            if c == '-' && self.peek_at(1) == Some('+') {
                self.pos += 2;
                self.push(Token::MinusPlus, spaced);
                continue;
            }
            if c == '*' && self.peek_at(1) == Some('*') {
                self.pos += 2;
                self.push(Token::Caret, spaced);
                continue;
            }
            if c == '.' && self.peek_at(1) == Some('.') {
                self.pos += 2;
                // `...` also appears; swallow the extra dot.
                if self.peek() == Some('.') {
                    self.bump();
                }
                self.push(Token::DotDot, spaced);
                continue;
            }
            if c == '|' && self.peek_at(1) == Some('|') {
                self.pos += 2;
                self.push(Token::DoublePipe, spaced);
                continue;
            }

            // Unicode super/subscript digit runs, e.g. `x²` and `v₀`.
            if let Some(sign) = superscript_sign(c)
                && self.peek_at(1).and_then(superscript_digit).is_some()
            {
                self.pos += 1;
                self.push(Token::Caret, spaced);
                self.push(sign, false);
                let mut digits = String::new();
                while let Some(digit) = self.peek().and_then(superscript_digit) {
                    digits.push(digit);
                    self.pos += 1;
                }
                self.push(Token::Number(digits), false);
                continue;
            }
            if let Some(d) = superscript_digit(c) {
                let mut digits = String::from(d);
                self.pos += 1;
                while let Some(d) = self.peek().and_then(superscript_digit) {
                    digits.push(d);
                    self.pos += 1;
                }
                self.push(Token::Caret, spaced);
                self.push(Token::Number(digits), false);
                continue;
            }
            if let Some(d) = subscript_digit(c) {
                let mut digits = String::from(d);
                self.pos += 1;
                while let Some(d) = self.peek().and_then(subscript_digit) {
                    digits.push(d);
                    self.pos += 1;
                }
                self.push(Token::Underscore, spaced);
                self.push(Token::Number(digits), false);
                continue;
            }

            // Numbers, including `1.5e-3`.
            if c.is_ascii_digit()
                || (c == '.' && matches!(self.peek_at(1), Some(d) if d.is_ascii_digit()))
            {
                let num = self.lex_number();
                self.push(Token::Number(num), spaced);
                continue;
            }

            // Identifier runs. Only ASCII letters, so Greek code points and
            // other symbols are handled below as standalone tokens.
            if c.is_ascii_alphabetic() {
                let start = self.pos;
                while matches!(self.peek(), Some(ch) if ch.is_ascii_alphabetic()) {
                    self.pos += 1;
                }
                let word: String = self.chars[start..self.pos].iter().collect();
                let looks_like_call = self.followed_by_function_bracket();
                let camel_case = word.chars().skip(1).any(char::is_uppercase);
                if self.in_literal_context() || looks_like_call || camel_case {
                    self.push(Token::Ident(word), spaced);
                } else {
                    let parts = split_ident(&word);
                    let mut first = true;
                    for part in parts {
                        let token = match part.to_lowercase().as_str() {
                            "in" => Token::Rel(RelOp::In),
                            "notin" => Token::Rel(RelOp::NotIn),
                            _ => Token::Ident(part),
                        };
                        self.push(token, spaced && first);
                        first = false;
                    }
                }
                continue;
            }

            self.pos += 1;
            let token = match c {
                '+' => Token::Plus,
                '-' | '\u{2212}' | '\u{2013}' | '\u{2014}' => Token::Minus,
                '*' => Token::Star,
                '\u{00d7}' | '\u{2a2f}' => Token::Cross,
                '/' | '\u{00f7}' | '\u{2215}' => Token::Slash,
                '^' => Token::Caret,
                '_' => Token::Underscore,
                '(' => Token::LParen,
                ')' => Token::RParen,
                '[' => Token::LBracket,
                ']' => Token::RBracket,
                '{' => Token::LBrace,
                '}' => Token::RBrace,
                '|' => Token::Pipe,
                '\u{2016}' | '\u{2225}' => Token::DoublePipe,
                '\u{230a}' => Token::LFloor,
                '\u{230b}' => Token::RFloor,
                '\u{2308}' => Token::LCeil,
                '\u{2309}' => Token::RCeil,
                ',' => Token::Comma,
                ';' => Token::Semicolon,
                ':' => Token::Colon,
                '=' => Token::Rel(RelOp::Eq),
                '<' => Token::Rel(RelOp::Lt),
                '>' => Token::Rel(RelOp::Gt),
                '\u{2260}' => Token::Rel(RelOp::Ne),
                '\u{2264}' => Token::Rel(RelOp::Le),
                '\u{2265}' => Token::Rel(RelOp::Ge),
                '\u{2248}' => Token::Rel(RelOp::Approx),
                '\u{2261}' => Token::Rel(RelOp::Equiv),
                '\u{2192}' | '\u{27f6}' | '\u{21a6}' => Token::Rel(RelOp::To),
                '\u{221d}' => Token::Rel(RelOp::Propto),
                '\u{2208}' => Token::Rel(RelOp::In),
                '\u{2209}' => Token::Rel(RelOp::NotIn),
                '\u{00b1}' => Token::PlusMinus,
                '\u{2213}' => Token::MinusPlus,
                '\u{00b7}' | '\u{22c5}' | '\u{2219}' => Token::Cdot,
                '.' => Token::Cdot,
                '!' => Token::Bang,
                '%' => Token::Percent,
                '\u{00b0}' => Token::Degree,
                '\'' | '\u{2032}' => {
                    let mut n = 1u8;
                    while matches!(self.peek(), Some('\'') | Some('\u{2032}')) {
                        self.bump();
                        n = n.saturating_add(1);
                    }
                    Token::Prime(n)
                }
                '\u{2033}' => Token::Prime(2),
                '\u{2034}' => Token::Prime(3),
                '\u{221a}' => Token::Ident("sqrt".into()),
                '\u{221b}' => Token::Ident("cbrt".into()),
                '\u{222b}' => Token::Ident("integrate".into()),
                '\u{222c}' => Token::Ident("iint".into()),
                '\u{222d}' => Token::Ident("iiint".into()),
                '\u{222e}' => Token::Ident("oint".into()),
                '\u{222f}' => Token::Ident("oiint".into()),
                '\u{2211}' => Token::Ident("sum".into()),
                '\u{220f}' => Token::Ident("product".into()),
                '\u{2202}' => Token::Ident("partial".into()),
                '\u{2146}' | '\u{2145}' => Token::Ident("d".into()),
                '\u{2147}' | '\u{212f}' => Token::Ident("e".into()),
                '\u{2148}' => Token::Ident("i".into()),
                '\u{2207}' => Token::Ident("nabla".into()),
                '\u{221e}' => Token::Ident("infinity".into()),
                '\u{210f}' => Token::Ident("hbar".into()),
                '\u{2113}' => Token::Ident("l".into()),
                '\u{211d}' => Token::Ident("reals".into()),
                '\u{2124}' => Token::Ident("integers".into()),
                '\u{211a}' => Token::Ident("rationals".into()),
                '\u{2102}' => Token::Ident("complexes".into()),
                _ => {
                    if let Some(name) = greek_char(c) {
                        Token::Ident(name.into())
                    } else {
                        Token::Invalid(c)
                    }
                }
            };

            // Track groups opened right after `_`/`^` so their contents keep
            // their literal spelling.
            match token {
                Token::LBrace | Token::LParen => {
                    let after_script =
                        matches!(self.out.last().map(|l| &l.token), Some(Token::Underscore));
                    self.group_depth += 1;
                    if after_script && self.literal_depth.is_none() {
                        self.literal_depth = Some(self.group_depth);
                    }
                }
                Token::RBrace | Token::RParen => {
                    if self.literal_depth == Some(self.group_depth) {
                        self.literal_depth = None;
                    }
                    self.group_depth = self.group_depth.saturating_sub(1);
                }
                _ => {}
            }

            self.push(token, spaced);
        }

        self.out.push(Lexed {
            token: Token::Eof,
            spaced: true,
        });
        self.out
    }

    fn lex_number(&mut self) -> String {
        let mut num = String::new();
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            num.push(self.bump().unwrap());
        }
        // A single decimal point, and only when a digit follows.
        if self.peek() == Some('.') && matches!(self.peek_at(1), Some(d) if d.is_ascii_digit()) {
            num.push(self.bump().unwrap());
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                num.push(self.bump().unwrap());
            }
        } else if self.peek() == Some('.')
            && !matches!(self.peek_at(1), Some('.'))
            && num.is_empty()
        {
            num.push(self.bump().unwrap());
        }
        // Scientific notation `1.5e-3`, but only with digits after the exponent.
        if matches!(self.peek(), Some('e') | Some('E')) {
            let sign_len = usize::from(matches!(self.peek_at(1), Some('+') | Some('-')));
            if matches!(self.peek_at(1 + sign_len), Some(d) if d.is_ascii_digit()) {
                num.push('e');
                self.pos += 1;
                if sign_len == 1 {
                    num.push(self.bump().unwrap());
                }
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    num.push(self.bump().unwrap());
                }
            }
        } else if self.peek() == Some('*') && self.peek_at(1) == Some('^') {
            let sign_len = usize::from(matches!(self.peek_at(2), Some('+') | Some('-')));
            if matches!(self.peek_at(2 + sign_len), Some(d) if d.is_ascii_digit()) {
                num.push('e');
                self.pos += 2;
                if sign_len == 1 {
                    num.push(self.bump().unwrap());
                }
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    num.push(self.bump().unwrap());
                }
            }
        }
        num
    }
}

fn named_character_token(name: &str) -> Option<Token> {
    let lower = name.to_ascii_lowercase();
    let token = match lower.as_str() {
        "integral" => Token::Ident("integrate".into()),
        "differentiald" => Token::Ident("d".into()),
        "partiald" => Token::Ident("partial".into()),
        "del" => Token::Ident("nabla".into()),
        "sum" => Token::Ident("sum".into()),
        "product" => Token::Ident("product".into()),
        "infinity" => Token::Ident("infinity".into()),
        "hbar" => Token::Ident("hbar".into()),
        "exponentiale" => Token::Ident("e".into()),
        "imaginaryi" => Token::Ident("i".into()),
        "degree" => Token::Degree,
        "cross" => Token::Cross,
        "centerdot" | "dot" => Token::Cdot,
        "plusminus" => Token::PlusMinus,
        "minusplus" => Token::MinusPlus,
        "element" => Token::Rel(RelOp::In),
        "notelement" => Token::Rel(RelOp::NotIn),
        "equal" => Token::Rel(RelOp::Eq),
        "notequal" => Token::Rel(RelOp::Ne),
        "lessequal" => Token::Rel(RelOp::Le),
        "greaterequal" => Token::Rel(RelOp::Ge),
        "tildeequal" => Token::Rel(RelOp::Approx),
        "proportional" => Token::Rel(RelOp::Propto),
        "rule" | "rightarrow" => Token::Rel(RelOp::To),
        "leftfloor" => Token::LFloor,
        "rightfloor" => Token::RFloor,
        "leftceiling" => Token::LCeil,
        "rightceiling" => Token::RCeil,
        "doubleverticalbar" => Token::DoublePipe,
        "squareroot" => Token::Ident("sqrt".into()),
        _ => {
            if let Some(capital) = name.strip_prefix("Capital") {
                let canonical = format!("Capital{capital}");
                if symbols::greek(&canonical).is_some() {
                    return Some(Token::Ident(canonical));
                }
            }
            if symbols::greek(&lower).is_some() {
                Token::Ident(lower)
            } else {
                return None;
            }
        }
    };
    Some(token)
}

fn superscript_sign(c: char) -> Option<Token> {
    match c {
        '\u{207a}' => Some(Token::Plus),
        '\u{207b}' => Some(Token::Minus),
        _ => None,
    }
}

fn superscript_digit(c: char) -> Option<char> {
    Some(match c {
        '\u{2070}' => '0',
        '\u{00b9}' => '1',
        '\u{00b2}' => '2',
        '\u{00b3}' => '3',
        '\u{2074}' => '4',
        '\u{2075}' => '5',
        '\u{2076}' => '6',
        '\u{2077}' => '7',
        '\u{2078}' => '8',
        '\u{2079}' => '9',
        _ => return None,
    })
}

fn subscript_digit(c: char) -> Option<char> {
    Some(match c {
        '\u{2080}' => '0',
        '\u{2081}' => '1',
        '\u{2082}' => '2',
        '\u{2083}' => '3',
        '\u{2084}' => '4',
        '\u{2085}' => '5',
        '\u{2086}' => '6',
        '\u{2087}' => '7',
        '\u{2088}' => '8',
        '\u{2089}' => '9',
        _ => return None,
    })
}

fn greek_char(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{03b1}' => "alpha",
        '\u{03b2}' => "beta",
        '\u{03b3}' => "gamma",
        '\u{03b4}' => "delta",
        '\u{03b5}' | '\u{03f5}' => "epsilon",
        '\u{03b6}' => "zeta",
        '\u{03b7}' => "eta",
        '\u{03b8}' | '\u{03d1}' => "theta",
        '\u{03b9}' => "iota",
        '\u{03ba}' => "kappa",
        '\u{03bb}' => "lambda",
        '\u{03bc}' | '\u{00b5}' => "mu",
        '\u{03bd}' => "nu",
        '\u{03be}' => "xi",
        '\u{03c0}' => "pi",
        '\u{03c1}' => "rho",
        '\u{03c3}' => "sigma",
        '\u{03c4}' => "tau",
        '\u{03c5}' => "upsilon",
        '\u{03c6}' | '\u{03d5}' => "phi",
        '\u{03c7}' => "chi",
        '\u{03c8}' => "psi",
        '\u{03c9}' => "omega",
        '\u{0393}' => "Gamma",
        '\u{0394}' => "Delta",
        '\u{0398}' => "Theta",
        '\u{039b}' => "Lambda",
        '\u{039e}' => "Xi",
        '\u{03a0}' => "CapitalPi",
        '\u{03a3}' => "Sigma",
        '\u{03a5}' => "Upsilon",
        '\u{03a6}' => "Phi",
        '\u{03a8}' => "Psi",
        '\u{03a9}' | '\u{2126}' => "Omega",
        _ => return None,
    })
}

/// Break a run-together identifier such as `xlnx` into `x`, `ln`, `x`.
///
/// Words the tables recognise as a unit (`second`, `theta`, `dx`) are kept
/// whole; anything else is segmented greedily by longest known name, falling
/// back to single letters.
pub fn split_ident(word: &str) -> Vec<String> {
    if word.chars().count() <= 1 || symbols::is_known_word(word) {
        return vec![word.to_string()];
    }

    let chars: Vec<char> = word.chars().collect();
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let mut matched = 0;
        // Longest known name starting here, at least two characters long.
        let max = (chars.len() - i).min(12);
        for len in (2..=max).rev() {
            let cand: String = chars[i..i + len].iter().collect();
            if symbols::splittable(&cand) {
                matched = len;
                break;
            }
        }
        if matched > 0 {
            parts.push(chars[i..i + matched].iter().collect());
            i += matched;
        } else {
            parts.push(chars[i].to_string());
            i += 1;
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<Token> {
        tokenize(s).into_iter().map(|l| l.token).collect()
    }

    #[test]
    fn splits_run_together_functions() {
        assert_eq!(split_ident("xlnx"), vec!["x", "ln", "x"]);
        assert_eq!(split_ident("sinx"), vec!["sin", "x"]);
        assert_eq!(split_ident("cospi"), vec!["cos", "pi"]);
        assert_eq!(split_ident("xdx"), vec!["x", "dx"]);
    }

    #[test]
    fn keeps_english_words_intact() {
        assert_eq!(split_ident("second"), vec!["second"]);
        assert_eq!(split_ident("derivative"), vec!["derivative"]);
        assert_eq!(split_ident("integrate"), vec!["integrate"]);
        // `sec` must not be carved out of `second`.
        assert_eq!(split_ident("sector").len(), 4);
    }

    #[test]
    fn subscript_names_are_not_split() {
        assert_eq!(
            toks("F_net"),
            vec![
                Token::Ident("F".into()),
                Token::Underscore,
                Token::Ident("net".into()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn ranges_are_not_decimals() {
        assert_eq!(
            toks("0..5"),
            vec![
                Token::Number("0".into()),
                Token::DotDot,
                Token::Number("5".into()),
                Token::Eof
            ]
        );
        assert_eq!(toks("0.5"), vec![Token::Number("0.5".into()), Token::Eof]);
    }

    #[test]
    fn unicode_operators() {
        assert_eq!(
            toks("\u{222b}x\u{00b2}"),
            vec![
                Token::Ident("integrate".into()),
                Token::Ident("x".into()),
                Token::Caret,
                Token::Number("2".into()),
                Token::Eof
            ]
        );
        assert_eq!(
            toks("x\u{2264}\u{03c0}"),
            vec![
                Token::Ident("x".into()),
                Token::Rel(RelOp::Le),
                Token::Ident("pi".into()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn primes_are_counted() {
        assert_eq!(
            toks("f''"),
            vec![Token::Ident("f".into()), Token::Prime(2), Token::Eof]
        );
    }

    #[test]
    fn scientific_notation() {
        assert_eq!(
            toks("1.5e-3"),
            vec![Token::Number("1.5e-3".into()), Token::Eof]
        );
        // A bare `e` after a number is Euler's number, not an exponent.
        assert_eq!(
            toks("2e"),
            vec![
                Token::Number("2".into()),
                Token::Ident("e".into()),
                Token::Eof
            ]
        );
    }
}

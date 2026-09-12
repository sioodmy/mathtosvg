//! Name tables shared by the lexer, the parser and both backends.

/// Greek letters, mapped from the spelled-out name to (LaTeX macro, glyph).
/// Capitalised spellings such as `Delta` select the uppercase form.
pub fn greek(name: &str) -> Option<(&'static str, &'static str)> {
    let explicit_capital = name
        .strip_prefix("Capital")
        .or_else(|| name.strip_prefix("capital"));
    let lookup = explicit_capital.unwrap_or(name);
    let upper = explicit_capital.is_some()
        || lookup
            .chars()
            .next()
            .map(|c| c.is_uppercase())
            .unwrap_or(false);
    let lower = lookup.to_lowercase();
    let entry = match lower.as_str() {
        "alpha" => ("alpha", "\u{03b1}", "A", "A"),
        "beta" => ("beta", "\u{03b2}", "B", "B"),
        "gamma" => ("gamma", "\u{03b3}", "\\Gamma", "\u{0393}"),
        "delta" => ("delta", "\u{03b4}", "\\Delta", "\u{0394}"),
        "epsilon" => ("epsilon", "\u{03f5}", "E", "E"),
        "varepsilon" => ("varepsilon", "\u{03b5}", "E", "E"),
        "zeta" => ("zeta", "\u{03b6}", "Z", "Z"),
        "eta" => ("eta", "\u{03b7}", "H", "H"),
        "theta" => ("theta", "\u{03b8}", "\\Theta", "\u{0398}"),
        "vartheta" => ("vartheta", "\u{03d1}", "\\Theta", "\u{0398}"),
        "iota" => ("iota", "\u{03b9}", "I", "I"),
        "kappa" => ("kappa", "\u{03ba}", "K", "K"),
        "lambda" => ("lambda", "\u{03bb}", "\\Lambda", "\u{039b}"),
        "mu" => ("mu", "\u{03bc}", "M", "M"),
        "nu" => ("nu", "\u{03bd}", "N", "N"),
        "xi" => ("xi", "\u{03be}", "\\Xi", "\u{039e}"),
        "omicron" => ("omicron", "\u{03bf}", "O", "O"),
        "pi" => ("pi", "\u{03c0}", "\\Pi", "\u{03a0}"),
        "rho" => ("rho", "\u{03c1}", "P", "P"),
        "sigma" => ("sigma", "\u{03c3}", "\\Sigma", "\u{03a3}"),
        "tau" => ("tau", "\u{03c4}", "T", "T"),
        "upsilon" => ("upsilon", "\u{03c5}", "\\Upsilon", "\u{03a5}"),
        "phi" => ("phi", "\u{03d5}", "\\Phi", "\u{03a6}"),
        "varphi" => ("varphi", "\u{03c6}", "\\Phi", "\u{03a6}"),
        "chi" => ("chi", "\u{03c7}", "X", "X"),
        "psi" => ("psi", "\u{03c8}", "\\Psi", "\u{03a8}"),
        "omega" => ("omega", "\u{03c9}", "\\Omega", "\u{03a9}"),
        _ => return None,
    };
    if upper {
        Some((entry.2, entry.3))
    } else {
        // Lowercase names use the `\name` macro form.
        Some((leak_macro(entry.0), entry.1))
    }
}

/// The lowercase Greek macros are a closed set, so a `match` avoids leaking.
fn leak_macro(name: &str) -> &'static str {
    match name {
        "alpha" => "\\alpha",
        "beta" => "\\beta",
        "gamma" => "\\gamma",
        "delta" => "\\delta",
        "epsilon" => "\\epsilon",
        "varepsilon" => "\\varepsilon",
        "zeta" => "\\zeta",
        "eta" => "\\eta",
        "theta" => "\\theta",
        "vartheta" => "\\vartheta",
        "iota" => "\\iota",
        "kappa" => "\\kappa",
        "lambda" => "\\lambda",
        "mu" => "\\mu",
        "nu" => "\\nu",
        "xi" => "\\xi",
        "omicron" => "o",
        "pi" => "\\pi",
        "rho" => "\\rho",
        "sigma" => "\\sigma",
        "tau" => "\\tau",
        "upsilon" => "\\upsilon",
        "phi" => "\\phi",
        "varphi" => "\\varphi",
        "chi" => "\\chi",
        "psi" => "\\psi",
        "omega" => "\\omega",
        _ => "",
    }
}

/// Named constants that render as a special symbol rather than a plain letter.
pub fn constant(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match name.to_lowercase().as_str() {
        "pi" => ("\\pi", "\u{03c0}"),
        "e" => ("\\mathrm{e}", "e"),
        "i" => ("\\mathrm{i}", "i"),
        "infinity" | "infty" | "inf" | "oo" => ("\\infty", "\u{221e}"),
        "hbar" => ("\\hbar", "\u{210f}"),
        "eulergamma" => ("\\gamma", "\u{03b3}"),
        "reals" => ("\\mathbb{R}", "\u{211d}"),
        "integers" => ("\\mathbb{Z}", "\u{2124}"),
        "rationals" => ("\\mathbb{Q}", "\u{211a}"),
        "complexes" => ("\\mathbb{C}", "\u{2102}"),
        "nabla" | "del" => ("\\nabla", "\u{2207}"),
        "partial" => ("\\partial", "\u{2202}"),
        "degree" | "degrees" => ("^\\circ", "\u{00b0}"),
        "emptyset" => ("\\emptyset", "\u{2205}"),
        _ => return None,
    })
}

/// Trigonometric, hyperbolic, logarithmic and other functions that render with
/// an upright name. The boolean is `true` when LaTeX defines a macro for it and
/// `false` when it needs `\operatorname`.
pub fn function_name(name: &str) -> Option<(&'static str, bool)> {
    Some(match name.to_lowercase().as_str() {
        "sin" => ("sin", true),
        "cos" => ("cos", true),
        "tan" => ("tan", true),
        "cot" => ("cot", true),
        "sec" => ("sec", true),
        "csc" => ("csc", true),
        "cosec" => ("csc", true),
        "arcsin" | "asin" => ("arcsin", true),
        "arccos" | "acos" => ("arccos", true),
        "arctan" | "atan" => ("arctan", true),
        "arccot" | "acot" => ("arccot", false),
        "arcsec" | "asec" => ("arcsec", false),
        "arccsc" | "acsc" => ("arccsc", false),
        "sinh" => ("sinh", true),
        "cosh" => ("cosh", true),
        "tanh" => ("tanh", true),
        "coth" => ("coth", true),
        "sech" => ("sech", false),
        "csch" => ("csch", false),
        "arcsinh" | "asinh" | "arsinh" => ("arcsinh", false),
        "arccosh" | "acosh" | "arcosh" => ("arccosh", false),
        "arctanh" | "atanh" | "artanh" => ("arctanh", false),
        "arccoth" | "acoth" => ("arccoth", false),
        "arcsech" | "asech" => ("arcsech", false),
        "arccsch" | "acsch" => ("arccsch", false),
        "ln" => ("ln", true),
        "log" => ("log", true),
        "lg" => ("lg", true),
        "exp" => ("exp", true),
        "min" => ("min", true),
        "max" => ("max", true),
        "gcd" => ("gcd", true),
        "lcm" => ("lcm", false),
        "mod" => ("mod", false),
        "sgn" | "sign" | "signum" => ("sgn", false),
        "erf" => ("erf", false),
        "erfc" => ("erfc", false),
        "gamma" => ("\\Gamma", true),
        "beta" => ("\\Beta", true),
        "zeta" => ("\\zeta", true),
        "li" => ("li", false),
        "ei" => ("Ei", false),
        "si" => ("Si", false),
        "ci" => ("Ci", false),
        "re" => ("Re", true),
        "im" => ("Im", true),
        "arg" => ("arg", true),
        "conj" => ("conj", false),
        "tr" | "trace" => ("tr", false),
        "rank" => ("rank", false),
        "sup" => ("sup", true),
        "heaviside" => ("\\theta", true),
        "step" => ("\\theta", true),
        "dirac" | "delta" => ("\\delta", true),
        "curl" => ("curl", false),
        _ => return None,
    })
}

/// True when `name` is a function whose argument may follow without brackets,
/// e.g. `sin x`. `gamma`/`delta`/`beta`/`zeta` are excluded because they are far
/// more often used as Greek variables.
pub fn is_prefix_function(name: &str) -> bool {
    let lower = name.to_lowercase();
    if matches!(
        lower.as_str(),
        "gamma" | "beta" | "zeta" | "delta" | "heaviside" | "step" | "dirac" | "mod" | "curl"
    ) {
        return false;
    }
    function_name(&lower).is_some()
        || matches!(
            lower.as_str(),
            "sqrt" | "cbrt" | "abs" | "floor" | "ceil" | "ceiling" | "round" | "norm"
        )
}

/// English filler and keyword words the lexer must keep intact rather than
/// splitting into juxtaposed symbols.
pub const KEYWORDS: &[&str] = &[
    // structural keywords
    "from",
    "to",
    "as",
    "of",
    "at",
    "for",
    "in",
    "notin",
    "and",
    "or",
    "the",
    "is",
    "be",
    "with",
    "respect",
    "wrt",
    "where",
    "otherwise",
    "else",
    "approaches",
    "approach",
    "approaching",
    "tends",
    "tending",
    "toward",
    "towards",
    "goes",
    "over",
    "divided",
    "by",
    "times",
    "plus",
    "minus",
    "dot",
    "cross",
    "left",
    "right",
    "above",
    "below",
    "side",
    "sided",
    "value",
    "values",
    "order",
    // operators spelled out
    "limit",
    "lim",
    "sum",
    "summation",
    "series",
    "product",
    "prod",
    "integrate",
    "integral",
    "int",
    "iint",
    "iiint",
    "oint",
    "oiint",
    "double",
    "triple",
    "contour",
    "surface",
    "derivative",
    "derivatives",
    "differentiate",
    "diff",
    "partial",
    "nabla",
    "del",
    "gradient",
    "grad",
    "divergence",
    "div",
    "curl",
    "laplacian",
    "determinant",
    "det",
    "matrix",
    "piecewise",
    "cases",
    "vector",
    "matrixform",
    "subscript",
    "superscript",
    "subsuperscript",
    "overvector",
    "overhat",
    "overbar",
    "overdot",
    "element",
    "vec",
    "hat",
    "unit",
    "bar",
    "conjugate",
    "ddot",
    "tilde",
    "norm",
    "magnitude",
    "abs",
    "absolute",
    "binomial",
    "choose",
    "factorial",
    "sqrt",
    "cbrt",
    "root",
    "surd",
    "square",
    "cube",
    "squared",
    "cubed",
    "inverse",
    "floor",
    "ceiling",
    "ceil",
    "round",
    "degrees",
    "degree",
    "radians",
    "percent",
    "evaluate",
    "compute",
    "find",
    "calculate",
    "what",
    "nth",
    // ordinals used for higher derivatives
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "ninth",
    "tenth",
];

/// Ordinal word to number, for `second derivative of ...`.
pub fn ordinal(word: &str) -> Option<u32> {
    Some(match word.to_lowercase().as_str() {
        "first" => 1,
        "second" => 2,
        "third" => 3,
        "fourth" => 4,
        "fifth" => 5,
        "sixth" => 6,
        "seventh" => 7,
        "eighth" => 8,
        "ninth" => 9,
        "tenth" => 10,
        _ => return None,
    })
}

/// Words that must never be absorbed as an implicit multiplication factor.
pub fn is_stop_word(word: &str) -> bool {
    matches!(
        word.to_lowercase().as_str(),
        "from"
            | "to"
            | "as"
            | "of"
            | "at"
            | "for"
            | "and"
            | "or"
            | "the"
            | "is"
            | "be"
            | "with"
            | "respect"
            | "wrt"
            | "where"
            | "otherwise"
            | "else"
            | "approaches"
            | "approach"
            | "approaching"
            | "tends"
            | "tending"
            | "toward"
            | "towards"
            | "goes"
            | "over"
            | "divided"
            | "by"
            | "times"
            | "plus"
            | "minus"
            | "dot"
            | "cross"
            | "squared"
            | "cubed"
            | "degrees"
            | "degree"
            | "radians"
            | "percent"
            | "factorial"
            | "inverse"
            | "choose"
            | "side"
            | "sided"
            | "order"
    )
}

/// Words that carry no mathematical content and may simply be skipped.
pub fn is_filler(word: &str) -> bool {
    matches!(
        word.to_lowercase().as_str(),
        "the"
            | "is"
            | "be"
            | "of"
            | "value"
            | "values"
            | "compute"
            | "find"
            | "calculate"
            | "evaluate"
            | "what"
            | "for"
            | "a"
            | "an"
            | "please"
    )
}

/// Single-letter differentials and the common spelled-out ones.
pub const DIFFERENTIALS: &[&str] = &[
    "dx", "dy", "dz", "dt", "dr", "ds", "du", "dv", "dw", "dp", "dq", "dm", "dn", "dA", "dV",
    "dtheta", "dphi", "dl", "da",
];

/// Unambiguous spelled-out and multi-letter SI units. Single-letter symbols
/// such as `m`, `s`, and `T` remain variables because their meaning depends on
/// context; users can spell those units out when upright text is required.
pub const UNITS: &[&str] = &[
    "kg", "mm", "cm", "km", "nm", "um", "ms", "ns", "mol", "rad", "deg", "khz", "mhz", "ghz", "kn",
    "kj", "mj", "kw", "mw", "kpa", "mpa", "ev", "kev", "mev", "gev", "meter", "meters", "metre",
    "metres", "second", "seconds", "ampere", "amperes", "amp", "amps", "kelvin", "kelvins", "mole",
    "moles", "candela", "candelas", "hertz", "hz", "newton", "newtons", "joule", "joules", "watt",
    "watts", "pascal", "pascals", "coulomb", "coulombs", "volt", "volts", "tesla", "teslas",
    "weber", "webers", "ohm", "ohms", "radian", "radians",
];

pub fn is_unit(word: &str) -> bool {
    UNITS.iter().any(|unit| unit.eq_ignore_ascii_case(word))
}

/// Names the lexer is allowed to split a run-together identifier into.
pub fn splittable(word: &str) -> bool {
    let lower = word.to_lowercase();
    function_name(&lower).is_some()
        || greek(&lower).is_some()
        || constant(&lower).is_some()
        || DIFFERENTIALS.iter().any(|d| d.eq_ignore_ascii_case(word))
        || matches!(
            lower.as_str(),
            "sqrt" | "cbrt" | "abs" | "exp" | "hbar" | "int" | "sum" | "lim" | "det"
        )
}

/// Every word the lexer recognises as a unit.
pub fn is_known_word(word: &str) -> bool {
    let lower = word.to_lowercase();
    splittable(word)
        || KEYWORDS.contains(&lower.as_str())
        || DIFFERENTIALS.iter().any(|d| d.eq_ignore_ascii_case(word))
        || is_unit(word)
}

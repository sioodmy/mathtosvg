//! Expression tree produced by the parser and consumed by the LaTeX and SVG backends.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelOp {
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Approx,
    Equiv,
    /// `->` as in `x->0`; also used for `\to`.
    To,
    Propto,
    In,
    NotIn,
}

impl RelOp {
    pub fn latex(self) -> &'static str {
        match self {
            RelOp::Eq => "=",
            RelOp::Ne => "\\neq",
            RelOp::Lt => "<",
            RelOp::Gt => ">",
            RelOp::Le => "\\leq",
            RelOp::Ge => "\\geq",
            RelOp::Approx => "\\approx",
            RelOp::Equiv => "\\equiv",
            RelOp::To => "\\to",
            RelOp::Propto => "\\propto",
            RelOp::In => "\\in",
            RelOp::NotIn => "\\notin",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            RelOp::Eq => "=",
            RelOp::Ne => "\u{2260}",
            RelOp::Lt => "<",
            RelOp::Gt => ">",
            RelOp::Le => "\u{2264}",
            RelOp::Ge => "\u{2265}",
            RelOp::Approx => "\u{2248}",
            RelOp::Equiv => "\u{2261}",
            RelOp::To => "\u{2192}",
            RelOp::Propto => "\u{221d}",
            RelOp::In => "\u{2208}",
            RelOp::NotIn => "\u{2209}",
        }
    }
}

/// Which integral sign to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegralKind {
    Single,
    Double,
    Triple,
    Contour,
    Surface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitDir {
    Both,
    /// `x -> a^-`, approach from below.
    Below,
    /// `x -> a^+`, approach from above.
    Above,
}

/// Delimiter pairs used both for user grouping and for fixed-meaning fences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fence {
    Paren,
    Bracket,
    Brace,
    /// `|x|`
    Abs,
    /// `||v||`
    Norm,
    Floor,
    Ceil,
    /// `<a, b>` inner product / bra-ket style
    Angle,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accent {
    Vec,
    Hat,
    Bar,
    Dot,
    DDot,
    Tilde,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BigOp {
    Sum,
    Product,
}

/// Vector-calculus operators built on `∇`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelOp {
    Grad,
    Div,
    Curl,
    Laplacian,
}

pub type B = Box<Expr>;

/// One integration variable and its optional limits.
///
/// A vector is used on [`Expr::Integral`] so iterated integrals can retain the
/// bounds for every variable instead of applying one pair of bounds to all
/// differential factors.
#[derive(Debug, Clone, PartialEq)]
pub struct IntegralVar {
    pub var: Expr,
    pub lower: Option<B>,
    pub upper: Option<B>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(String),
    /// A symbol: `x`, `pi`, `theta`, `hbar`, `infinity`.
    Var(String),
    /// Upright text, used for multi-letter labels such as `F_{net}`.
    Text(String),
    /// A differential such as `dx`; the payload is the variable.
    Differential(B),

    Add(B, B),
    Sub(B, B),
    /// Implicit (invisible) multiplication: `2x`.
    Mul(B, B),
    /// Explicit multiplication drawn as `\cdot`, also used for dot products.
    Times(B, B),
    /// Cross product, drawn as `\times`.
    Cross(B, B),
    Div(B, B),
    Pow(B, B),
    Neg(B),
    Pos(B),
    /// `a ± b`, or `±a` when the left side is `None`.
    PlusMinus(Option<B>, B),
    /// `a ∓ b`, or `∓a`.
    MinusPlus(Option<B>, B),

    Rel(B, RelOp, B),
    /// Several independent expressions, e.g. `d/dx x^2, d/dy y^2`.
    Seq(Vec<Expr>),

    Subscript(B, B),
    Factorial(B),
    Percent(B),
    /// `30 degrees`
    Degree(B),

    /// Delimited group. `Fence::Paren` with one element is plain grouping.
    Fenced(Fence, Vec<Expr>),

    /// A named function or decorated symbol: `sin^2(x)`, `log_2 8`, `f''(x)`, `y'`.
    Func {
        name: String,
        args: Vec<Expr>,
        sub: Option<B>,
        power: Option<B>,
        primes: u8,
    },

    Sqrt(B),
    /// `Root(index, radicand)`
    Root(B, B),
    /// `\binom{n}{k}`
    Binomial(B, B),
    Accent(Accent, B),

    Matrix {
        rows: Vec<Vec<Expr>>,
        fence: Fence,
    },
    /// Piecewise definition: (value, condition). A `None` condition is the
    /// `otherwise` branch.
    Cases(Vec<(Expr, Option<Expr>)>),

    Limit {
        var: B,
        target: B,
        dir: LimitDir,
        body: B,
    },

    /// `d^n/dx^n body`. `body` is `None` for the bare operator, e.g. `d/dx`.
    /// `vars` holds the denominator factors as (variable, order) pairs so mixed
    /// partials such as `∂²f/∂x∂y` survive.
    Derivative {
        order: B,
        vars: Vec<(Expr, Expr)>,
        body: Option<B>,
        partial: bool,
    },

    /// `n` prime marks on a non-symbol base, e.g. `(x^2)'`.
    Primed(B, u8),

    Integral {
        kind: IntegralKind,
        vars: Vec<IntegralVar>,
        body: B,
    },

    BigOp {
        op: BigOp,
        var: Option<B>,
        lower: Option<B>,
        upper: Option<B>,
        body: B,
    },

    Del {
        op: DelOp,
        body: B,
        /// Coordinate variables supplied by forms such as `Grad[f,{x,y}]`.
        vars: Vec<Expr>,
    },

    /// `\left[ body \right]_{lower}^{upper}` — evaluation bar used by the FTC.
    Eval {
        body: B,
        lower: Option<B>,
        upper: Option<B>,
    },
}

impl Expr {
    pub fn func(name: impl Into<String>, args: Vec<Expr>) -> Expr {
        Expr::Func {
            name: name.into(),
            args,
            sub: None,
            power: None,
            primes: 0,
        }
    }

    pub fn var(name: impl Into<String>) -> Expr {
        Expr::Var(name.into())
    }

    pub fn num(n: impl Into<String>) -> Expr {
        Expr::Number(n.into())
    }

    /// True for nodes that never need parentheses when used as an operand.
    pub fn is_atomic(&self) -> bool {
        matches!(
            self,
            Expr::Number(_)
                | Expr::Var(_)
                | Expr::Text(_)
                | Expr::Fenced(..)
                | Expr::Func { .. }
                | Expr::Sqrt(_)
                | Expr::Root(..)
                | Expr::Matrix { .. }
                | Expr::Binomial(..)
                | Expr::Factorial(_)
                | Expr::Subscript(..)
                | Expr::Accent(..)
                | Expr::Cases(_)
                | Expr::Differential(_)
                | Expr::Primed(..)
        )
    }

    /// Walk the tree looking for the most plausible variable of integration or
    /// differentiation, preferring the conventional ones.
    pub fn infer_var(&self) -> Expr {
        let mut found = Vec::new();
        collect_vars(self, &mut found);
        for pref in ["x", "y", "z", "t", "u", "s", "r", "theta"] {
            if found.iter().any(|v| v == pref) {
                return Expr::var(pref);
            }
        }
        match found.first() {
            Some(v) => Expr::var(v.clone()),
            None => Expr::var("x"),
        }
    }
}

fn collect_vars(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Var(v) => {
            if crate::symbols::constant(v).is_none() {
                out.push(v.clone());
            }
        }
        Expr::Number(_) | Expr::Text(_) => {}
        Expr::Differential(v) => collect_vars(v, out),
        Expr::Add(a, b)
        | Expr::Sub(a, b)
        | Expr::Mul(a, b)
        | Expr::Times(a, b)
        | Expr::Cross(a, b)
        | Expr::Div(a, b)
        | Expr::Pow(a, b)
        | Expr::Binomial(a, b)
        | Expr::Root(a, b)
        | Expr::Subscript(a, b) => {
            collect_vars(a, out);
            collect_vars(b, out);
        }
        Expr::Rel(a, _, b) => {
            collect_vars(a, out);
            collect_vars(b, out);
        }
        Expr::Neg(a)
        | Expr::Pos(a)
        | Expr::Factorial(a)
        | Expr::Percent(a)
        | Expr::Degree(a)
        | Expr::Sqrt(a)
        | Expr::Accent(_, a)
        | Expr::Primed(a, _) => collect_vars(a, out),
        Expr::PlusMinus(a, b) | Expr::MinusPlus(a, b) => {
            if let Some(a) = a {
                collect_vars(a, out);
            }
            collect_vars(b, out);
        }
        Expr::Seq(xs) | Expr::Fenced(_, xs) => xs.iter().for_each(|x| collect_vars(x, out)),
        Expr::Func { args, .. } => args.iter().for_each(|x| collect_vars(x, out)),
        Expr::Matrix { rows, .. } => rows.iter().flatten().for_each(|x| collect_vars(x, out)),
        Expr::Cases(arms) => {
            for (v, c) in arms {
                collect_vars(v, out);
                if let Some(c) = c {
                    collect_vars(c, out);
                }
            }
        }
        Expr::Limit { body, .. } => collect_vars(body, out),
        Expr::Derivative { body, .. } => {
            if let Some(b) = body {
                collect_vars(b, out);
            }
        }
        Expr::Integral { vars, body, .. } => {
            collect_vars(body, out);
            for spec in vars {
                collect_vars(&spec.var, out);
                if let Some(lower) = &spec.lower {
                    collect_vars(lower, out);
                }
                if let Some(upper) = &spec.upper {
                    collect_vars(upper, out);
                }
            }
        }
        Expr::BigOp { body, .. } => collect_vars(body, out),
        Expr::Del { body, vars, .. } => {
            collect_vars(body, out);
            vars.iter().for_each(|var| collect_vars(var, out));
        }
        Expr::Eval { body, .. } => collect_vars(body, out),
    }
}

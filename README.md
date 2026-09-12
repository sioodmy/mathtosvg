# mathtosvg

`mathtosvg` parses a curated hybrid of Wolfram|Alpha-style mathematics and
one-dimensional Wolfram Language input forms, then renders the expression as
standalone SVG. Rendering is dependency-free at runtime: it uses SVG text and
paths rather than invoking TeX or JavaScript.

The crate is a presentation parser. It formats expressions but does not
evaluate integrals, solve equations, convert units, or implement Wolfram's
natural-language knowledge engine.

## Quick start

```rust
use mathtosvg::{parse_and_convert, process_query};

let latex = parse_and_convert("integrate sin x dx from x=0 to pi")?;
let (svg, _) = process_query(
    "lim x/|x| as x->0+",
    None,
    Some("#17233d"),
    None,
)?;
```

`process_query` can also write the SVG by passing a path as its second
argument. Its fourth argument is retained for API compatibility and is not
used.

## Supported notation

Core notation:

- arithmetic, conventional precedence, implicit multiplication, fractions,
  powers, roots, factorials, percentages, degrees, and scientific notation;
- parentheses, brackets, braces, absolute values, norms, floors, ceilings, and
  angle-vector notation;
- equations, inequalities, approximation, proportionality, arrows, `±`, and
  `∓`;
- Greek letters, `pi`/`Pi`, `e`/`E`, `i`/`I`, infinity (`inf`, `infinity`,
  `oo`, or `∞`), `hbar`, subscripts, superscripts, and prime notation;
- trigonometric, inverse trigonometric, hyperbolic, inverse hyperbolic,
  logarithmic, exponential, and common named functions.

Calculus notation:

- natural input such as `derivative of x^4 sin x`, `d/dx x^2`,
  `second derivative of sin(2x)`, and mixed partials such as
  `∂^3 f/∂x^2∂y`;
- limits, including `lim (sin x-x)/x^3 as x->0`, one-sided limits, and tuple
  limits;
- indefinite, definite, improper, double, triple, contour, and surface
  integrals, with a separate bound pair for every integration variable;
- indexed sums, infinite series, products, binomial coefficients, and
  ellipses;
- matrices, determinants, piecewise expressions, and evaluation bars.

Physics and vector notation:

- vectors and accents (`vec`, `hat`, `bar`, `dot`, `ddot`, and `tilde`);
- dot and cross products, magnitudes, and p-norms;
- gradient, divergence, curl, and Laplacian notation, including
  `Grad[f,{x,y}]` and natural forms such as `nabla cross F`;
- scientific notation (`1.5e-3` and Wolfram's `1.5*^-3`) and common
  multi-letter SI unit names.

Common Wolfram Language forms are accepted alongside Wolfram|Alpha shorthand:

```text
Integrate[x^2, {x, 0, 1}]
D[f[x,y], x, y]
Limit[Sin[x]/x, x -> 0]
Sum[1/n^2, {n, 1, Infinity}]
Product[(k+2)/k, {k, 1, 25}]
Piecewise[{{x^2, x<0}, {x, x>=0}}, 0]
Dot[{a,b}, {x,y}]
Cross[{a,b,c}, {x,y,z}]
Series[Exp[x], {x,0,5}]
Subscript[v, 0]
\[Alpha] + \[Beta]
```

## Compatibility target

The parser follows the notation and examples in:

- [Wolfram|Alpha Calculus & Analysis examples](https://www.wolframalpha.com/examples/mathematics/calculus-and-analysis/)
- [Wolfram Language calculus guide](https://reference.wolfram.com/language/guide/Calculus)
- [`Integrate`](https://reference.wolfram.com/language/ref/Integrate),
  [`D`](https://reference.wolfram.com/language/ref/D.html),
  [`Limit`](https://reference.wolfram.com/language/ref/Limit.html),
  [`Sum`](https://reference.wolfram.com/language/ref/Sum), and
  [`Product`](https://reference.wolfram.com/language/ref/Product)
- [Wolfram Language input syntax](https://reference.wolfram.com/language/tutorial/InputSyntax.html)
- [`Piecewise`](https://reference.wolfram.com/language/ref/Piecewise),
  [`Dot`](https://reference.wolfram.com/language/ref/Dot.html), and
  [`Norm`](https://reference.wolfram.com/language/ref/Norm)

This is intentionally a practical presentation hybrid, not a claim of full
Wolfram Language or Wolfram|Alpha compatibility. The strict and shorthand
grammars differ in important ways:

- strict Wolfram Language uses `f[x]` for calls, treats `f(x)` as
  multiplication, and treats `xy` as one symbol; shorthand calls and
  run-together factors such as `sinx` are accepted here;
- strict input uses `==` for equality, while this crate also accepts the
  Wolfram|Alpha-style `=` as a displayed equation;
- strict `x_1` is pattern syntax, `|x|` is not `Abs[x]`, and `1e-3` is not a
  scientific number; this crate accepts all three as familiar textbook
  shorthand;
- bare `E` and `I` are Wolfram constants. Decorated `E` and `I`, such as
  `vec(E)` or `I_0`, are treated as physics symbols;
- strict units use `Quantity[...]`; unit words here are typeset only and are
  not interpreted or converted.

Unknown names immediately followed by square brackets are retained as
function names, and common named characters such as `\[Alpha]`,
`\[Integral]`, and `\[DifferentialD]` are supported. `Series[...]` is rendered
as an unevaluated request; the crate does not calculate its expansion.

Assignments, general rules, patterns, strings, options, notebook box
structures, datasets, plotting commands, and free-form factual queries are
outside this crate's scope.

## Verification

```sh
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo run --example gallery
```

The gallery command writes `target/mathtosvg-gallery.html` and individual SVG
fixtures under `target/mathtosvg-gallery/` for visual review.

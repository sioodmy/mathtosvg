use mathtosvg::{parse_and_convert, process_query};

fn latex(input: &str) -> String {
    parse_and_convert(input).unwrap_or_else(|error| panic!("{input:?}: {error}"))
}

#[test]
fn wolfram_alpha_calculus_examples_parse() {
    let examples = [
        "integrate x^2 sin^3 x dx",
        "integrate sin x dx from x=0 to pi",
        "int sinx/x dx, x=0..infinity",
        "int e^t sin(5t) dt",
        "integrate 1/sqrt(1-u^4)",
        "integrate pi",
        "integrate x dirac(x) dx",
        "int e^-(x^2+y^2) dx dy, x=-oo to oo, y=-oo to oo",
        "derivative of x^4 sin x",
        "second derivative of sin(2x)",
        "d/dx x^2 y^4, d/dy x^2 y^4",
        "partial derivative of x^2 y^4 wrt y",
        "second partial derivative of x^2 y^4 wrt y",
        "lim (sin x-x)/x^3 as x->0",
        "limit (1+1/n)^n as n->infinity",
        "limit sin(x^2 y)/(x^2+y^2) as (x,y)->(0,0)",
        "lim x/|x| as x->0+",
        "sum j^2, j=1 to 100",
        "sum of 9 + 3i, from i=0 to 77",
        "product (k+2)/k, k=1..25",
        "product (1-1/n^4), n=2 to infinity",
    ];
    for example in examples {
        let converted = latex(example);
        assert!(!converted.is_empty(), "{example}");
    }
}

#[test]
fn wolfram_language_input_forms_parse() {
    let examples = [
        "Integrate[x^n, x]",
        "Integrate[x^2, {x, 0, 1}]",
        "Integrate[x y, {x, 0, 1}, {y, 0, 2}]",
        "D[x^n, x]",
        "D[Sin[x] Exp[x], {x, 3}]",
        "D[f[x,y], x, y]",
        "Limit[Sin[x]/x, x->0]",
        "Limit[(1+1/n)^n, n->Infinity]",
        "Sum[i^2, {i, 1, n}]",
        "Sum[1/n^2, {n, 1, Infinity}]",
        "Product[(k+2)/k, {k, 1, 25}]",
        "Sqrt[1-x^2]",
        "Surd[x, 3]",
        "Abs[x-y]",
        "Floor[x]",
        "Ceiling[x]",
        "Log[2, 8]",
        "Binomial[n, k]",
        "Piecewise[{{x^2, x<0}, {x, x>=0}}, 0]",
        "Dot[{a,b}, {x,y}]",
        "Cross[{a,b,c}, {x,y,z}]",
        "Norm[{x,y}, 2]",
        "Grad[x^2 y, {x,y}]",
        "Div[{x^2,y^2}, {x,y}]",
        "Curl[{y,-x,0}, {x,y,z}]",
        "Laplacian[f[x,y], {x,y}]",
        "x ∈ ℝ",
        "Series[Exp[x], {x, 0, 5}]",
        "Subscript[v, 0]",
        "MatrixForm[{{a,b},{c,d}}]",
        "OverVector[v]",
        "OverDot[x, 2]",
        "Element[x, Reals]",
        "electricField[x,y,z]",
        "position'[t]",
    ];
    for example in examples {
        let converted = latex(example);
        assert!(!converted.is_empty(), "{example}");
    }

    let series = latex("Series[Exp[x], {x, 0, 5}]");
    assert!(series.starts_with("\\operatorname{Series}"), "{series}");
    assert!(!series.starts_with("\\sum"), "{series}");

    assert_eq!(latex(r"\[Alpha] + \[Beta]"), "\\alpha + \\beta");
    assert_eq!(
        latex(r"\[Integral] x^2 \[DifferentialD] x"),
        "\\int x^{2}\\,\\mathrm{d}x"
    );
}

#[test]
fn elementary_function_families_parse() {
    let functions = [
        "sin",
        "cos",
        "tan",
        "sec",
        "csc",
        "cot",
        "arcsin",
        "arccos",
        "arctan",
        "sinh",
        "cosh",
        "tanh",
        "sech",
        "csch",
        "coth",
        "arcsinh",
        "arccosh",
        "arctanh",
        "ln",
        "log",
        "exp",
        "min",
        "max",
        "erf",
        "heaviside",
        "dirac",
    ];
    for function in functions {
        let input = format!("{function}(x)");
        let converted = latex(&input);
        assert!(
            converted.contains("\\left(x\\right)"),
            "{input}: {converted}"
        );
    }

    assert!(latex("sin^-1 x").contains("\\sin^{-1}"));
    assert!(latex("sin^2 x + cos^2 x").contains("\\cos^{2}"));
    assert!(latex("log_2 8").contains("\\log_{2}"));
    assert!(latex("Log[2,8]").contains("\\log_{2}"));
    assert!(latex("root(3,x)").contains("\\sqrt[3]"));
    assert!(latex("cube root of x").contains("\\sqrt[3]"));
    assert!(latex("x!/(n-x)!").contains('!'));
}

#[test]
fn calculus_two_notation_retains_bounds_and_variables() {
    let natural = latex("integrate x+y from 0 to 1 dx");
    assert!(natural.contains("\\int_{0}^{1}"), "{natural}");
    assert!(natural.ends_with("\\mathrm{d}x"), "{natural}");
    assert!(latex("integrate pi").ends_with("\\mathrm{d}x"));

    let multiple = latex("iint x y dx dy, x=0..1, y=0..2");
    assert!(
        multiple.contains("\\int_{0}^{2}\\!\\int_{0}^{1}"),
        "{multiple}"
    );
    assert!(
        multiple.ends_with("\\mathrm{d}x\\,\\mathrm{d}y"),
        "{multiple}"
    );

    let mixed = latex("∂^3 f/∂x^2∂y");
    assert!(mixed.contains("\\partial^{3}"), "{mixed}");
    assert!(mixed.contains("\\partial x^{2}\\,\\partial y"), "{mixed}");

    assert_eq!(latex("[x^2]_0^1"), "\\left[x^{2}\\right]_{0}^{1}");
}

#[test]
fn physics_and_vector_notation_parse() {
    let examples = [
        "F_net = m a",
        "v_0 = u + a t",
        "K = 1/2 m v^2",
        "U = 1/2 k x^2",
        "F = q * (E + v cross B)",
        "A cos(omega t + phi)",
        "vec(F) = m vec(a)",
        "hat(r) dot vec(F)",
        "nabla dot F",
        "nabla cross F",
        "nabla^2 phi",
        "grad sin(x^2 y)",
        "div (x^2-y^2, 2xy)",
        "curl [-y/(x^2+y^2), x/(x^2+y^2), z]",
        "surface integral F dot n dA",
        "hbar omega",
        "Delta x Delta p >= hbar/2",
        "1.5e-3 kg meters/second^2",
        "6.67*^-11 newton meters^2/kg^2",
        "<a,b,c> dot <x,y,z>",
    ];
    for example in examples {
        let converted = latex(example);
        assert!(!converted.is_empty(), "{example}");
    }

    assert!(latex("nabla dot F").contains("\\nabla\\!\\cdot"));
    assert!(latex("div (x^2-y^2, 2xy)").starts_with("\\nabla\\!\\cdot"));
    assert!(latex("v cross B").contains("\\times"));
    assert!(latex("surface integral F dot n dA").ends_with("\\mathrm{d}A"));
    assert!(latex("iint F dA").starts_with("\\iint"));
    assert!(latex("6.67*^-11 newton").contains("10^{-11}"));
    assert!(latex("Pi r^2").starts_with("\\pi"));
    assert!(latex("x² + x⁻²").contains("x^{-2}"));
    assert!(latex("150 cm/s^2").contains("\\mathrm{cm}"));
    assert!(latex("absolute value of x").contains("\\left|x\\right|"));
    assert!(latex("ddot(x)").contains("\\ddot{x}"));
}

#[test]
fn every_family_renders_to_finite_svg() {
    let examples = [
        "(x^2+1)/(sqrt(x)+1)",
        "integrate sin x dx from x=0 to pi",
        "D[f[x,y],x,y]",
        "lim x/|x| as x->0-",
        "Sum[1/n^2,{n,1,Infinity}]",
        "Product[k,{k,1,n}]",
        "{{1,2},{3,4}}",
        "Piecewise[{{x^2,x<0},{sqrt(x),x>=0}}]",
        "vec(E) cross vec(B)",
        "1.5e-3 kg meters/second^2",
    ];
    for example in examples {
        let (svg, _) = process_query(example, None, Some("#234"), None)
            .unwrap_or_else(|error| panic!("{example:?}: {error}"));
        assert!(svg.starts_with("<svg"));
        assert!(!svg.contains("NaN"));
        assert!(!svg.contains("inf\""));
        assert!(svg.contains("viewBox=\"0 0 "));
    }
}

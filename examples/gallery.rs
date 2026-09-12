use std::{env, fs, path::Path};

use anyhow::Result;
use mathtosvg::process_query;

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn main() -> Result<()> {
    let output = env::args()
        .nth(1)
        .unwrap_or_else(|| "target/mathtosvg-gallery.html".into());
    let examples = [
        ("Algebra", "(x^2+1)/(sqrt(x)+1)"),
        ("Trig", "sin^2 x + cos^2 x = 1"),
        ("One-sided limit", "lim x/|x| as x->0+"),
        ("Derivative", "d^2/dx^2 e^(-x^2)"),
        ("Mixed partial", "∂^3 f/∂x^2∂y"),
        ("Definite integral", "integrate sin x dx from x=0 to pi"),
        (
            "Double integral",
            "iint e^-(x^2+y^2) dx dy, x=-oo..oo, y=-oo..oo",
        ),
        ("Series", "sum (-1)^n x^(2n+1)/(2n+1)!, n=0..infinity"),
        ("Product", "Product[(k+2)/k, {k, 1, 25}]"),
        ("FTC evaluation", "[x^3/3]_0^1"),
        ("Piecewise", "Piecewise[{{x^2,x<0},{sqrt(x),x>=0}}]"),
        ("Matrix", "det {{2,-1},{1,3}}"),
        ("Vectors", "vec(F) = q * (vec(E) + vec(v) cross vec(B))"),
        ("Vector calculus", "nabla cross F = partial B/partial t"),
        ("Physics", "E_k = 1/2 m v^2 + hbar omega"),
        ("Scientific units", "6.67*^-11 newton meters^2/kg^2"),
    ];

    let assets = Path::new(&output).with_extension("");
    fs::create_dir_all(&assets)?;
    let mut cards = String::new();
    for (index, (label, expression)) in examples.into_iter().enumerate() {
        let (svg, _) = process_query(expression, None, Some("#17233d"), None)?;
        fs::write(assets.join(format!("{index:02}.svg")), &svg)?;
        cards.push_str(&format!(
            "<article><h2>{}</h2><code>{}</code><div class=\"preview\">{svg}</div></article>",
            escape_html(label),
            escape_html(expression),
        ));
    }

    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <title>mathtosvg calculus gallery</title><style>\
         :root{{font-family:system-ui,sans-serif;color:#17233d;background:#edf1f8}}\
         body{{max-width:1100px;margin:0 auto;padding:32px}}\
         h1{{margin:0 0 24px}}main{{display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:18px}}\
         article{{background:white;border:1px solid #d7deeb;border-radius:12px;padding:18px;box-shadow:0 2px 8px #1e31520d}}\
         h2{{font-size:14px;margin:0 0 6px;color:#53627b}}code{{font-size:12px;overflow-wrap:anywhere}}\
         .preview{{min-height:110px;display:flex;align-items:center;overflow:auto;margin-top:14px;padding:10px;background:#fafbfe;border-radius:8px}}\
         svg{{max-width:100%;height:auto;min-width:120px}}</style></head>\
         <body><h1>mathtosvg calculus and physics gallery</h1><main>{cards}</main></body></html>"
    );

    if let Some(parent) = Path::new(&output).parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&output, html)?;
    println!("{output}");
    Ok(())
}

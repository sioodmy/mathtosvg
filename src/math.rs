//! Dependency-free SVG layout backend.
//!
//! The renderer uses ordinary SVG text plus a small set of compositional
//! layout primitives. It therefore works without a TeX installation, a browser
//! runtime, or bundled font files. A MathML-capable font is preferred when one
//! is installed, with broadly available serif fonts as fallbacks.

use std::fs;

use anyhow::Result;

use crate::ast::{Accent, BigOp, DelOp, Expr, Fence, IntegralKind, IntegralVar, LimitDir};
use crate::{parser, symbols};

const BASE_SIZE: f64 = 48.0;
const SCRIPT_SCALE: f64 = 0.68;
const THIN_SPACE: f64 = 3.0;
const NORMAL_SPACE: f64 = 7.0;

#[derive(Clone, Debug)]
struct Layout {
    svg: String,
    width: f64,
    height: f64,
    baseline: f64,
}

impl Layout {
    fn empty() -> Self {
        Self {
            svg: String::new(),
            width: 0.0,
            height: 0.0,
            baseline: 0.0,
        }
    }

    fn text(text: &str, font_size: f64, italic: bool) -> Self {
        let width = measured_text_width(text, font_size);
        let height = font_size * 1.16;
        let baseline = font_size * 0.86;
        let style = if italic { " font-style=\"italic\"" } else { "" };
        let svg = format!(
            "<text x=\"0\" y=\"{baseline:.2}\" font-family=\"STIX Two Math, Cambria Math, \
             DejaVu Serif, serif\" font-size=\"{font_size:.2}\"{style} \
             fill=\"currentColor\">{}</text>",
            escape_xml_text(text)
        );
        Self {
            svg,
            width,
            height,
            baseline,
        }
    }

    fn shifted(self, x: f64, y: f64) -> String {
        format!("<g transform=\"translate({x:.2} {y:.2})\">{}</g>", self.svg)
    }
}

fn measured_text_width(text: &str, font_size: f64) -> f64 {
    let ems = text
        .chars()
        .map(|character| match character {
            'i' | 'j' | 'l' | 'I' | '1' | '\'' | '′' | '″' => 0.3,
            'f' | 't' | 'r' | '(' | ')' | '[' | ']' | ',' | '.' | ':' => 0.4,
            'm' | 'w' | 'M' | 'W' | '∑' | '∏' | '∫' | '∮' | '∬' | '∭' => 0.8,
            ' ' => 0.3,
            _ => 0.58,
        })
        .sum::<f64>();
    (ems * font_size).max(font_size * 0.12)
}

fn escape_xml_text(value: &str) -> String {
    value
        .chars()
        .filter(|character| matches!(character, '\t' | '\n' | '\r') || *character >= '\u{20}')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_xml_attribute(value: &str) -> String {
    escape_xml_text(value)
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn hbox(items: Vec<Layout>, gap: f64) -> Layout {
    if items.is_empty() {
        return Layout::empty();
    }
    let baseline = items.iter().map(|item| item.baseline).fold(0.0, f64::max);
    let descent = items
        .iter()
        .map(|item| item.height - item.baseline)
        .fold(0.0, f64::max);
    let mut x = 0.0;
    let mut svg = String::new();
    let count = items.len();
    for (index, item) in items.into_iter().enumerate() {
        let y = baseline - item.baseline;
        svg.push_str(&item.clone().shifted(x, y));
        x += item.width;
        if index + 1 < count {
            x += gap;
        }
    }
    Layout {
        svg,
        width: x,
        height: baseline + descent,
        baseline,
    }
}

fn join_with_separator(items: Vec<Layout>, separator: Layout, gap: f64) -> Layout {
    let mut output = Vec::new();
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            output.push(separator.clone());
        }
        output.push(item);
    }
    hbox(output, gap)
}

fn fraction(numerator: Layout, denominator: Layout, font_size: f64) -> Layout {
    let side_padding = (font_size * 0.12).max(3.0);
    let line_gap = (font_size * 0.08).max(2.0);
    let rule = (font_size * 0.045).max(1.2);
    let width = numerator.width.max(denominator.width) + side_padding * 2.0;
    let numerator_x = (width - numerator.width) / 2.0;
    let denominator_x = (width - denominator.width) / 2.0;
    let line_y = numerator.height + line_gap;
    let denominator_y = line_y + line_gap + rule;
    let height = denominator_y + denominator.height;
    // Fractions align surrounding symbols on the mathematical axis just
    // below the rule, not on the denominator's text baseline.
    let baseline = line_y + rule / 2.0 + font_size * 0.27;
    let svg = format!(
        "{}<line x1=\"0\" y1=\"{line_y:.2}\" x2=\"{width:.2}\" \
         y2=\"{line_y:.2}\" stroke=\"currentColor\" stroke-width=\"{rule:.2}\"/>\
         {}",
        numerator.shifted(numerator_x, 0.0),
        denominator.shifted(denominator_x, denominator_y)
    );
    Layout {
        svg,
        width,
        height,
        baseline,
    }
}

fn vertical_stack(top: Layout, bottom: Layout, gap: f64) -> Layout {
    let width = top.width.max(bottom.width);
    let bottom_y = top.height + gap;
    let height = bottom_y + bottom.height;
    let svg = format!(
        "{}{}",
        top.clone().shifted((width - top.width) / 2.0, 0.0),
        bottom
            .clone()
            .shifted((width - bottom.width) / 2.0, bottom_y)
    );
    Layout {
        svg,
        width,
        height,
        baseline: height / 2.0 + gap,
    }
}

fn scripted(
    base: Layout,
    subscript: Option<Layout>,
    superscript: Option<Layout>,
    font_size: f64,
) -> Layout {
    if subscript.is_none() && superscript.is_none() {
        return base;
    }
    let superscript_lift = superscript
        .as_ref()
        .map(|script| script.height * 0.72)
        .unwrap_or(0.0);
    let base_y = superscript_lift;
    let baseline = base_y + base.baseline;
    let script_x = base.width + font_size * 0.025;
    let mut width = base.width;
    let mut height = base_y + base.height;
    let mut svg = base.clone().shifted(0.0, base_y);

    if let Some(superscript) = superscript {
        let y = (baseline - base.baseline - superscript.height * 0.7).max(0.0);
        width = width.max(script_x + superscript.width);
        height = height.max(y + superscript.height);
        svg.push_str(&superscript.shifted(script_x, y));
    }
    if let Some(subscript) = subscript {
        let y = baseline + font_size * 0.12;
        width = width.max(script_x + subscript.width);
        height = height.max(y + subscript.height);
        svg.push_str(&subscript.shifted(script_x, y));
    }

    Layout {
        svg,
        width,
        height,
        baseline,
    }
}

fn vertical_operator_with_limits(
    symbol: Layout,
    lower: Option<Layout>,
    upper: Option<Layout>,
    font_size: f64,
) -> Layout {
    if lower.is_none() && upper.is_none() {
        return symbol;
    }
    let upper_height = upper
        .as_ref()
        .map(|layout| layout.height + font_size * 0.05)
        .unwrap_or(0.0);
    let symbol_y = upper_height;
    let lower_y = symbol_y + symbol.height + font_size * 0.02;
    let width = symbol
        .width
        .max(lower.as_ref().map(|layout| layout.width).unwrap_or(0.0))
        .max(upper.as_ref().map(|layout| layout.width).unwrap_or(0.0));
    let mut svg = symbol
        .clone()
        .shifted((width - symbol.width) / 2.0, symbol_y);
    let mut height = symbol_y + symbol.height;
    if let Some(upper) = upper {
        svg.push_str(&upper.clone().shifted((width - upper.width) / 2.0, 0.0));
    }
    if let Some(lower) = lower {
        svg.push_str(&lower.clone().shifted((width - lower.width) / 2.0, lower_y));
        height = lower_y + lower.height;
    }
    Layout {
        svg,
        width,
        height,
        baseline: symbol_y + symbol.baseline,
    }
}

fn delimiter(glyph: &str, target: &Layout, font_size: f64) -> Layout {
    if matches!(glyph, "|" | "‖") {
        let count = if glyph == "‖" { 2 } else { 1 };
        let gap = font_size * 0.07;
        let width = count as f64 * font_size * 0.055 + (count - 1) as f64 * gap;
        let top = -font_size * 0.03;
        let bottom = target.height + font_size * 0.06;
        let mut svg = String::new();
        for index in 0..count {
            let x = font_size * 0.025 + index as f64 * (font_size * 0.055 + gap);
            svg.push_str(&format!(
                "<line x1=\"{x:.2}\" y1=\"{top:.2}\" x2=\"{x:.2}\" \
                 y2=\"{bottom:.2}\" stroke=\"currentColor\" \
                 stroke-width=\"{:.2}\"/>",
                (font_size * 0.035).max(1.0)
            ));
        }
        return Layout {
            svg,
            width,
            height: bottom,
            baseline: target.baseline,
        };
    }

    let natural = Layout::text(glyph, font_size, false);
    let target_height = (target.height + font_size * 0.12).max(natural.height);
    let scale_y = target_height / natural.height;
    let scale_x = if scale_y > 1.4 {
        1.0 + (scale_y - 1.4) * 0.08
    } else {
        1.0
    };
    Layout {
        svg: format!(
            "<g transform=\"scale({scale_x:.3} {scale_y:.3})\">{}</g>",
            natural.svg
        ),
        width: natural.width * scale_x,
        height: natural.height * scale_y,
        baseline: target.baseline + (target_height - target.height) / 2.0,
    }
}

fn fenced(inner: Layout, fence: Fence, font_size: f64) -> Layout {
    if fence == Fence::None {
        return inner;
    }
    let (left, right) = match fence {
        Fence::Paren => ("(", ")"),
        Fence::Bracket => ("[", "]"),
        Fence::Brace => ("{", "}"),
        Fence::Abs => ("|", "|"),
        Fence::Norm => ("‖", "‖"),
        Fence::Floor => ("⌊", "⌋"),
        Fence::Ceil => ("⌈", "⌉"),
        Fence::Angle => ("⟨", "⟩"),
        Fence::None => unreachable!(),
    };
    hbox(
        vec![
            delimiter(left, &inner, font_size),
            inner.clone(),
            delimiter(right, &inner, font_size),
        ],
        font_size * 0.04,
    )
}

fn radical(index: Option<Layout>, radicand: Layout, font_size: f64) -> Layout {
    let sign = Layout::text("√", font_size * 1.08, false);
    let target_height = (radicand.height + font_size * 0.12).max(sign.height);
    let scale_y = target_height / sign.height;
    let scaled_sign = Layout {
        svg: format!("<g transform=\"scale(1 {scale_y:.3})\">{}</g>", sign.svg),
        width: sign.width,
        height: sign.height * scale_y,
        baseline: radicand.baseline + (target_height - radicand.height) / 2.0,
    };
    let index_width = index
        .as_ref()
        .map(|layout| layout.width * 0.62)
        .unwrap_or(0.0);
    let sign_x = index_width;
    let radicand_x = sign_x + scaled_sign.width * 0.78;
    let radicand_y = (target_height - radicand.height) / 2.0 + font_size * 0.04;
    let width = radicand_x + radicand.width + font_size * 0.08;
    let overbar_y = radicand_y;
    let mut svg = scaled_sign.clone().shifted(sign_x, 0.0);
    svg.push_str(&radicand.clone().shifted(radicand_x, radicand_y));
    svg.push_str(&format!(
        "<line x1=\"{:.2}\" y1=\"{overbar_y:.2}\" x2=\"{width:.2}\" \
         y2=\"{overbar_y:.2}\" stroke=\"currentColor\" stroke-width=\"{:.2}\"/>",
        radicand_x - font_size * 0.03,
        (font_size * 0.035).max(1.0)
    ));
    if let Some(index) = index {
        svg.push_str(&index.shifted(0.0, target_height * 0.08));
    }
    Layout {
        svg,
        width,
        height: target_height + font_size * 0.04,
        baseline: radicand_y + radicand.baseline,
    }
}

fn matrix_layout(rows: &[Vec<Expr>], fence: Fence, font_size: f64) -> Layout {
    if rows.is_empty() {
        return fenced(Layout::empty(), fence, font_size);
    }
    let rendered: Vec<Vec<Layout>> = rows
        .iter()
        .map(|row| row.iter().map(|cell| render(cell, font_size)).collect())
        .collect();
    let column_count = rendered.iter().map(Vec::len).max().unwrap_or(0);
    let mut column_widths = vec![0.0_f64; column_count];
    for row in &rendered {
        for (column, cell) in row.iter().enumerate() {
            column_widths[column] = column_widths[column].max(cell.width);
        }
    }
    let column_gap = font_size * 0.42;
    let row_gap = font_size * 0.2;
    let mut y = font_size * 0.08;
    let mut width = 0.0_f64;
    let mut svg = String::new();
    for row in rendered {
        let row_baseline = row.iter().map(|cell| cell.baseline).fold(0.0, f64::max);
        let row_descent = row
            .iter()
            .map(|cell| cell.height - cell.baseline)
            .fold(0.0, f64::max);
        let mut x = 0.0;
        for (column, cell) in row.into_iter().enumerate() {
            let cell_x = x + (column_widths[column] - cell.width) / 2.0;
            let cell_y = y + row_baseline - cell.baseline;
            svg.push_str(&cell.shifted(cell_x, cell_y));
            x += column_widths[column];
            if column + 1 < column_count {
                x += column_gap;
            }
        }
        width = width.max(x);
        y += row_baseline + row_descent + row_gap;
    }
    y = (y - row_gap + font_size * 0.08).max(font_size * 0.2);
    let inner = Layout {
        svg,
        width,
        height: y,
        baseline: y / 2.0 + font_size * 0.2,
    };
    fenced(inner, fence, font_size)
}

fn cases_layout(arms: &[(Expr, Option<Expr>)], font_size: f64) -> Layout {
    let value_layouts: Vec<Layout> = arms
        .iter()
        .map(|(value, _)| render(value, font_size))
        .collect();
    let condition_layouts: Vec<Layout> = arms
        .iter()
        .map(|(_, condition)| match condition {
            Some(condition) => hbox(
                vec![
                    Layout::text("if", font_size * 0.86, false),
                    render(condition, font_size * 0.86),
                ],
                NORMAL_SPACE,
            ),
            None => Layout::text("otherwise", font_size * 0.82, false),
        })
        .collect();
    let value_width = value_layouts
        .iter()
        .map(|layout| layout.width)
        .fold(0.0, f64::max);
    let condition_width = condition_layouts
        .iter()
        .map(|layout| layout.width)
        .fold(0.0, f64::max);
    let row_gap = font_size * 0.2;
    let column_gap = font_size * 0.5;
    let mut y = font_size * 0.06;
    let mut svg = String::new();
    for (value, condition) in value_layouts.into_iter().zip(condition_layouts) {
        let baseline = value.baseline.max(condition.baseline);
        let descent = (value.height - value.baseline).max(condition.height - condition.baseline);
        svg.push_str(&value.clone().shifted(0.0, y + baseline - value.baseline));
        svg.push_str(
            &condition
                .clone()
                .shifted(value_width + column_gap, y + baseline - condition.baseline),
        );
        y += baseline + descent + row_gap;
    }
    let height = (y - row_gap + font_size * 0.06).max(font_size);
    let inner = Layout {
        svg,
        width: value_width + column_gap + condition_width,
        height,
        baseline: height / 2.0 + font_size * 0.18,
    };
    let brace = delimiter("{", &inner, font_size);
    hbox(vec![brace, inner], font_size * 0.08)
}

fn expression_precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::Rel(..) | Expr::Seq(_) => 10,
        Expr::Add(..)
        | Expr::Sub(..)
        | Expr::PlusMinus(Some(_), _)
        | Expr::MinusPlus(Some(_), _) => 20,
        Expr::Mul(..) | Expr::Times(..) | Expr::Cross(..) | Expr::Div(..) => 30,
        Expr::Neg(..) | Expr::Pos(..) | Expr::PlusMinus(None, _) | Expr::MinusPlus(None, _) => 40,
        Expr::Pow(..) => 50,
        _ => 60,
    }
}

fn render_child(expr: &Expr, font_size: f64, parent_precedence: u8) -> Layout {
    let layout = render(expr, font_size);
    if expression_precedence(expr) < parent_precedence && !matches!(expr, Expr::Fenced(..)) {
        fenced(layout, Fence::Paren, font_size)
    } else {
        layout
    }
}

fn number_layout(number: &str, font_size: f64) -> Layout {
    let scientific = number.find(['e', 'E']).and_then(|index| {
        let (mantissa, exponent_with_marker) = number.split_at(index);
        let exponent = exponent_with_marker.get(1..)?;
        (!mantissa.is_empty() && !exponent.is_empty()).then_some((mantissa, exponent))
    });
    if let Some((mantissa, exponent)) = scientific {
        return hbox(
            vec![
                Layout::text(mantissa, font_size, false),
                Layout::text("×", font_size, false),
                scripted(
                    Layout::text("10", font_size, false),
                    None,
                    Some(Layout::text(exponent, font_size * SCRIPT_SCALE, false)),
                    font_size,
                ),
            ],
            font_size * 0.1,
        );
    }
    Layout::text(number, font_size, false)
}

fn variable_layout(name: &str, font_size: f64) -> Layout {
    if let Some((_, glyph)) = symbols::constant(name) {
        return Layout::text(glyph, font_size, false);
    }
    if let Some((_, glyph)) = symbols::greek(name) {
        return Layout::text(glyph, font_size, true);
    }
    Layout::text(name, font_size, name.chars().count() == 1)
}

fn decorated_layout(expr: &Expr, font_size: f64) -> Layout {
    match expr {
        Expr::Var(name) if matches!(name.as_str(), "E" | "I") => {
            Layout::text(name, font_size, true)
        }
        _ => render(expr, font_size),
    }
}

fn function_label(name: &str) -> String {
    if let Some((canonical, _)) = symbols::function_name(name) {
        return match canonical {
            "\\Gamma" => "Γ".into(),
            "\\Beta" => "Β".into(),
            "\\zeta" => "ζ".into(),
            "\\theta" => "θ".into(),
            "\\delta" => "δ".into(),
            other => other.trim_start_matches('\\').to_string(),
        };
    }
    name.to_string()
}

fn differential_layout(var: &Expr, font_size: f64) -> Layout {
    hbox(
        vec![Layout::text("d", font_size, false), render(var, font_size)],
        font_size * 0.025,
    )
}

fn order_symbol(symbol: &str, order: &Expr, font_size: f64) -> Layout {
    let base = Layout::text(symbol, font_size, false);
    if order == &Expr::num("1") {
        base
    } else {
        scripted(
            base,
            None,
            Some(render(order, font_size * SCRIPT_SCALE)),
            font_size,
        )
    }
}

fn derivative_denominator_factor(
    symbol: &str,
    variable: &Expr,
    order: &Expr,
    font_size: f64,
) -> Layout {
    let variable = if order == &Expr::num("1") {
        render(variable, font_size)
    } else {
        scripted(
            render(variable, font_size),
            None,
            Some(render(order, font_size * SCRIPT_SCALE)),
            font_size,
        )
    };
    hbox(
        vec![Layout::text(symbol, font_size, false), variable],
        font_size * 0.025,
    )
}

fn integral_symbol(kind: IntegralKind, combined: bool) -> &'static str {
    match (kind, combined) {
        (IntegralKind::Double, true) => "∬",
        (IntegralKind::Triple, true) => "∭",
        (IntegralKind::Contour, _) => "∮",
        (IntegralKind::Surface, _) => "∯",
        _ => "∫",
    }
}

fn integral_operator(
    kind: IntegralKind,
    spec: Option<&IntegralVar>,
    combined: bool,
    font_size: f64,
) -> Layout {
    let glyph = integral_symbol(kind, combined);
    let symbol = Layout::text(glyph, font_size * 1.55, false);
    let lower = spec
        .and_then(|spec| spec.lower.as_deref())
        .map(|value| render(value, font_size * SCRIPT_SCALE));
    let upper = spec
        .and_then(|spec| spec.upper.as_deref())
        .map(|value| render(value, font_size * SCRIPT_SCALE));
    vertical_operator_with_limits(symbol, lower, upper, font_size)
}

fn big_operator(
    symbol: &str,
    lower: Option<Layout>,
    upper: Option<Layout>,
    font_size: f64,
) -> Layout {
    vertical_operator_with_limits(
        Layout::text(symbol, font_size * 1.35, false),
        lower,
        upper,
        font_size,
    )
}

fn render(expr: &Expr, font_size: f64) -> Layout {
    match expr {
        Expr::Number(number) => number_layout(number, font_size),
        Expr::Var(name) => variable_layout(name, font_size),
        Expr::Text(text) => Layout::text(text, font_size, false),
        Expr::Differential(var) => differential_layout(var, font_size),
        Expr::Add(left, right) => hbox(
            vec![
                render_child(left, font_size, 20),
                Layout::text("+", font_size, false),
                render_child(right, font_size, 20),
            ],
            NORMAL_SPACE,
        ),
        Expr::Sub(left, right) => hbox(
            vec![
                render_child(left, font_size, 20),
                Layout::text("−", font_size, false),
                render_child(right, font_size, 21),
            ],
            NORMAL_SPACE,
        ),
        Expr::Mul(left, right) => {
            let explicit_dot = matches!(
                (left.as_ref(), right.as_ref()),
                (Expr::Number(_), Expr::Number(_))
                    | (Expr::Text(_), Expr::Text(_))
                    | (Expr::Differential(_), Expr::Differential(_))
            );
            if explicit_dot {
                hbox(
                    vec![
                        render_child(left, font_size, 30),
                        Layout::text("·", font_size, false),
                        render_child(right, font_size, 30),
                    ],
                    THIN_SPACE,
                )
            } else {
                hbox(
                    vec![
                        render_child(left, font_size, 30),
                        render_child(right, font_size, 30),
                    ],
                    font_size * 0.06,
                )
            }
        }
        Expr::Times(left, right) => hbox(
            vec![
                render_child(left, font_size, 30),
                Layout::text("·", font_size, false),
                render_child(right, font_size, 30),
            ],
            THIN_SPACE,
        ),
        Expr::Cross(left, right) => hbox(
            vec![
                render_child(left, font_size, 30),
                Layout::text("×", font_size, false),
                render_child(right, font_size, 30),
            ],
            THIN_SPACE,
        ),
        Expr::Div(top, bottom) => fraction(
            render(top, font_size * 0.9),
            render(bottom, font_size * 0.9),
            font_size,
        ),
        Expr::Pow(base, exponent) => scripted(
            render_child(base, font_size, 50),
            None,
            Some(render(exponent, font_size * SCRIPT_SCALE)),
            font_size,
        ),
        Expr::Neg(value) => hbox(
            vec![
                Layout::text("−", font_size, false),
                render_child(value, font_size, 40),
            ],
            font_size * 0.02,
        ),
        Expr::Pos(value) => hbox(
            vec![
                Layout::text("+", font_size, false),
                render_child(value, font_size, 40),
            ],
            font_size * 0.02,
        ),
        Expr::PlusMinus(left, right) => {
            let mut items = Vec::new();
            if let Some(left) = left {
                items.push(render_child(left, font_size, 20));
            }
            items.push(Layout::text("±", font_size, false));
            items.push(render_child(right, font_size, 20));
            hbox(items, NORMAL_SPACE)
        }
        Expr::MinusPlus(left, right) => {
            let mut items = Vec::new();
            if let Some(left) = left {
                items.push(render_child(left, font_size, 20));
            }
            items.push(Layout::text("∓", font_size, false));
            items.push(render_child(right, font_size, 20));
            hbox(items, NORMAL_SPACE)
        }
        Expr::Rel(left, operator, right) => hbox(
            vec![
                render(left, font_size),
                Layout::text(operator.glyph(), font_size, false),
                render(right, font_size),
            ],
            NORMAL_SPACE,
        ),
        Expr::Seq(values) => join_with_separator(
            values
                .iter()
                .map(|value| render(value, font_size))
                .collect(),
            Layout::text(",", font_size, false),
            font_size * 0.15,
        ),
        Expr::Subscript(base, subscript) => scripted(
            decorated_layout(base, font_size),
            Some(render(subscript, font_size * SCRIPT_SCALE)),
            None,
            font_size,
        ),
        Expr::Factorial(value) => hbox(
            vec![
                render_child(value, font_size, 60),
                Layout::text("!", font_size, false),
            ],
            font_size * 0.01,
        ),
        Expr::Percent(value) => hbox(
            vec![
                render_child(value, font_size, 60),
                Layout::text("%", font_size, false),
            ],
            font_size * 0.02,
        ),
        Expr::Degree(value) => scripted(
            render_child(value, font_size, 60),
            None,
            Some(Layout::text("°", font_size * SCRIPT_SCALE, false)),
            font_size,
        ),
        Expr::Fenced(fence, values) => {
            let inner = join_with_separator(
                values
                    .iter()
                    .map(|value| render(value, font_size))
                    .collect(),
                Layout::text(",", font_size, false),
                font_size * 0.12,
            );
            fenced(inner, *fence, font_size)
        }
        Expr::Func {
            name,
            args,
            sub,
            power,
            primes,
        } => {
            let mut operator = Layout::text(&function_label(name), font_size, false);
            if *primes > 0 {
                operator = hbox(
                    vec![
                        operator,
                        Layout::text(&"′".repeat(*primes as usize), font_size * 0.8, false),
                    ],
                    0.0,
                );
            }
            operator = scripted(
                operator,
                sub.as_deref()
                    .map(|value| render(value, font_size * SCRIPT_SCALE)),
                power
                    .as_deref()
                    .map(|value| render(value, font_size * SCRIPT_SCALE)),
                font_size,
            );
            if args.is_empty() {
                operator
            } else {
                let arguments = join_with_separator(
                    args.iter()
                        .map(|argument| render(argument, font_size))
                        .collect(),
                    Layout::text(",", font_size, false),
                    font_size * 0.12,
                );
                hbox(
                    vec![operator, fenced(arguments, Fence::Paren, font_size)],
                    font_size * 0.04,
                )
            }
        }
        Expr::Sqrt(value) => radical(None, render(value, font_size), font_size),
        Expr::Root(index, value) => radical(
            Some(render(index, font_size * SCRIPT_SCALE * 0.9)),
            render(value, font_size),
            font_size,
        ),
        Expr::Binomial(n, k) => fenced(
            vertical_stack(
                render(n, font_size * 0.85),
                render(k, font_size * 0.85),
                font_size * 0.05,
            ),
            Fence::Paren,
            font_size,
        ),
        Expr::Accent(accent, value) => {
            let inner = decorated_layout(value, font_size);
            let accent_text = match accent {
                Accent::Vec => "→",
                Accent::Hat => "ˆ",
                Accent::Bar => "¯",
                Accent::Dot => "˙",
                Accent::DDot => "¨",
                Accent::Tilde => "˜",
            };
            let accent = Layout::text(accent_text, font_size * 0.7, false);
            let width = inner.width.max(accent.width);
            let accent_x = (width - accent.width) / 2.0;
            let inner_x = (width - inner.width) / 2.0;
            let inner_y = accent.height * 0.48;
            Layout {
                svg: format!(
                    "{}{}",
                    accent.shifted(accent_x, 0.0),
                    inner.clone().shifted(inner_x, inner_y)
                ),
                width,
                height: inner_y + inner.height,
                baseline: inner_y + inner.baseline,
            }
        }
        Expr::Matrix { rows, fence } => matrix_layout(rows, *fence, font_size),
        Expr::Cases(arms) => cases_layout(arms, font_size),
        Expr::Limit {
            var,
            target,
            dir,
            body,
        } => {
            let arrow = Layout::text("→", font_size * SCRIPT_SCALE, false);
            let mut target = render(target, font_size * SCRIPT_SCALE);
            if *dir != LimitDir::Both {
                let direction = if *dir == LimitDir::Above { "+" } else { "−" };
                target = scripted(
                    target,
                    None,
                    Some(Layout::text(
                        direction,
                        font_size * SCRIPT_SCALE * SCRIPT_SCALE,
                        false,
                    )),
                    font_size * SCRIPT_SCALE,
                );
            }
            let lower = hbox(
                vec![render(var, font_size * SCRIPT_SCALE), arrow, target],
                font_size * 0.04,
            );
            let operator = scripted(
                Layout::text("lim", font_size, false),
                Some(lower),
                None,
                font_size,
            );
            hbox(vec![operator, render(body, font_size)], font_size * 0.16)
        }
        Expr::Derivative {
            order,
            vars,
            body,
            partial,
        } => {
            let symbol = if *partial { "∂" } else { "d" };
            let numerator = order_symbol(symbol, order, font_size * 0.88);
            let mut denominator_parts = Vec::new();
            for (var, order) in vars {
                denominator_parts.push(derivative_denominator_factor(
                    symbol,
                    var,
                    order,
                    font_size * 0.88,
                ));
            }
            let denominator = hbox(denominator_parts, font_size * 0.025);
            let operator = fraction(numerator, denominator, font_size);
            if let Some(body) = body {
                hbox(vec![operator, render(body, font_size)], font_size * 0.14)
            } else {
                operator
            }
        }
        Expr::Primed(value, count) => hbox(
            vec![
                render_child(value, font_size, 60),
                Layout::text(&"′".repeat(*count as usize), font_size * 0.78, false),
            ],
            0.0,
        ),
        Expr::Integral { kind, vars, body } => {
            let has_bounds = vars
                .iter()
                .any(|spec| spec.lower.is_some() || spec.upper.is_some());
            let combined =
                !has_bounds && matches!(kind, IntegralKind::Double | IntegralKind::Triple);
            let mut items = Vec::new();
            if combined || vars.is_empty() {
                items.push(integral_operator(*kind, None, combined, font_size));
            } else {
                for (index, spec) in vars.iter().enumerate() {
                    let sign_kind = if index == 0 {
                        *kind
                    } else {
                        IntegralKind::Single
                    };
                    items.push(integral_operator(sign_kind, Some(spec), false, font_size));
                }
            }
            items.push(render(body, font_size));
            for spec in vars.iter().rev() {
                items.push(differential_layout(&spec.var, font_size * 0.9));
            }
            hbox(items, font_size * 0.11)
        }
        Expr::BigOp {
            op,
            var,
            lower,
            upper,
            body,
        } => {
            let lower_layout = match (var, lower) {
                (Some(var), Some(lower)) => Some(hbox(
                    vec![
                        render(var, font_size * SCRIPT_SCALE),
                        Layout::text("=", font_size * SCRIPT_SCALE, false),
                        render(lower, font_size * SCRIPT_SCALE),
                    ],
                    font_size * 0.025,
                )),
                (Some(var), None) => Some(render(var, font_size * SCRIPT_SCALE)),
                (None, Some(lower)) => Some(render(lower, font_size * SCRIPT_SCALE)),
                (None, None) => None,
            };
            let upper_layout = upper
                .as_deref()
                .map(|upper| render(upper, font_size * SCRIPT_SCALE));
            let symbol = match op {
                BigOp::Sum => "∑",
                BigOp::Product => "∏",
            };
            hbox(
                vec![
                    big_operator(symbol, lower_layout, upper_layout, font_size),
                    render(body, font_size),
                ],
                font_size * 0.14,
            )
        }
        Expr::Del { op, body, vars } => {
            let operator = match op {
                DelOp::Grad => "∇",
                DelOp::Div => "∇·",
                DelOp::Curl => "∇×",
                DelOp::Laplacian => "∇²",
            };
            let coordinates = (!vars.is_empty()).then(|| {
                join_with_separator(
                    vars.iter()
                        .map(|var| render(var, font_size * SCRIPT_SCALE))
                        .collect(),
                    Layout::text(",", font_size * SCRIPT_SCALE, false),
                    font_size * 0.04,
                )
            });
            let operator = scripted(
                Layout::text(operator, font_size, false),
                coordinates,
                None,
                font_size,
            );
            hbox(vec![operator, render(body, font_size)], font_size * 0.1)
        }
        Expr::Eval { body, lower, upper } => {
            let bracketed = fenced(render(body, font_size), Fence::Bracket, font_size);
            scripted(
                bracketed,
                lower
                    .as_deref()
                    .map(|value| render(value, font_size * SCRIPT_SCALE)),
                upper
                    .as_deref()
                    .map(|value| render(value, font_size * SCRIPT_SCALE)),
                font_size,
            )
        }
    }
}

/// Parse a Wolfram-style expression and render it as a standalone SVG.
///
/// The returned tuple contains the SVG text and, when `out_path` is supplied,
/// the path that was written. `work_dir` remains accepted for API compatibility
/// but is no longer needed because rendering has no external process.
pub fn process_query(
    query: &str,
    out_path: Option<&str>,
    color: Option<&str>,
    _work_dir: Option<&std::path::Path>,
) -> Result<(String, Option<String>)> {
    let mut parser = parser::Parser::new(query);
    let expr = parser
        .parse()
        .map_err(|error| anyhow::anyhow!("Parse error: {error}"))?;
    let layout = render(&expr, BASE_SIZE);
    let padding = BASE_SIZE * 0.18;
    let width = (layout.width + padding * 2.0).max(1.0);
    let height = (layout.height + padding * 2.0).max(1.0);
    let content = layout.shifted(padding, padding);
    let color = escape_xml_attribute(color.unwrap_or("currentColor"));
    let label = escape_xml_attribute(query);
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" \
         aria-label=\"{label}\" viewBox=\"0 0 {width:.2} {height:.2}\" \
         width=\"{width:.2}\" height=\"{height:.2}\" color=\"{color}\" \
         preserveAspectRatio=\"xMinYMid meet\">{content}</svg>"
    );

    let written_path = if let Some(path) = out_path {
        fs::write(path, &svg)?;
        Some(path.to_string())
    } else {
        None
    };
    Ok((svg, written_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_representative_expression_families() {
        let examples = [
            "integrate x^2 from 1 to 2 dx",
            "D[x^3, {x, 2}]",
            "lim x/|x| as x->0+",
            "sum 1/n^2, n=1 to infinity",
            "Product[k, {k, 1, n}]",
            "{{1,2},{3,4}}",
            "Piecewise[{{x^2,x<0},{x,x>=0}}]",
            "nabla cross F",
            "vec(v)_0 = v_0 + a t",
        ];
        for example in examples {
            let (svg, path) = process_query(example, None, None, None)
                .unwrap_or_else(|error| panic!("{example:?}: {error}"));
            assert!(svg.starts_with("<svg"));
            assert!(svg.contains("<text") || svg.contains("<line"));
            assert!(!svg.contains("NaN"));
            assert_eq!(path, None);
        }
    }

    #[test]
    fn renders_semantic_symbols() {
        let (integral, _) = process_query("int x dx", None, None, None).unwrap();
        assert!(integral.contains('∫'));
        let (derivative, _) = process_query("d/dx x^2", None, None, None).unwrap();
        assert!(derivative.contains(">d</text>"));
        let (sum, _) = process_query("Sum[n,{n,1,10}]", None, None, None).unwrap();
        assert!(sum.contains('∑'));
        let (physics, _) = process_query("hbar omega", None, None, None).unwrap();
        assert!(physics.contains('ℏ'));
        assert!(physics.contains('ω'));
    }

    #[test]
    fn escapes_svg_attributes() {
        let (svg, _) = process_query("x<2", None, Some("red\" onload=\"alert(1)"), None).unwrap();
        assert!(svg.contains("red&quot; onload=&quot;alert(1)"));
        assert!(!svg.contains("color=\"red\" onload="));
        assert!(svg.contains("aria-label=\"x&lt;2\""));
    }

    #[test]
    fn reports_parse_errors() {
        assert!(process_query("", None, None, None).is_err());
        assert!(process_query("sqrt(", None, None, None).is_err());
    }
}

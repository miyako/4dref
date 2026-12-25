//! Deterministic form geometry calculations, ported from the 4dform skill's
//! `form_layout_calc.py`. Units are logical pixels as measured by that skill.

use crate::error::{AppError, Result};
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const BORDER_PX: i64 = 1;
pub const FOCUS_PX: i64 = 5;
pub const SCROLLBAR_PX: i64 = 15;

#[derive(Debug, Clone, Copy, Default)]
pub struct ControlProps {
    pub border: bool,
    pub radius: i64,
    pub focusable: bool,
    pub scrollbar_v: bool,
}

impl ControlProps {
    pub fn edge_offset(self, side: &str, live: bool) -> i64 {
        let horizontal = side == "left" || side == "right";
        let mut b = if self.border { BORDER_PX } else { 0 };
        if horizontal {
            b += self.radius;
        }
        if live && self.focusable {
            b += FOCUS_PX;
        }
        if side == "right" && self.scrollbar_v {
            b += SCROLLBAR_PX;
        }
        b
    }

    pub fn describe(self) -> String {
        let mut parts = Vec::new();
        if self.border {
            parts.push("border".into());
        }
        if self.radius != 0 {
            parts.push(format!("radius={}", self.radius));
        }
        if self.focusable {
            parts.push("focusable".into());
        }
        if self.scrollbar_v {
            parts.push("scrollbar_v".into());
        }
        if parts.is_empty() {
            "none".into()
        } else {
            parts.join(", ")
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Box4 {
    pub left: i64,
    pub top: i64,
    pub width: i64,
    pub height: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct VisualBox {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
    pub width: i64,
    pub height: i64,
}

pub fn visual_bbox(b: Box4, props: ControlProps, live: bool) -> VisualBox {
    let left_offset = props.edge_offset("left", live);
    let top_offset = props.edge_offset("top", live);
    let right_offset = props.edge_offset("right", live);
    let bottom_offset = props.edge_offset("bottom", live);
    VisualBox {
        left: b.left - left_offset,
        top: b.top - top_offset,
        right: b.left + b.width + right_offset,
        bottom: b.top + b.height + bottom_offset,
        width: b.width + left_offset + right_offset,
        height: b.height + top_offset + bottom_offset,
    }
}

pub fn declared_for_visual(width: i64, height: i64, props: ControlProps, live: bool) -> (i64, i64) {
    let w = width - props.edge_offset("left", live) - props.edge_offset("right", live);
    let h = height - props.edge_offset("top", live) - props.edge_offset("bottom", live);
    (w, h)
}

pub fn validate_geometry(b: Box4, props: ControlProps) -> Result<()> {
    if b.width < 0 || b.height < 0 {
        return Err(
            AppError::usage("width and height must be non-negative").with_details(json!({
                "width": b.width, "height": b.height
            })),
        );
    }
    if props.radius < 0 {
        return Err(AppError::usage("radius must be non-negative"));
    }
    if props.radius > 10_000 || b.width > 100_000 || b.height > 100_000 {
        return Err(AppError::usage(
            "geometry is outside the supported logical-pixel range",
        ));
    }
    Ok(())
}

pub fn geometry(b: Box4, props: ControlProps, live: bool) -> Result<(Value, String)> {
    validate_geometry(b, props)?;
    let vb = visual_bbox(b, props, live);
    let offsets = json!({
        "left": props.edge_offset("left", live),
        "top": props.edge_offset("top", live),
        "right": props.edge_offset("right", live),
        "bottom": props.edge_offset("bottom", live),
    });
    let value = json!({
        "calculation": "form.geometry",
        "units": "logical pixels",
        "mode": if live { "live" } else { "editor" },
        "inputs": { "declared": box_json(b), "props": props_json(props) },
        "offsetsPerSide": offsets,
        "visual": {
            "left": vb.left, "top": vb.top, "right": vb.right, "bottom": vb.bottom,
            "width": vb.width, "height": vb.height
        },
        "retinaPixels": { "width": vb.width * 2, "height": vb.height * 2 },
        "assumptions": [
            "Coordinates are in logical pixels.",
            "borderStyle solid adds 1 px outside each side.",
            "borderRadius applies horizontally (left/right) only.",
            "Focus ring (5 px each side) is included only in live mode for focusable controls.",
            "scrollbarVertical adds 15 px on the right only."
        ],
        "source": "4dform skill form_layout_calc.py semantics",
    });
    let summary = format!(
        "geometry [{}] {}\nprops: {}\nvisual box: left={} top={} right={} bottom={} ({} x {})\nretina: {} x {} px\nunits: logical pixels",
        if live { "live" } else { "editor" },
        box_label(b),
        props.describe(),
        vb.left,
        vb.top,
        vb.right,
        vb.bottom,
        vb.width,
        vb.height,
        vb.width * 2,
        vb.height * 2
    );
    Ok((value, summary))
}

pub fn solve(width: i64, height: i64, props: ControlProps, live: bool) -> Result<(Value, String)> {
    if width < 0 || height < 0 {
        return Err(AppError::usage(
            "desired visual width and height must be non-negative",
        ));
    }
    let (dw, dh) = declared_for_visual(width, height, props, live);
    let value = json!({
        "calculation": "form.declaredForVisual",
        "units": "logical pixels",
        "mode": if live { "live" } else { "editor" },
        "desiredVisual": { "width": width, "height": height },
        "props": props_json(props),
        "declared": { "width": dw, "height": dh },
        "roundtripVisual": {
            "width": visual_bbox(Box4 { left: 0, top: 0, width: dw, height: dh }, props, live).width,
            "height": visual_bbox(Box4 { left: 0, top: 0, width: dw, height: dh }, props, live).height,
        },
        "assumptions": [
            "Coordinates are in logical pixels.",
            "The result is the declared size that yields the requested visual size under the same offsets.",
        ],
    });
    let summary = format!(
        "declare width={} height={} ({} mode, props: {}) to get visual {} x {} logical px",
        dw,
        dh,
        if live { "live" } else { "editor" },
        props.describe(),
        width,
        height
    );
    Ok((value, summary))
}

fn box_label(b: Box4) -> String {
    format!("declared [{} {} {} {}]", b.left, b.top, b.width, b.height)
}

fn box_json(b: Box4) -> Value {
    json!({ "left": b.left, "top": b.top, "width": b.width, "height": b.height })
}

fn props_json(p: ControlProps) -> Value {
    json!({ "border": p.border, "radius": p.radius, "focusable": p.focusable, "scrollbarVertical": p.scrollbar_v })
}

fn int_field(obj: &Value, key: &str) -> Option<i64> {
    obj.get(key).and_then(|v| {
        v.as_i64().or_else(|| {
            v.as_f64().and_then(|f| {
                if (f - f.round()).abs() < 1e-9 {
                    Some(f.round() as i64)
                } else {
                    None
                }
            })
        })
    })
}

fn box_from_json(obj: &Value) -> Option<Box4> {
    let left = int_field(obj, "left")?;
    let top = int_field(obj, "top")?;
    let width =
        int_field(obj, "width").or_else(|| int_field(obj, "right").map(|right| right - left))?;
    let height =
        int_field(obj, "height").or_else(|| int_field(obj, "bottom").map(|bottom| bottom - top))?;
    Some(Box4 {
        left,
        top,
        width,
        height,
    })
}

fn parse_radius(value: &Value, css_radius: i64) -> i64 {
    match value {
        Value::Number(n) => n.as_i64().unwrap_or(0),
        Value::String(s) => {
            let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
            digits.parse().unwrap_or(0)
        }
        Value::Null => css_radius,
        _ => css_radius,
    }
}

fn props_from_json(obj: &Value, css_border: bool, css_radius: i64) -> ControlProps {
    let otype = obj.get("type").and_then(Value::as_str).unwrap_or("");
    let default_border = if css_border { "solid" } else { "none" };
    let border_style = obj
        .get("borderStyle")
        .and_then(Value::as_str)
        .unwrap_or(default_border);
    let border = matches!(
        border_style,
        "solid" | "dotted" | "double" | "raised" | "sunken"
    );
    let mut radius = parse_radius(obj.get("borderRadius").unwrap_or(&Value::Null), css_radius);
    if otype == "rectangle" {
        radius = 0; // rounded rectangles stay inside their declared bounds
    }
    let focusable_types = [
        "input",
        "combo",
        "button",
        "dropdown",
        "checkbox",
        "radio",
        "listbox",
        "hierarchicalList",
        "webArea",
    ];
    let enterable = obj
        .get("enterable")
        .map(|v| v != &Value::Bool(false))
        .unwrap_or(true);
    let hide_focus = obj
        .get("hideFocusRing")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let focusable = focusable_types.contains(&otype) && enterable && !hide_focus;
    let default_scroll = if otype == "listbox" {
        "automatic"
    } else {
        "hidden"
    };
    let scroll = obj
        .get("scrollbarVertical")
        .and_then(Value::as_str)
        .unwrap_or(default_scroll);
    let scrollbar_v = matches!(otype, "listbox" | "input" | "hierarchicalList")
        && matches!(scroll, "automatic" | "visible");
    ControlProps {
        border,
        radius,
        focusable,
        scrollbar_v,
    }
}

#[derive(Debug)]
pub struct LayoutOutcome {
    pub value: Value,
    pub summary: String,
    pub overlap_count: usize,
}

pub fn layout(
    form_path: &str,
    form: &Value,
    page: i64,
    live: bool,
    css_border: bool,
    css_radius: i64,
) -> Result<LayoutOutcome> {
    if page < 0 {
        return Err(AppError::usage("page must be zero or greater"));
    }
    let pages = form
        .get("pages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut indexes: BTreeSet<i64> = BTreeSet::new();
    indexes.insert(0);
    indexes.insert(page);
    let mut rows: Vec<Row> = Vec::new();
    for index in indexes {
        let Some(page_value) = pages.get(index as usize) else {
            continue;
        };
        if page_value.is_null() {
            continue;
        }
        let Some(objects) = page_value.get("objects").and_then(Value::as_object) else {
            continue;
        };
        for (name, obj) in objects {
            if !obj.is_object() || obj.get("type").and_then(Value::as_str) == Some("line") {
                continue;
            }
            let Some(b) = box_from_json(obj) else {
                continue;
            };
            let props = props_from_json(obj, css_border, css_radius);
            let vb = visual_bbox(b, props, live);
            let otype = obj
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("?")
                .to_string();
            rows.push(Row {
                name: name.clone(),
                otype,
                page: index,
                b,
                props,
                vb,
            });
        }
    }
    // Stable ordering: page, then source object map order is already sorted by
    // serde_json's default map; explicitly sort by name for determinism.
    rows.sort_by(|a, b| (a.page, &a.name).cmp(&(b.page, &b.name)));

    let containers = ["rectangle", "groupBox", "tab", "subform"];
    let mut overlaps = Vec::new();
    for i in 0..rows.len() {
        for j in (i + 1)..rows.len() {
            let a = &rows[i];
            let b = &rows[j];
            if containers.contains(&a.otype.as_str()) || containers.contains(&b.otype.as_str()) {
                continue;
            }
            let dx = a.vb.right.min(b.vb.right) - a.vb.left.max(b.vb.left);
            let dy = a.vb.bottom.min(b.vb.bottom) - a.vb.top.max(b.vb.top);
            if dx > 0 && dy > 0 {
                overlaps.push(json!({
                    "a": a.name, "b": b.name,
                    "horizontalPx": dx, "verticalPx": dy
                }));
            }
        }
    }
    let value = json!({
        "calculation": "form.layout",
        "units": "logical pixels",
        "mode": if live { "live" } else { "editor" },
        "input": form_path,
        "page": page,
        "pagesIncluded": [0, page],
        "objects": rows.iter().map(|r| json!({
            "name": r.name,
            "type": r.otype,
            "page": r.page,
            "declared": box_json(r.b),
            "visual": {
                "left": r.vb.left, "top": r.vb.top, "right": r.vb.right, "bottom": r.vb.bottom,
                "width": r.vb.width, "height": r.vb.height
            },
            "props": props_json(r.props)
        })).collect::<Vec<_>>(),
        "overlaps": overlaps,
        "overlapCount": overlaps.len(),
        "assumptions": [
            "Positions come only from the form JSON; borderStyle/borderRadius supplied by CSS are not visible unless --css-border/--css-radius are passed.",
            "Only pages 0 and the requested page are checked.",
            "Line objects and containers (rectangle, groupBox, tab, subform) are excluded from overlap checks.",
            "Units are logical pixels; retina pixels are logical x2."
        ],
        "source": "4dform skill form_layout_calc.py semantics",
    });
    let mut summary = format!(
        "form.layout [{}] {} (page {page} plus page 0)\n",
        if live { "live" } else { "editor" },
        form_path
    );
    for r in &rows {
        summary.push_str(&format!(
            "  {:<24} {:<12} declared [{:>4} {:>4} {:>4} {:>4}]  visual [{:>4} {:>4} {:>4} {:>4}]  {}\n",
            r.name,
            r.otype,
            r.b.left,
            r.b.top,
            r.b.width,
            r.b.height,
            r.vb.left,
            r.vb.top,
            r.vb.right,
            r.vb.bottom,
            r.props.describe()
        ));
    }
    if overlaps.is_empty() {
        summary.push_str("overlaps: none");
    } else {
        summary.push_str(&format!("overlaps: {}", overlaps.len()));
        for o in &overlaps {
            summary.push_str(&format!(
                "\n  {} x {}: {}px horizontally, {}px vertically",
                o["a"].as_str().unwrap_or(""),
                o["b"].as_str().unwrap_or(""),
                o["horizontalPx"].as_i64().unwrap_or(0),
                o["verticalPx"].as_i64().unwrap_or(0)
            ));
        }
    }
    Ok(LayoutOutcome {
        value,
        summary,
        overlap_count: overlaps.len(),
    })
}

struct Row {
    name: String,
    otype: String,
    page: i64,
    b: Box4,
    props: ControlProps,
    vb: VisualBox,
}

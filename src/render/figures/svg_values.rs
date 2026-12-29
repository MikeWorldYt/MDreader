//! Decides which attributes the SVG of a diagram may have. Only what the Mermaid library writes
//! is known, so an attribute that a style brings with it refuses the diagram.

/// The icon in C4 diagrams, which is part of the library.
const ICON: &str = "data:image/png;base64,";

const ATTRIBUTES: &[&str] = &[
    "alignment-baseline",
    "clip-rule",
    "cx",
    "cy",
    "d",
    "dominant-baseline",
    "dx",
    "dy",
    "fill",
    "fill-opacity",
    "fill-rule",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "gradientUnits",
    "height",
    "lengthAdjust",
    "marker-end",
    "marker-start",
    "markerHeight",
    "markerUnits",
    "markerWidth",
    "offset",
    "opacity",
    "orient",
    "points",
    "preserveAspectRatio",
    "r",
    "refX",
    "refY",
    "rx",
    "ry",
    "stop-color",
    "stroke",
    "stroke-dasharray",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "textLength",
    "transform",
    "viewBox",
    "width",
    "x",
    "x1",
    "x2",
    "y",
    "y1",
    "y2",
];
const STYLES: &[&str] = &[
    "aspect-ratio",
    "fill",
    "font-family",
    "font-size",
    "font-weight",
    "height",
    "max-width",
    "mix-blend-mode",
    "stroke-dasharray",
    "text-anchor",
    "width",
];
const FUNCTIONS: &[&str] = &[
    "hsl",
    "hsla",
    "matrix",
    "rgb",
    "rgba",
    "rotate",
    "scale",
    "translate",
];

pub fn is_safe(name: &str, value: &str) -> bool {
    if value.contains('<') {
        return false;
    }
    match name {
        // Names, which are never shown or used as an address.
        "class" | "id" => true,
        _ if name.starts_with("data-") => true,
        "xmlns" => value == "http://www.w3.org/2000/svg",
        "xmlns:xlink" => value == "http://www.w3.org/1999/xlink",
        "href" | "xlink:href" => value.starts_with(ICON),
        "style" => value.split(';').all(|declaration| {
            let (name, value) = declaration.split_once(':').unwrap_or_default();
            declaration.trim().is_empty() || STYLES.contains(&name.trim()) && is_plain(value)
        }),
        _ => ATTRIBUTES.contains(&name) && is_plain(value),
    }
}

/// Without an address, a character that could hide one, or a function that could load one.
fn is_plain(value: &str) -> bool {
    let mut parts = value.split('(').peekable();
    let mut has_known_functions = true;
    while let Some(part) = parts.next() {
        let Some(argument) = parts.peek() else { break };
        let start = part.rfind(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        let function = &part[start.map_or(0, |at| at + 1)..];
        has_known_functions &=
            FUNCTIONS.contains(&function) || function == "url" && argument.starts_with('#');
    }
    has_known_functions && !value.contains(['\\', '@', ':', ';']) && !value.contains("//")
}

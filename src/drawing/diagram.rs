//! Turns Mermaid into SVG. Runs only in a drawing process.

use mermaid_rs_renderer::layout::DiagramData;
use mermaid_rs_renderer::{LayoutConfig, Theme, compute_layout, parse_mermaid_strict, render_svg};

use super::{chains, lost_text, stand_ins, syntax};

/// The library's own are nearly white or gray. These keep dark text readable.
const PIE_COLORS: [&str; 12] = [
    "#93c5fd", "#fdba74", "#86efac", "#fca5a5", "#c4b5fd", "#fde047", "#67e8f9", "#f9a8d4",
    "#bef264", "#cbd5e1", "#d8b4a0", "#5eead4",
];

/// `None` when the diagram is invalid or not supported, or would lose some of its text. Styles
/// in `%%{init}%%` are ignored, so that every diagram suits both themes of the page.
pub fn svg(source: &str) -> Option<String> {
    let source = stand_ins::hide(source)?;
    let mut graph = parse_mermaid_strict(&chains::split(&source)).ok()?.graph;
    if !syntax::is_supported(&source, &graph) {
        return None;
    }
    // An image cannot be clicked.
    graph.node_links.clear();
    let theme = Theme {
        // The width of the text is measured with the first of these that is installed.
        font_family: "\"Segoe UI\", sans-serif".to_owned(),
        pie_colors: PIE_COLORS.map(str::to_owned),
        ..Theme::modern()
    };
    let config = LayoutConfig::default();
    let layout = compute_layout(&graph, &theme, &config);
    if matches!(layout.diagram, DiagramData::Error(_)) {
        return None;
    }
    let svg = render_svg(&layout, &theme, &config);
    lost_text::is_complete(&source, &graph, &svg).then(|| stand_ins::show(&svg))
}

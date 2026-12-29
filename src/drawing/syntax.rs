//! Refuses diagrams that the Mermaid library draws without an error, but not as they are written.

use mermaid_rs_renderer::Graph;
use mermaid_rs_renderer::ir::DiagramKind;

/// Diagrams where a quote is an ordinary character.
const WITHOUT_QUOTES: &[DiagramKind] = &[
    DiagramKind::Gantt,
    DiagramKind::Journey,
    DiagramKind::Sequence,
    DiagramKind::Timeline,
];
/// Shown as they are by the library: labels in Markdown, and attributes of a node or arrow.
const SHOWN_AS_TEXT: &[&str] = &["\"`", "@{"];

pub fn is_supported(source: &str, graph: &Graph) -> bool {
    // The library cuts the text of kanban cards at the first space.
    graph.kind != DiagramKind::Kanban
        && !SHOWN_AS_TEXT.iter().any(|mark| source.contains(mark))
        && !has_open_label(source, graph.kind)
        && has_plain_styles(graph)
}

/// Whether a quote or bracket is left open on its line, which makes the library take the rest
/// of the line, arrows included, as one label.
fn has_open_label(source: &str, kind: DiagramKind) -> bool {
    if WITHOUT_QUOTES.contains(&kind) {
        return false;
    }
    let mut lines = source.lines();
    lines.any(|line| {
        let line = line.split("%%").next().unwrap_or_default();
        let parts: Vec<&str> = line.split('"').collect();
        // The library takes `\"` as part of the text.
        parts.len().is_multiple_of(2)
            || line.contains("\\\"")
            || kind == DiagramKind::Flowchart && !has_pairs(parts.iter().step_by(2))
    })
}

fn has_pairs<'a>(parts: impl Iterator<Item = &'a &'a str>) -> bool {
    let mut depth = 0_i32;
    let mut has_flag = false;
    let mut is_arrow_label = false;
    for c in parts.flat_map(|part| part.chars()) {
        match c {
            '[' | '(' | '{' => depth += 1,
            '|' if depth == 0 => is_arrow_label = !is_arrow_label,
            // The library ends the line here, in the middle of the label.
            ';' if is_arrow_label => return false,
            // `A>text]` is a shape of its own.
            '>' if depth == 0 => has_flag = true,
            ']' if depth == 0 && has_flag => has_flag = false,
            ']' | ')' | '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

/// The library copies these to the SVG without escaping them.
fn has_plain_styles(graph: &Graph) -> bool {
    let nodes = [
        &graph.class_defs,
        &graph.node_styles,
        &graph.subgraph_styles,
    ]
    .into_iter()
    .flat_map(|styles| styles.values())
    .flat_map(|style| {
        [
            &style.fill,
            &style.stroke,
            &style.text_color,
            &style.stroke_dasharray,
            &style.line_color,
        ]
    });
    let edges = graph
        .edge_styles
        .values()
        .chain(&graph.edge_style_default)
        .flat_map(|style| [&style.stroke, &style.dasharray, &style.label_color]);
    let boxes = graph.sequence_boxes.iter().map(|part| &part.color);
    let c4 = &graph.c4;
    let shapes = c4
        .shapes
        .iter()
        .flat_map(|shape| [&shape.bg_color, &shape.border_color, &shape.font_color]);
    let boundaries = c4
        .boundaries
        .iter()
        .flat_map(|part| [&part.bg_color, &part.border_color, &part.font_color]);
    let relations = c4
        .rels
        .iter()
        .flat_map(|relation| [&relation.line_color, &relation.text_color]);
    nodes
        .chain(edges)
        .chain(boxes)
        .chain(shapes)
        .chain(boundaries)
        .chain(relations)
        .flatten()
        .all(|value| {
            value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " #%(),.-".contains(c))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_labels_are_found() {
        for source in [
            "A[Unclosed --> B",
            "A[Un --> B[y]",
            "A[\"First\nsecond\"] --> B",
            "A[\"C:\\\"] --> B[\"x\"]",
            "A) --> B",
            "A -->|a; b| B",
        ] {
            assert!(has_open_label(source, DiagramKind::Flowchart), "{source}");
        }
        for source in [
            "A[\"a [b\"] --> B>flag] --> C[(x)]",
            "A --> B>flag]",
            "A -->|a| B; B -->|\"c; d\"| C[e; f]",
            "A --> B %% 5\" [",
        ] {
            assert!(!has_open_label(source, DiagramKind::Flowchart), "{source}");
        }
        assert!(!has_open_label("A->>B: 5\" (", DiagramKind::Sequence));
    }
}

//! Finds text of a diagram that is missing in its drawing. The Mermaid library skips what it
//! does not understand without an error, and the reader would never know.

use std::collections::HashSet;

use mermaid_rs_renderer::Graph;
use mermaid_rs_renderer::ir::DiagramKind;

/// Lines that are never visible.
const SETTINGS: &[&str] = &[
    "%%",
    "accDescr",
    "accTitle",
    "axisFormat",
    "classDef",
    "click",
    "dateFormat",
    "linkStyle",
    "rect ",
    "style ",
    "tickInterval",
    "todayMarker",
    "UpdateElementStyle",
    "UpdateLayoutConfig",
    "UpdateRelStyle",
    "weekday",
];
/// Words of the language itself, in lower case.
const KEYWORDS: &str = "\
    accdescr acctitle activate actor alt and architecture as autonumber axis back bar beta birel \
    block bottom boundary box branch break bt c4 c4component c4container c4context c4deployment \
    c4dynamic checkout cherry choice class classdiagram column columns commit component \
    componentdb componentqueue container containerdb containerqueue create critical curve db \
    deactivate deployment destroy direction docref element else end enterprise er erdiagram ext \
    flowchart for fork gantt gitgraph graph graticule group highlight horizontal id in interface \
    join journey junction left line link loop lr max merge min mindmap msg namespace node normal \
    note of opt option order over packet par participant person pick pie quadrant quadrantchart \
    queue radar rb rel requirement requirementdiagram reverse right rl root sankey section \
    sequencediagram service showdata showlegend space state statediagram subgraph switch system \
    systemdb systemqueue tag tb td text ticks timeline title top treemap type v2 verifymethod \
    xychart zenuml";
/// These would hide a missing node in other diagrams, where they are common names.
const SHORT_KEYWORDS: &[(DiagramKind, &[&str])] = &[
    (DiagramKind::Architecture, &["b", "l", "r", "t"]),
    (DiagramKind::Quadrant, &["x", "y"]),
    (DiagramKind::XYChart, &["x", "y"]),
];

/// Diagrams with values that are drawn as shapes, or shown in another form.
const WITH_VALUES: &[DiagramKind] = &[
    DiagramKind::Block,
    DiagramKind::C4,
    DiagramKind::GitGraph,
    DiagramKind::Journey,
    DiagramKind::Packet,
    DiagramKind::Pie,
    DiagramKind::Quadrant,
    DiagramKind::Radar,
    DiagramKind::Sankey,
    DiagramKind::Treemap,
    DiagramKind::XYChart,
];
/// The library breaks words that are longer than a line.
const LONG_WORD: usize = 12;

/// Whether each word of `source` is visible in `svg`, or is a name or keyword.
pub fn is_complete(source: &str, graph: &Graph, svg: &str) -> bool {
    let visible = visible_text(svg);
    let shown: HashSet<&str> = words(&visible).collect();
    let joined: String = visible.split_whitespace().collect();
    let is_shown =
        |word: &str| shown.contains(word) || word.len() >= LONG_WORD && joined.contains(word);
    let names = names(graph);
    let mut hidden: HashSet<&str> = names.iter().flat_map(|name| words(name)).collect();
    hidden.extend(KEYWORDS.split_ascii_whitespace());
    let short = SHORT_KEYWORDS
        .iter()
        .filter(|(kind, _)| *kind == graph.kind);
    hidden.extend(short.flat_map(|(_, words)| *words));
    let has_values = WITH_VALUES.contains(&graph.kind);

    statements(source, graph.kind).iter().all(|line| {
        // Text in quotes is always a label.
        line.split('"').enumerate().all(|(index, part)| {
            words_with_start(part).all(|(start, word)| {
                is_shown(word)
                    || index % 2 == 0
                        && (hidden.contains(word)
                            || has_values && word.bytes().all(|b| b.is_ascii_digit())
                            || is_arrow_end(part, start, word, |rest| {
                                hidden.contains(rest) || is_shown(rest)
                            }))
            })
        })
    })
}

/// The lines that should be visible, in lower case and without their invisible parts.
fn statements(source: &str, kind: DiagramKind) -> Vec<String> {
    let mut lines = Vec::new();
    let mut is_front_matter = false;
    for line in source.lines().map(str::trim) {
        if line == "---" {
            is_front_matter = !is_front_matter;
            continue;
        }
        if is_front_matter {
            lines.extend(line.strip_prefix("title:").map(str::to_lowercase));
            continue;
        }
        if SETTINGS.iter().any(|setting| line.starts_with(setting))
            || kind == DiagramKind::Flowchart && line.starts_with("class ")
        {
            continue;
        }
        let line = line.split("%%").next().unwrap_or_default();
        // The dates of a task are drawn as its position.
        let line = match line.split_once(':') {
            Some((task, _)) if kind == DiagramKind::Gantt => task,
            _ => line,
        };
        lines.push(without_markup(&line.to_lowercase()));
    }
    lines
}

/// Without line breaks, names of classes and icons.
fn without_markup(line: &str) -> String {
    let line = line.replace("<br/>", " ").replace("\\n", " ");
    let mut parts = line.split("::");
    let mut output = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = if part.starts_with("icon(") {
            part.find(')')
        } else if let Some(class) = part.strip_prefix(':') {
            class
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .map(|end| end + 1)
        } else {
            Some(0)
        };
        output.push(' ');
        output.push_str(&part[end.unwrap_or(part.len())..]);
    }
    output
}

fn visible_text(svg: &str) -> String {
    let mut text = String::new();
    for part in svg.split('<').skip(1) {
        if let Some((_, after)) = part.split_once('>') {
            text.push_str(after);
            text.push(' ');
        }
    }
    ["&amp;", "&lt;", "&gt;", "&quot;", "&apos;"]
        .iter()
        .fold(text, |text, entity| text.replace(entity, " "))
        .to_lowercase()
}

/// What the library understood as a name, so it is not lost although it may be invisible.
/// The name of a node without a label is its label.
fn names(graph: &Graph) -> Vec<String> {
    let nodes = graph.nodes.values();
    let groups = graph.subgraphs.iter();
    let tasks = graph.gantt_tasks.iter();
    let commits = graph.gitgraph.commits.iter();
    let boxes = graph.sequence_boxes.iter();
    let c4 = &graph.c4;
    let labeled = nodes.clone().filter(|node| node.label != node.id);
    let labeled_groups = groups
        .clone()
        .filter(|group| group.id.as_ref() != Some(&group.label));
    let names = labeled
        .map(|node| Some(&node.id))
        .chain(nodes.map(|node| node.icon.as_ref()))
        .chain(labeled_groups.map(|group| group.id.as_ref()))
        .chain(groups.map(|group| group.icon.as_ref()))
        .chain(boxes.map(|part| part.color.as_ref()))
        .chain(tasks.map(|task| Some(&task.id)))
        .chain(commits.map(|commit| Some(&commit.id)))
        .chain(c4.shapes.iter().map(|shape| Some(&shape.id)))
        .chain(c4.boundaries.iter().map(|boundary| Some(&boundary.id)));
    names.flatten().map(|name| name.to_lowercase()).collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    words_with_start(text).map(|(_, word)| word)
}

fn words_with_start(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| (word.as_ptr() as usize - text.as_ptr() as usize, word))
}

/// Arrows such as `x--x` and `}o--o|` may touch the names around them.
fn is_arrow_end(text: &str, start: usize, word: &str, is_known: impl Fn(&str) -> bool) -> bool {
    let (before, after) = (&text[..start], &text[start + word.len()..]);
    let is_end = before.ends_with(['-', '=', '.', '|', '}']);
    let is_start = after.starts_with(['-', '=', '.', '|', '{']);
    match word.strip_prefix(['x', 'o']) {
        Some("") => is_end || is_start,
        Some(rest) => is_end && is_known(rest),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use mermaid_rs_renderer::parse_mermaid;

    use super::*;

    fn is_drawn(source: &str, shown: &str) -> bool {
        let graph = parse_mermaid(source).expect("valid diagram").graph;
        is_complete(source, &graph, &format!("<svg><text>{shown}</text></svg>"))
    }

    #[test]
    fn missing_words_are_found() {
        let source = "flowchart LR\nA[Do stop] -->|Yes, now| B";
        assert!(is_drawn(source, "Do</text><text>stop yes now B"));
        for shown in ["Do yes now B", "Do stop now B", "Do stop yes now"] {
            assert!(!is_drawn(source, shown), "{shown}");
        }
        assert!(!is_drawn("---\ntitle: Lost\n---\npie\n\"a\" : 1", "a"));
        // The same word is a name in one place and a label in the other.
        assert!(!is_drawn("flowchart LR\nend1[\"end\"]", "end1"));
    }

    #[test]
    fn names_settings_and_arrows_are_not_missing() {
        for (source, shown) in [
            (
                "flowchart LR\nid1[Text]:::red --x id2[Two]\nclassDef red fill:red",
                "Text Two",
            ),
            ("flowchart LR\nA x--xB\n%% lost\nB --> C %% lost", "A B C"),
            ("flowchart LR\nA[one<br/>two\\nthree]", "one two three"),
            (
                "flowchart LR\nA[incomprehensibilities]",
                "incomprehen</text><text>sibilities",
            ),
            ("mindmap\n  a\n    b\n    ::icon(fa fa-book)", "a b"),
            ("pie\n\"a\" : 42.5", "a 100%"),
        ] {
            assert!(is_drawn(source, shown), "{source}");
        }
    }
}

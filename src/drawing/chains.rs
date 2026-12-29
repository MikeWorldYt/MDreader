//! Writes each arrow of a flowchart on a line of its own. The Mermaid library drops the end of
//! a chain such as `A -->|Yes| B --> C` when one of its arrows has a label.

/// Lines that have no arrows, although their text may look like one.
const OTHER_LINES: &[&str] = &[
    "accDescr",
    "accTitle",
    "class ",
    "classDef ",
    "click ",
    "linkStyle ",
    "style ",
    "subgraph",
    "title",
];

/// Lines that are not a chain, or are not clear, stay as they are.
pub fn split(source: &str) -> String {
    let mut output = String::with_capacity(source.len() * 2);
    let mut is_front_matter = false;
    let mut is_flowchart = None;
    for line in source.lines() {
        let start = line.trim();
        let is_mark = start == "---";
        is_front_matter ^= is_mark;
        let is_content =
            !is_mark && !is_front_matter && !start.is_empty() && !start.starts_with("%%");
        if is_content {
            // The first line names the kind of diagram.
            is_flowchart.get_or_insert_with(|| {
                start.starts_with("flowchart") || start.starts_with("graph")
            });
        }
        let edges = (is_content && is_flowchart == Some(true))
            .then(|| edges(start))
            .flatten();
        output.push_str(edges.as_deref().unwrap_or(line));
        output.push('\n');
    }
    output
}

/// The statements of a line, one for each arrow. `None` when there is no chain to split.
fn edges(line: &str) -> Option<String> {
    let mut output = Vec::new();
    let mut has_chain = false;
    for statement in statements(line)? {
        if OTHER_LINES.iter().any(|word| statement.starts_with(word)) {
            output.push(statement.to_owned());
            continue;
        }
        let (nodes, links) = parts(statement)?;
        if links.len() < 2 {
            output.push(statement.to_owned());
            continue;
        }
        has_chain = true;
        for (pair, link) in nodes.windows(2).zip(links) {
            output.push(format!("{} {link} {}", pair[0], pair[1]));
        }
    }
    has_chain.then(|| output.join("\n"))
}

/// Splits at each `;`, and leaves out the comment.
fn statements(line: &str) -> Option<Vec<&str>> {
    let mut statements = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < line.len() {
        let is_comment = line[at..].starts_with("%%");
        if is_comment || line[at..].starts_with(';') {
            statements.push(line[start..at].trim());
            start = at + 1;
        }
        if is_comment {
            start = line.len();
            break;
        }
        at = skip(line, at)?;
    }
    statements.push(line[start..].trim());
    statements.retain(|statement| !statement.is_empty());
    Some(statements)
}

/// The nodes and the arrows between them, as they are written.
fn parts(statement: &str) -> Option<(Vec<&str>, Vec<&str>)> {
    let mut nodes = Vec::new();
    let mut links = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < statement.len() {
        let Some(end) = link_end(statement, at)? else {
            at = skip(statement, at)?;
            continue;
        };
        nodes.push(statement[start..at].trim());
        links.push(&statement[at..end]);
        start = end;
        at = end;
    }
    nodes.push(statement[start..].trim());
    nodes
        .iter()
        .all(|node| !node.is_empty())
        .then_some((nodes, links))
}

/// The next position outside quotes and brackets. `None` when one is not closed.
fn skip(text: &str, at: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut is_quoted = false;
    for (offset, c) in text[at..].char_indices() {
        match c {
            '"' => is_quoted = !is_quoted,
            _ if is_quoted => {}
            '[' | '(' | '{' => depth += 1,
            // `A>text]` is a shape of its own.
            '>' if depth == 0 && text[..at].ends_with(|c: char| c.is_alphanumeric()) => depth = 1,
            ']' | ')' | '}' => depth = depth.checked_sub(1)?,
            _ => {}
        }
        if depth == 0 && !is_quoted {
            return Some(at + offset + c.len_utf8());
        }
    }
    None
}

/// The end of the arrow at this position, with its label. `Some(None)` when there is no arrow,
/// and `None` when it is not clear where it ends.
fn link_end(text: &str, at: usize) -> Option<Option<usize>> {
    let link = &text[at..];
    let is_after_space = text[..at].ends_with(char::is_whitespace);
    let line = match link.strip_prefix(['x', 'o']) {
        Some(line) if is_after_space => line,
        _ => link.strip_prefix('<').unwrap_or(link),
    };
    let after_line = |line: &str| {
        let rest = if line.starts_with('=') {
            line.trim_start_matches('=')
        } else if line.starts_with('-') {
            line.trim_start_matches(['-', '.'])
        } else {
            line
        };
        line.len() - rest.len()
    };
    let length = after_line(line);
    if length < 2 {
        return Some(None);
    }
    let (written, rest) = line.split_at(length);
    let rest = match head(rest)? {
        Some(rest) => rest,
        None if length > 2 => rest,
        // The label is between two halves of the arrow, as in `-- text -->`.
        None => {
            let mark = if written == "-." { ".-" } else { written };
            let end = find_outside_quotes(rest, mark)?;
            if rest[..end].trim().is_empty() {
                return None;
            }
            let second = rest[end..].trim_start_matches('.');
            let length = after_line(second);
            let after = &second[length..];
            match head(after)? {
                Some(after) => after,
                None if mark == ".-" || length > 2 => after,
                None => return None,
            }
        }
    };
    let rest = match rest.trim_start().strip_prefix('|') {
        Some(label) => &label[find_outside_quotes(label, "|")? + 1..],
        None => rest,
    };
    Some(Some(text.len() - rest.len()))
}

/// What follows the head of an arrow. `Some(None)` when it has none, and `None` when a letter
/// may be a head or the start of a name, as in `--ok`.
fn head(text: &str) -> Option<Option<&str>> {
    if let Some(rest) = text.strip_prefix('>') {
        return Some(Some(rest));
    }
    match text.strip_prefix(['x', 'o']) {
        Some(rest) if rest.starts_with([' ', '\t', '|']) => Some(Some(rest)),
        Some(_) => None,
        None => Some(None),
    }
}

fn find_outside_quotes(text: &str, mark: &str) -> Option<usize> {
    let mut quotes = 0;
    text.char_indices().find_map(|(at, c)| {
        quotes += usize::from(c == '"');
        (quotes % 2 == 0 && text[at..].starts_with(mark)).then_some(at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split_line(line: &str) -> String {
        let output = split(&format!("flowchart LR\n{line}"));
        output["flowchart LR\n".len()..]
            .trim_end()
            .replace('\n', " ; ")
    }

    #[test]
    fn chains_become_one_arrow_per_line() {
        for (line, expected) in [
            ("A -->|Yes| B --> C", "A -->|Yes| B ; B --> C"),
            ("A-->B-->|No|C", "A --> B ; B -->|No| C"),
            (
                "A -- a b --> B == c ==> C -. d .-> D",
                "A -- a b --> B ; B == c ==> C ; C -. d .-> D",
            ),
            (
                "A <--> B x--x C o--o D --- E -.- F",
                "A <--> B ; B x--x C ; C o--o D ; D --- E ; E -.- F",
            ),
            (
                "A & B -->|x| C & D ---> E:::red",
                "A & B -->|x| C & D ; C & D ---> E:::red",
            ),
            (
                "A[\"a --> b\"] --> |\"x | y\"| B{c -- d} --> C>e] --> D[(f)]",
                "A[\"a --> b\"] --> |\"x | y\"| B{c -- d} ; B{c -- d} --> C>e] ; C>e] --> D[(f)]",
            ),
            ("A -->|x > 3 (y)| B --> C", "A -->|x > 3 (y)| B ; B --> C"),
            ("fox-->my-node-->a.b", "fox --> my-node ; my-node --> a.b"),
            (
                "A --> B --> C; D --> E %% F --> G",
                "A --> B ; B --> C ; D --> E",
            ),
        ] {
            assert_eq!(split_line(line), expected);
        }
    }

    #[test]
    fn other_lines_are_left_alone() {
        for line in [
            "A -->|Yes| B",
            "A[a --> b --> c]",
            "A --ok--> B --> C",
            "A --> B --xC",
            "A[open --> B --> C",
            "A] --> B --> C",
            "A -->|open B --> C",
            "A --> --> B",
            "A -- a -- b --> C --> D",
            "subgraph a --> b --> c",
            "%% A --> B --> C",
        ] {
            assert_eq!(split_line(line), line);
        }
        let sequence = "sequenceDiagram\nA-->>B: a --> b --> c\n";
        assert_eq!(split(sequence), sequence);
    }
}

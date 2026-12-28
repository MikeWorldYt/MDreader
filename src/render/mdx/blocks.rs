//! Puts code fences around `import`, `export`, JSX and `{expression}` blocks before parsing,
//! because Markdown would format the text inside them.

use super::MARKER;
use super::brackets::{Brackets, Components, is_blank};
use super::container::indent_of;
use super::fence::Fence;
use super::jsx::Jsx;
use super::raw_html;

pub fn fence_blocks(text: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let brackets = Brackets::count(&lines);
    let mut components = Components::default();
    let mut output = String::with_capacity(text.len() * 9 / 8);
    let mut fence: Option<Fence> = None;
    let mut at_block_start = true;
    let mut index = 0;
    while let Some(&line) = lines.get(index) {
        if fence.as_ref().is_some_and(|open| open.ended_before(line)) {
            fence = None;
            at_block_start = true;
        }
        if let Some(open) = &fence {
            if open.closed_by(line) {
                fence = None;
                at_block_start = true;
            }
        } else if let Some(opened) = Fence::opened_by(line) {
            fence = Some(opened);
        } else if let Some(end) = raw_html::block_end(&lines, index) {
            output.extend(lines[index..end].iter().copied());
            at_block_start = true;
            index = end;
            continue;
        } else if let Some(kind) = at_block_start.then(|| code_kind(line)).flatten() {
            let end = match kind {
                Kind::Module => brackets.module_end(&lines, index),
                Kind::Jsx => components.end(&lines, index),
            };
            push_fenced(&mut output, &lines[index..end]);
            index = end;
            continue;
        } else {
            at_block_start = is_blank(line) || is_heading(line);
        }
        output.push_str(line);
        index += 1;
    }
    output
}

enum Kind {
    Module,
    Jsx,
}

fn code_kind(line: &str) -> Option<Kind> {
    let indent = indent_of(line);
    let content = line.trim_start();
    let module = ["import", "export"]
        .iter()
        .find_map(|keyword| content.strip_prefix(keyword));
    if indent == 0
        && module.is_some_and(|rest| {
            rest.starts_with(|c: char| c.is_whitespace() || matches!(c, '{' | '*' | '"' | '\''))
        })
    {
        return Some(Kind::Module);
    }
    // Deeper lines are an indented code block or belong to a nested list.
    (indent <= 3 && (content.starts_with('{') || starts_with_component(content)))
        .then_some(Kind::Jsx)
}

fn starts_with_component(content: &str) -> bool {
    let Some(tag) = content.strip_prefix('<') else {
        return false;
    };
    let tag = tag.strip_prefix('/').unwrap_or(tag);
    let after_name = tag.trim_start_matches(|c: char| {
        c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '$' | '-')
    });
    // Anything else after the name means an address such as <Https://example.com>.
    let name_ends = after_name.is_empty()
        || after_name.starts_with(|c: char| c.is_whitespace() || matches!(c, '/' | '>'));
    // Left as text, the last line of a tag such as `<motion.div` could become a quote.
    let has_dotted_name = tag[..tag.len() - after_name.len()].contains('.');
    if has_dotted_name && name_ends {
        let is_open = Jsx::scan(content, 0..content.len(), &[])
            .end_of(0)
            .is_none();
        return is_open || tag.starts_with(|c: char| c.is_ascii_uppercase());
    }
    tag.starts_with('>') || (tag.starts_with(|c: char| c.is_ascii_uppercase()) && name_ends)
}

fn is_heading(line: &str) -> bool {
    let text = line.trim_start_matches('#');
    (1..=6).contains(&(line.len() - text.len())) && text.starts_with([' ', '\t'])
}

fn push_fenced(output: &mut String, lines: &[&str]) {
    let longest_run = lines
        .iter()
        .flat_map(|line| line.split(|c| c != '`'))
        .map(str::len)
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(3.max(longest_run + 1));
    // Keeps a block that belongs to a list item inside that item.
    let indent = lines
        .iter()
        .filter(|line| !is_blank(line))
        .map(|line| indent_of(line))
        .min()
        .unwrap_or(0);
    let indent = " ".repeat(indent);
    output.push_str(&format!("{indent}{fence}{MARKER}\n"));
    output.extend(lines.iter().copied());
    if !output.ends_with('\n') {
        output.push('\n');
    }
    output.push_str(&format!("{indent}{fence}\n"));
}

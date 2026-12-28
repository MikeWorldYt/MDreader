//! Finds where a code block ends. `import` and `export` blocks may contain blank lines, so
//! their brackets are counted.

pub fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

pub fn next_blank(lines: &[&str], start: usize) -> usize {
    (start..lines.len())
        .find(|&index| is_blank(lines[index]))
        .unwrap_or(lines.len())
}

/// Bracket depth before each line, and the lowest depth at any later blank line or the end.
/// Counted once, so that many unbalanced blocks do not take quadratic time.
pub struct Brackets {
    depth: Vec<isize>,
    lowest_ahead: Vec<isize>,
}

impl Brackets {
    pub fn count(lines: &[&str]) -> Self {
        let mut depth = Vec::with_capacity(lines.len() + 1);
        let mut current = 0;
        for line in lines {
            depth.push(current);
            for byte in line.bytes() {
                match byte {
                    b'(' | b'[' | b'{' => current += 1,
                    b')' | b']' | b'}' => current -= 1,
                    _ => {}
                }
            }
        }
        depth.push(current);
        let mut lowest_ahead = depth.clone();
        for index in (0..lines.len()).rev() {
            let ahead = lowest_ahead[index + 1];
            lowest_ahead[index] = if is_blank(lines[index]) {
                ahead.min(depth[index])
            } else {
                ahead
            };
        }
        Self {
            depth,
            lowest_ahead,
        }
    }

    /// First blank line with balanced brackets, or the first one if they never balance,
    /// so that a bracket inside a string does not turn the rest of the file into code.
    pub fn module_end(&self, lines: &[&str], start: usize) -> usize {
        let base = self.depth[start];
        if self.lowest_ahead[start] > base {
            return next_blank(lines, start);
        }
        (start..lines.len())
            .find(|&index| is_blank(lines[index]) && self.depth[index] <= base)
            .unwrap_or(lines.len())
    }
}

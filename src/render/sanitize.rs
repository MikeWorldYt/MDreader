//! Removes everything active from HTML. Must be the last step before the page shell,
//! because Markdown files are untrusted and may contain raw HTML.

use ammonia::Builder;

use super::nesting;

/// Returns `None` when the HTML is nested too deeply to be parsed in reasonable time.
pub fn clean(html: &str) -> Option<String> {
    let builder = Builder::default();
    let balanced = nesting::balance(html, &builder.clone_tags())?;
    Some(builder.clean(&balanced).to_string())
}

//! Starts other programs for links the user clicked: a new MDreader window for a note, and
//! the default browser or mail program for a web address.

use std::path::Path;
use std::process::Command;
use std::{env, io};

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use url::Url;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

/// The only schemes that may reach the shell. Others can start any program.
pub const WEB_SCHEMES: &[&str] = &["http", "https", "mailto"];

/// Some mail programs also accept others, such as one that attaches a local file.
const MAIL_FIELDS: &[&str] = &["subject", "body", "cc", "bcc"];

/// `Url` leaves these in `mailto:`, where they could end the quoted argument of a program.
const UNSAFE_IN_ARGUMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'<')
    .add(b'>')
    .add(b'\\')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

/// `note` must already be validated.
pub fn open_note(note: &Path) -> io::Result<()> {
    Command::new(env::current_exe()?).arg(note).spawn()?;
    Ok(())
}

pub fn open_web(url: &Url) -> io::Result<()> {
    let address = HSTRING::from(argument(url).ok_or(io::ErrorKind::Unsupported)?);
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &address,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Values up to 32 are error codes.
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn argument(url: &Url) -> Option<String> {
    WEB_SCHEMES
        .contains(&url.scheme())
        .then(|| utf8_percent_encode(mail_or_web(url).as_str(), UNSAFE_IN_ARGUMENT).to_string())
}

/// Keeps only the known fields of a mail address.
fn mail_or_web(url: &Url) -> Url {
    let mut url = url.clone();
    if url.scheme() != "mailto" {
        return url;
    }
    let mut query = url.query().unwrap_or_default().to_owned();
    if let Some(fragment) = url.fragment() {
        // Mail programs may read on after a `#`, so it is checked as part of the query.
        query.push_str("%23");
        query.push_str(fragment);
    }
    let is_known = |field: &&str| {
        let name = field.split('=').next().unwrap_or_default();
        MAIL_FIELDS
            .iter()
            .any(|known| name.eq_ignore_ascii_case(known))
    };
    let fields: Vec<_> = query.split('&').filter(is_known).collect();
    url.set_query((!fields.is_empty()).then(|| fields.join("&")).as_deref());
    url.set_fragment(None);
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argument_for(url: &str) -> Option<String> {
        argument(&Url::parse(url).expect("valid address"))
    }

    #[test]
    fn only_web_addresses_reach_the_shell() {
        for url in [
            "file:///C:/Windows/notepad.exe",
            "ms-settings:",
            "javascript:alert(1)",
            "search-ms:query=x",
            "c:/windows/notepad.exe",
            "mdreader://localhost/",
        ] {
            assert_eq!(argument_for(url), None, "{url}");
        }
    }

    #[test]
    fn mail_links_keep_only_harmless_fields() {
        for (written, passed) in [
            ("mailto:a@b.c", "mailto:a@b.c"),
            (
                "mailto:a@b.c?Subject=x&cc=d@e.f&bcc=g&body=1%0A2",
                "mailto:a@b.c?Subject=x&cc=d@e.f&bcc=g&body=1%0A2",
            ),
            (
                "mailto:a@b.c?attach=C:/a.txt&subject=x&%61ttachment=y&from=z",
                "mailto:a@b.c?subject=x",
            ),
            ("mailto:a@b.c?attach=C:/a.txt", "mailto:a@b.c"),
            (
                "mailto:a@b.c?subject=#5&attach=x",
                "mailto:a@b.c?subject=%235",
            ),
            ("mailto:a@b.c#&attach=x", "mailto:a@b.c"),
        ] {
            assert_eq!(argument_for(written).as_deref(), Some(passed));
        }
        let web = "https://example.com/?attach=x#&attach=y";
        assert_eq!(argument_for(web).as_deref(), Some(web));
    }

    #[test]
    fn an_address_cannot_end_its_argument() {
        assert_eq!(
            argument_for("mailto:a@b.c?subject=x\" /run \"y").as_deref(),
            Some("mailto:a@b.c?subject=x%22%20/run%20%22y")
        );
        assert_eq!(
            argument_for("https://example.com/a\"b?c=\"d#\"e%20f&g").as_deref(),
            Some("https://example.com/a%22b?c=%22d#%22e%20f&g")
        );
    }
}

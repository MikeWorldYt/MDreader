//! Embeds the icon and the version details that Explorer and "Open with" show, and asks
//! Windows for the version of its controls that has message boxes with custom buttons.

use std::io;

const CONTROLS: &str = "type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' \
    processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'";

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // For the tests too: without it no program with such a message box starts.
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:{CONTROLS}");
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        // Windows shows the description as the name of the program.
        .set("FileDescription", "MDreader")
        .set("ProductName", "MDreader")
        .set("OriginalFilename", "mdreader.exe")
        .compile()
}

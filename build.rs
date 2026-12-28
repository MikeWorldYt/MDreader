//! Embeds the icon and the version details that Explorer and "Open with" show.

use std::io;

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        // Windows shows the description as the name of the program.
        .set("FileDescription", "MDreader")
        .set("ProductName", "MDreader")
        .set("OriginalFilename", "mdreader.exe")
        .compile()
}

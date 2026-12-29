# MDreader

A small viewer and editor for `.md` and `.mdx` files on Windows 10. One file, one window, like Notepad: no tabs, no recent files, no restored sessions.

- CommonMark, tables, task lists, footnotes, GitHub alerts, front matter and local images.
- LaTeX formulas (`$...$`, `$$...$$`, `math` blocks) and Mermaid diagrams, drawn without JavaScript. What is not supported is shown as code.
- MDX components are shown as code and never run.
- `Ctrl+E` switches to the plain text and back. Saving keeps the encoding and the line endings of the file, and unsaved text is never closed without asking.
- Documents are untrusted: no scripts, and nothing is loaded from the network.

Keys: `Ctrl+E` edit or view, `Ctrl+S` save, `Ctrl+O` open, `F5` reload, `Ctrl+F` find, `Ctrl+P` print, `Ctrl+W` close. The theme follows Windows.

| Markdown | MDX |
|---|---|
| ![A Markdown file with headings, footnotes and alerts](docs/screenshots/markdown.png) | ![An MDX file with its code shown, not run](docs/screenshots/mdx.png) |

## Build

Needs Rust 1.92 or later with the MSVC tools and a Windows SDK. Running it needs the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), which most Windows 10 PCs already have.

```powershell
cargo build --release
```

## Install

In PowerShell, from the project folder. No administrator rights are needed.

```powershell
$folder = "$env:LOCALAPPDATA\Programs\MDreader"
New-Item -ItemType Directory -Force $folder
Copy-Item target\release\mdreader.exe $folder
& "$folder\mdreader.exe" --register
```

`--register` adds MDreader to the "Open with" list of both file types, for the current user only. If you move the program later, run it again.

Windows lets only you choose the default program. Do this once for a `.md` file and once for a `.mdx` file:

1. Right click the file > **Open with** > **Choose another app**.
2. Select **MDreader** and tick **Always use this app**.
3. Press **OK**.

To update, close every MDreader window and copy the new `mdreader.exe` over the old one.

## Uninstall

Close every MDreader window first.

```powershell
$folder = "$env:LOCALAPPDATA\Programs\MDreader"
$result = Start-Process "$folder\mdreader.exe" --unregister -Wait -PassThru
if ($result.ExitCode -eq 0) {
    Remove-Item -Recurse $folder
    Remove-Item -Recurse "$env:LOCALAPPDATA\MDreader"
}
```

If MDreader reports an error, nothing is deleted: run the same commands again.

The last folder holds the data of WebView2. If MDreader was the default program, choose another one the next time you open a file.

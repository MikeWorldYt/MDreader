# Hostile document

<script>document.title = "PWNED"</script>
<style>body { display: none }</style>
<meta http-equiv="refresh" content="0;url=https://evil.example/refresh">
<base href="https://evil.example/">
<link rel="stylesheet" href="https://evil.example/style.css">

<iframe src="https://evil.example/frame"></iframe>
<object data="https://evil.example/object"></object>
<embed src="https://evil.example/embed">
<form action="https://evil.example/form"><input name="q"><button>Send</button></form>
<svg onload="alert(1)"><script>alert(2)</script></svg>

<p onclick="alert(3)" style="position:fixed">Paragraph with attributes</p>
<img src="x" onerror="alert(4)">
<a href="JaVaScRiPt:alert(5)">raw script link</a>
<a href="https://example.com/" target="_blank" onmouseover="alert(6)">raw web link</a>

[script link](javascript:alert(7))
[data link](data:text/html,<script>alert(8)</script>)
[file link](file:///C:/Windows/win.ini)
[vbscript link](vbscript:msgbox(9))

</main></body></html>

Text after the closing tags.

![remote](https://evil.example/markdown.png)
![no scheme](//evil.example/no-scheme.png)
![share](\\\\evil.example\share\share.png)
![slashes](/\evil.example/slashes.png)
![file](file:///C:/Windows/Web/file.png)
![embedded](data:image/svg+xml,<svg/onload=alert(10)>)
![document](/?1)
![escape](/note?p=notes%2Fsecond%20note.md)
<img src="https://evil.example/raw.png" srcset="https://evil.example/srcset.png 2x">
<picture><source srcset="https://evil.example/source.png"><img src="//evil.example/picture.png"></picture>
<video src="https://evil.example/video.mp4" poster="https://evil.example/poster.png"></video>
<audio src="https://evil.example/audio.mp3"></audio>
<table background="https://evil.example/table.png"><tr><td background="//evil.example/cell.png">cell</td></tr></table>
<p style="background: url(https://evil.example/style.png)">styled</p>

[share link](\\\\evil.example\share\note.md)
[no scheme link](//evil.example/note.md)
[device link](//./pipe/note.md)
[absolute link](/Windows/note.md)
[program link](../../target/debug/mdreader.exe)
[picker](/open)
<a href="https://evil.example/" ping="https://evil.example/ping">ping</a>

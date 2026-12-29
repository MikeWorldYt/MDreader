# Links and images

## Notes

- [Note with a space](notes/second%20note.md)
- [The same with angle brackets](<notes/second note.md#top>)
- [Written with a backslash](notes\second%20note.md)
- <a href="sample.mdx">Raw HTML link</a>
- [Missing note](notes/missing.md)

## Web

- [With a title](https://example.com/ "Example site"), [without one](https://example.com/a?b=c)
- <https://example.com/autolink> and <someone@example.com>
- [Heading on this page](#images)

## Images

![Blue rectangle with a white circle](images/photo.png)

![Diagram](images/diagram.svg) ![Año nuevo](images/año%20nuevo.jpg)

![Wide](./images/../images/wide.webp)

<img src="images/photo.png" width="120" alt="Small copy">

## Not shown

- Missing: ![A missing picture](images/missing.png)
- Remote: ![A remote picture](https://example.com/picture.png)
- Without a description: ![](images/missing.png)
- Not an image: ![A text file](basic.md)
- Raw HTML: <img src="https://example.com/raw.png" alt="A raw remote picture">

These have no target: [a document](report.pdf), [a folder](images/), [a drive](C:\notes.md).

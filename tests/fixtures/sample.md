---
title: Backup guide
author: Ana Muñoz
tags: [backup, windows]
---

# Backup guide

This guide explains how to copy a project folder to a second disk. It is written for
**Windows 10** and needs no extra tools. See [Restore](#restore) for the way back, or the
[checklist](#checklist) for a short version.

## Before you start

You need about twice the size of the project in free space.[^space] Use `robocopy`, because
~~`xcopy`~~ skips long paths.[^paths]

> [!NOTE]
> The first copy is slow. Later copies only move what changed.

> [!TIP]
> Run the copy at night with *Task Scheduler*.

> [!IMPORTANT]
> Close the editor first, so that no file is locked.

> [!WARNING]
> `/MIR` deletes files at the destination that no longer exist at the source.

> [!CAUTION]
> Never swap source and destination. You would overwrite the project with the old copy.

## Copy

1. Open a terminal.
2. Go to the parent folder.
3. Run the command:

   ```powershell
   robocopy "A:\Projects\Notes" "B:\Backup\Notes" /MIR /R:2 /W:5 /LOG:"B:\Backup\notes.log"
   ```

### Options

| Option | Meaning | Default | Needed |
|:-------|:--------|--------:|:------:|
| `/MIR` | Mirror the folder tree | off | yes |
| `/R:n` | Retries for each failed file | 1000000 | no |
| `/W:n` | Seconds between retries | 30 | no |
| `/LOG:file` | Write the result to a file | none | no |

### Exit codes

| Code | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 16 |
|---|---|---|---|---|---|---|---|---|---|---|
| Meaning | NothingToCopy | FilesCopied | ExtraFiles | CopiedAndExtra | Mismatched | CopiedAndMismatched | ExtraAndMismatched | AllThree | SomeFailed | FatalError |

## Restore

Run the same command with the paths the other way round:

> The copy is only as good as the last time you restored it.
>
> > Test it once a month.

### Options

The options are the same as in [Copy](#options), but leave out `/MIR`.

## Checklist

- [x] Free space checked
- [x] Editor closed
- [ ] Copy finished
  - [ ] Log has no errors
  - [ ] One file opened from the copy
- [ ] Next copy scheduled

<details>
<summary>Why not a cloud folder?</summary>

A cloud folder is *synchronised*, not backed up: a deleted file disappears everywhere.

</details>

## Growth

The free space needed after $n$ months is $s_n = s_0 (1 + r)^n$, where $r$ is the monthly growth.
A disk of $80 to $120 lasts for

$$
n = \frac{\ln(c / s_0)}{\ln(1 + r)}, \qquad c = \text{capacity}
$$

```math
\begin{pmatrix} s_1 \\ s_2 \end{pmatrix} =
\begin{pmatrix} 1 + r & 0 \\ 0 & 1 + r \end{pmatrix}
\begin{pmatrix} s_0 \\ s_1 \end{pmatrix},
\qquad
f(x) = \begin{cases} x^2 & x \ge 0 \\ -x & x < 0 \end{cases}
```

A formula that is not supported stays as code: $\unknowncommand{x}$.

## Diagrams

### Flowchart

```mermaid
flowchart TD
    A[Start] --> B{Disk connected?}
    B -->|Yes| C[Copy new files]
    B -->|No| D[Connect the disk]
    D --> B
    C --> E[(Backup)]
    C --> F[Write the log]
```

### Sequence

```mermaid
sequenceDiagram
    participant U as User
    participant R as robocopy
    participant D as Disk
    U->>R: Start the copy
    loop Each file
        R->>D: Write
        D-->>R: Done
    end
    R-->>U: Exit code
```

### Class

```mermaid
classDiagram
    class Copy {
        +String source
        +String target
        +run() int
    }
    class Mirror {
        +bool purge
    }
    Copy <|-- Mirror
    Copy --> Log : writes
```

### State

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Copying : start
    Copying --> Idle : done
    Copying --> Failed : error
    Failed --> Copying : retry
    Failed --> [*]
```

### Entities

```mermaid
erDiagram
    PROJECT ||--o{ COPY : has
    COPY ||--|{ FILE : contains
    PROJECT {
        string name
        string path
    }
```

### Plan

```mermaid
gantt
    title Backup plan
    dateFormat YYYY-MM-DD
    section Setup
    Buy a disk      :done, a1, 2026-01-05, 3d
    First copy      :active, a2, after a1, 2d
    section Routine
    Weekly copies   :a3, after a2, 14d
    Restore test    :crit, after a3, 1d
```

### Space

```mermaid
pie title Space by type
    "Images" : 45
    "Video" : 30
    "Documents" : 15
    "Other" : 10
```

A diagram that is not supported stays as code:

```mermaid
notADiagram
    A --> B
```

---

Written in Málaga, reviewed in Kraków. 日本語 and emoji 🚀 also work.

[^paths]: Paths over 260 characters.
[^space]: One copy of the project, plus room for the log and for growth.

    A project with many small files needs more, because of the cluster size.

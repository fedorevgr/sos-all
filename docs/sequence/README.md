# docs

Design notes and protocol documentation. Code goes in `module/` and `cli/`;
nothing here is executable.

| Document | What it answers |
|---|---|
| `image-upload.md` | How one 32768-byte frame goes from a renderer to the panel: the sequence, where the time goes, and the failure paths. |
| `time-sync.md` | How the host sets the panel's clock: the command sequence, payload layout, and what each reference implementation does. |
| `display-modes.md` | Pages (clock vs image), flash persistence, animation limits, flash-wear risk, and the unresolved panel geometry. |
| `reference-diff.md` | Where this project differs from the one public implementation that targets this exact keyboard model: panel size, one byte of IMAGE_CFG, the static-frame delay byte. |

## Diagram format

The sequence diagrams are Mermaid inside fenced code blocks, because they live
next to the code that implements them and they diff like text. GitHub renders
them as-is. For anything that needs a picture -- an explanatory note (РПЗ), a
slide, a printed appendix -- export them:

    npx -y @mermaid-js/mermaid-cli -i docs/image-upload.md -o image-upload.png

VS Code needs the "Markdown Preview Mermaid Support" extension to preview them
locally.

## Style

- A diagram states what the *code* does. Where a step is unverified on hardware,
  or comes from a third party's reverse engineering rather than this project's
  own traffic, it says so.
- Byte values are attributed to `module/protocol.h` or to a named public source,
  never asserted from memory.

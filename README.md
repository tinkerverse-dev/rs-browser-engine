# rs-browser-engine

[![CI](https://github.com/tinkerverse-dev/rs-browser-engine/actions/workflows/ci.yml/badge.svg)](https://github.com/tinkerverse-dev/rs-browser-engine/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

A self-contained toy web browser rendering engine written in pure Rust (`std` only, zero external crates). Inspired by Matt Brubeck's Robinson architecture, it implements the full rendering pipeline from HTML and CSS parsing through style cascade, block/inline box layout, display-list generation, and software rasterization to PPM (`P6`/`P3`) and ASCII art.

## Architecture

```text
  HTML source                  CSS stylesheet
       |                             |
       v                             v
  src/html.rs                   src/css.rs
  Recursive parser,             Universal (*), compound &
  entity decoding               descendant selectors,
  (&amp;, &#65;, &#x41;)        shorthands, rgb()/rgba()
       |                             |
       v                             |
  src/dom.rs (DOM Tree)              |
       |                             |
       +-------------+---------------+
                     v
               src/style.rs
               Specificity (id, class, tag) cascade + inheritance
                     |
                     v
               src/layout.rs
               Box Model, margin: auto, vertical margin collapse,
               anonymous block wrapping, display: none pruning
                     |
                     v
               src/painter.rs
               DisplayList -> RGBA Canvas (alpha blend + 5x7 font)
               -> PPM (P6 / P3) & ASCII art
```

## Module Layout

- `src/dom.rs`: DOM `Node`/`ElementData` structures and `get_element_by_id` / `get_elements_by_tag_name` / `get_elements_by_class_name` queries
- `src/html.rs`: Fault-tolerant HTML parser with open-tag recovery, comments, void/self-closing tags, and named/decimal/hex entity decoding
- `src/css.rs`: CSS parser supporting `*`, compound/descendant selectors, specificity sorting, `margin`/`padding`/`border` shorthands, and hex/named/`rgb()`/`rgba()` colors
- `src/style.rs`: Cascade resolver and inherited property propagation (`color`, `font-size`, `text-align`)
- `src/layout.rs`: CSS Box Model solver, `margin: auto` centering, vertical sibling margin collapsing, and anonymous block generation
- `src/painter.rs`: `DisplayCommand` builder, alpha-blending `Canvas`, 5x7 bitmap font (`A-Z`, `0-9`, punctuation), PPM (`P6`/`P3`), and ASCII exporter
- `src/lib.rs` & `src/main.rs`: One-call `render(html, css, w, h)` facade and CLI demo
- `tests/integration.rs`: End-to-end DOM, cascade, layout, and rasterizer tests

## Usage

```sh
cargo run
cargo run -- render.ppm
```

## Verification

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --verbose
```

## Design Trade-offs

- **Block-first layout model**: Block boxes follow the CSS 2.1 horizontal width/margin equation and sibling vertical margin collapsing, while inline elements stack inside anonymous block wrappers without line-breaking or inline-flow wrapping.
- **Fault-tolerant parsing without full HTML5 tree construction**: Unclosed tags unwind to matching open ancestors and unknown CSS rules skip to the next block boundary, prioritizing predictable recovery over full WHATWG adoption-agency semantics.
- **Bitmap 5x7 rasterizer**: Using an embedded 5x7 ASCII font keeps dependencies at zero and produces deterministic pixel buffers across macOS and Linux.

## License

MIT License. See [LICENSE](LICENSE).

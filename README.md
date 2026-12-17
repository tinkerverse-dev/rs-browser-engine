# rs-browser-engine

A self-contained toy web browser rendering engine written in pure Rust (`std` only). It parses HTML documents into a DOM tree, parses CSS rules with compound and descendant selectors, computes cascaded and inherited styles, constructs block layout boxes with vertical margin collapsing and `margin: auto` centering, and paints text and boxes onto an RGBA software canvas with PPM (`P6`/`P3`) and ASCII output.

## Pipeline Stages

1. **HTML Parser (`src/html.rs`)**: Recursive parser with attribute decoding, comment stripping, void tags, and entity unescaping (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`).
2. **DOM Tree (`src/dom.rs`)**: Query helpers (`get_element_by_id`, `get_elements_by_tag_name`, `get_elements_by_class_name`).
3. **CSS & Style (`src/css.rs`, `src/style.rs`)**: Compound/descendant selectors, specificity `(id, class, tag)`, shorthand expansion (`margin`, `padding`, `border`), and property inheritance.
4. **Layout (`src/layout.rs`)**: Box Model geometry, `margin: auto` centering, and vertical sibling margin collapsing.
5. **Rasterizer (`src/painter.rs`)**: 5x7 bitmap font glyphs, `DisplayList`, RGBA `Canvas`, PPM export, and ASCII preview.

## Running and Testing

```sh
cargo run
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --verbose
```

## License

MIT

pub mod css;
pub mod dom;
pub mod html;
pub mod layout;
pub mod painter;
pub mod style;

use css::parse_css;
use html::parse_html;
use layout::{layout_tree, Dimensions, Rect};
use painter::{build_display_list, Canvas};
use style::style_tree;

/// Renders HTML + CSS onto an RGBA software canvas of size `width x height`.
pub fn render(html: &str, css: &str, width: usize, height: usize) -> Canvas {
    let dom = parse_html(html);
    let sheet = parse_css(css);
    let styled = style_tree(&dom, &sheet);
    let viewport = Dimensions {
        content: Rect {
            x: 0.0,
            y: 0.0,
            width: width as f32,
            height: height as f32,
        },
        ..Dimensions::default()
    };
    let mut canvas = Canvas::new(width, height);
    if let Some(layout) = layout_tree(&styled, viewport) {
        let display_list = build_display_list(&layout);
        canvas.paint(&display_list);
    }
    canvas
}

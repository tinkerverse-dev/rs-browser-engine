use crate::css::{Unit, Value};
use crate::style::{Display, StyledNode};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn expanded_by(self, edge: EdgeSizes) -> Rect {
        Rect {
            x: self.x - edge.left,
            y: self.y - edge.top,
            width: self.width + edge.left + edge.right,
            height: self.height + edge.top + edge.bottom,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EdgeSizes {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Dimensions {
    pub content: Rect,
    pub padding: EdgeSizes,
    pub border: EdgeSizes,
    pub margin: EdgeSizes,
}

impl Dimensions {
    pub fn padding_box(self) -> Rect {
        self.content.expanded_by(self.padding)
    }

    pub fn border_box(self) -> Rect {
        self.padding_box().expanded_by(self.border)
    }

    pub fn margin_box(self) -> Rect {
        self.border_box().expanded_by(self.margin)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum BoxType<'a> {
    BlockNode(&'a StyledNode<'a>),
    InlineNode(&'a StyledNode<'a>),
    AnonymousBlock,
}

pub struct LayoutBox<'a> {
    pub dimensions: Dimensions,
    pub box_type: BoxType<'a>,
    pub children: Vec<LayoutBox<'a>>,
}

impl<'a> LayoutBox<'a> {
    fn new(box_type: BoxType<'a>) -> Self {
        Self {
            dimensions: Dimensions::default(),
            box_type,
            children: Vec::new(),
        }
    }

    fn style_node(&self) -> Option<&'a StyledNode<'a>> {
        match self.box_type {
            BoxType::BlockNode(n) | BoxType::InlineNode(n) => Some(n),
            BoxType::AnonymousBlock => None,
        }
    }
}

pub fn build_layout_tree<'a>(style_node: &'a StyledNode<'a>) -> Option<LayoutBox<'a>> {
    if style_node.display() == Display::None {
        return None;
    }
    let box_type = match style_node.display() {
        Display::Block => BoxType::BlockNode(style_node),
        Display::Inline => BoxType::InlineNode(style_node),
        Display::None => return None,
    };
    let mut root = LayoutBox::new(box_type);
    for child in &style_node.children {
        match child.display() {
            Display::Block => {
                if let Some(child_box) = build_layout_tree(child) {
                    root.children.push(child_box);
                }
            }
            Display::Inline => {
                if let Some(child_box) = build_layout_tree(child) {
                    if let Some(last) = root.children.last_mut() {
                        if matches!(last.box_type, BoxType::AnonymousBlock) {
                            last.children.push(child_box);
                            continue;
                        }
                    }
                    let mut anon = LayoutBox::new(BoxType::AnonymousBlock);
                    anon.children.push(child_box);
                    root.children.push(anon);
                }
            }
            Display::None => {}
        }
    }
    Some(root)
}

pub fn layout_tree<'a>(
    node: &'a StyledNode<'a>,
    mut containing_block: Dimensions,
) -> Option<LayoutBox<'a>> {
    containing_block.content.height = 0.0;
    let mut root = build_layout_tree(node)?;
    layout_box(&mut root, containing_block);
    Some(root)
}

fn layout_box(layout_box: &mut LayoutBox<'_>, containing_block: Dimensions) {
    match layout_box.box_type {
        BoxType::BlockNode(_) => layout_block(layout_box, containing_block),
        BoxType::InlineNode(style) => {
            layout_box.dimensions.content.x = containing_block.content.x;
            layout_box.dimensions.content.y = containing_block.content.y;
            layout_box.dimensions.content.width = containing_block.content.width;
            if layout_box.children.is_empty() {
                let text_len = style.node.text_content().trim().len() as f32;
                layout_box.dimensions.content.height = if text_len > 0.0 { 16.0 } else { 0.0 };
            } else {
                let mut y = containing_block.content.y;
                let mut total_h = 0.0;
                for child in &mut layout_box.children {
                    let mut child_cb = containing_block;
                    child_cb.content.y = y;
                    child_cb.content.height = 0.0;
                    self::layout_box(child, child_cb);
                    let h = child.dimensions.margin_box().height;
                    y += h;
                    total_h += h;
                }
                layout_box.dimensions.content.height = total_h;
            }
        }
        BoxType::AnonymousBlock => {
            layout_box.dimensions.content.x = containing_block.content.x;
            layout_box.dimensions.content.y =
                containing_block.content.y + containing_block.content.height;
            layout_box.dimensions.content.width = containing_block.content.width;
            let mut y = layout_box.dimensions.content.y;
            let mut total_h = 0.0;
            for child in &mut layout_box.children {
                let mut child_cb = containing_block;
                child_cb.content.y = y;
                child_cb.content.height = 0.0;
                self::layout_box(child, child_cb);
                let h = child.dimensions.margin_box().height;
                y += h;
                total_h += h;
            }
            layout_box.dimensions.content.height = total_h;
        }
    }
}

fn collapse_vertical_margins(prev_bottom: f32, next_top: f32) -> f32 {
    if prev_bottom >= 0.0 && next_top >= 0.0 {
        prev_bottom.min(next_top)
    } else if prev_bottom < 0.0 && next_top < 0.0 {
        prev_bottom.max(next_top)
    } else {
        0.0
    }
}

fn layout_block(b: &mut LayoutBox<'_>, containing_block: Dimensions) {
    let style = b.style_node().expect("block must carry style node");
    let zero = Value::Length(0.0, Unit::Px);
    let auto = Value::Keyword("auto".to_string());

    let width_val = style
        .value("width")
        .cloned()
        .unwrap_or_else(|| auto.clone());
    let mut margin_left = style.lookup("margin-left", "margin", &zero);
    let mut margin_right = style.lookup("margin-right", "margin", &zero);

    let padding_left = style.lookup("padding-left", "padding", &zero).to_px();
    let padding_right = style.lookup("padding-right", "padding", &zero).to_px();
    let border_left = style
        .lookup("border-left-width", "border-width", &zero)
        .to_px();
    let border_right = style
        .lookup("border-right-width", "border-width", &zero)
        .to_px();

    let fixed_extra = padding_left + padding_right + border_left + border_right;
    let total = margin_left.to_px() + margin_right.to_px() + fixed_extra + width_val.to_px();

    if width_val != auto && total > containing_block.content.width {
        if margin_left == auto {
            margin_left = zero.clone();
        }
        if margin_right == auto {
            margin_right = zero.clone();
        }
    }

    let underflow = containing_block.content.width - total;
    let (width, ml, mr) = match (width_val == auto, margin_left == auto, margin_right == auto) {
        (false, false, false) => (
            width_val.to_px(),
            margin_left.to_px(),
            margin_right.to_px() + underflow,
        ),
        (false, false, true) => (width_val.to_px(), margin_left.to_px(), underflow.max(0.0)),
        (false, true, false) => (width_val.to_px(), underflow.max(0.0), margin_right.to_px()),
        (false, true, true) => (
            width_val.to_px(),
            (underflow / 2.0).max(0.0),
            (underflow / 2.0).max(0.0),
        ),
        (true, _, _) => {
            let l = if margin_left == auto {
                0.0
            } else {
                margin_left.to_px()
            };
            let r = if margin_right == auto {
                0.0
            } else {
                margin_right.to_px()
            };
            let w = (containing_block.content.width - l - r - fixed_extra).max(0.0);
            (w, l, r)
        }
    };

    let d = &mut b.dimensions;
    d.padding.left = padding_left;
    d.padding.right = padding_right;
    d.padding.top = style.lookup("padding-top", "padding", &zero).to_px();
    d.padding.bottom = style.lookup("padding-bottom", "padding", &zero).to_px();
    d.border.left = border_left;
    d.border.right = border_right;
    d.border.top = style
        .lookup("border-top-width", "border-width", &zero)
        .to_px();
    d.border.bottom = style
        .lookup("border-bottom-width", "border-width", &zero)
        .to_px();
    d.margin.left = ml;
    d.margin.right = mr;
    d.margin.top = style.lookup("margin-top", "margin", &zero).to_px();
    d.margin.bottom = style.lookup("margin-bottom", "margin", &zero).to_px();

    d.content.width = width;
    d.content.x = containing_block.content.x + d.margin.left + d.border.left + d.padding.left;
    d.content.y = containing_block.content.y
        + containing_block.content.height
        + d.margin.top
        + d.border.top
        + d.padding.top;

    let mut prev_bottom_margin: Option<f32> = None;
    let mut cursor_y = 0.0f32;
    let content_x = d.content.x;
    let content_y = d.content.y;
    let content_w = d.content.width;

    for child in &mut b.children {
        let child_top_margin = child
            .style_node()
            .map(|s| s.lookup("margin-top", "margin", &zero).to_px())
            .unwrap_or(0.0);

        let collapse_overlap = match prev_bottom_margin {
            Some(prev_b) => collapse_vertical_margins(prev_b, child_top_margin),
            None => 0.0,
        };
        cursor_y -= collapse_overlap;

        let cb = Dimensions {
            content: Rect {
                x: content_x,
                y: content_y,
                width: content_w,
                height: cursor_y,
            },
            ..Dimensions::default()
        };

        self::layout_box(child, cb);
        let child_margin_box_h = child.dimensions.margin_box().height;
        cursor_y += child_margin_box_h;
        prev_bottom_margin = if matches!(child.box_type, BoxType::BlockNode(_)) {
            Some(child.dimensions.margin.bottom)
        } else {
            None
        };
    }

    b.dimensions.content.height = match style.value("height") {
        Some(v) if *v != auto => v.to_px(),
        _ => cursor_y,
    };
}

#[cfg(test)]
mod tests {
    use super::{layout_tree, BoxType, Dimensions, EdgeSizes, Rect};
    use crate::css::parse_css;
    use crate::html::parse_html;
    use crate::style::style_tree;

    fn viewport(w: f32, h: f32) -> Dimensions {
        Dimensions {
            content: Rect {
                x: 0.0,
                y: 0.0,
                width: w,
                height: h,
            },
            ..Dimensions::default()
        }
    }

    #[test]
    fn box_model_expansion_computes_padding_border_and_margin_boxes() {
        let d = Dimensions {
            content: Rect {
                x: 10.0,
                y: 20.0,
                width: 100.0,
                height: 50.0,
            },
            padding: EdgeSizes {
                left: 4.0,
                right: 4.0,
                top: 2.0,
                bottom: 2.0,
            },
            border: EdgeSizes {
                left: 1.0,
                right: 1.0,
                top: 1.0,
                bottom: 1.0,
            },
            margin: EdgeSizes {
                left: 5.0,
                right: 5.0,
                top: 3.0,
                bottom: 3.0,
            },
        };
        assert_eq!(d.padding_box().width, 108.0);
        assert_eq!(d.border_box().width, 110.0);
        assert_eq!(d.margin_box().width, 120.0);
        assert_eq!(d.margin_box().x, 0.0);
    }

    #[test]
    fn groups_adjacent_inlines_in_anonymous_block_and_omits_display_none() {
        let dom = parse_html(
            r#"<div id="root"><span>one</span><span>two</span><div class="off">hidden</div><p>blk</p></div>"#,
        );
        let sheet = parse_css(".off { display: none; } #root { padding: 10px; }");
        let styled = style_tree(&dom, &sheet);
        let layout = layout_tree(&styled, viewport(200.0, 200.0)).unwrap();

        assert_eq!(layout.children.len(), 2);
        assert!(matches!(
            layout.children[0].box_type,
            BoxType::AnonymousBlock
        ));
        assert_eq!(layout.children[0].children.len(), 2);
        // Inline <span> propagates container x=10, y=10 down to its nested Text box.
        let first_span = &layout.children[0].children[0];
        let text_in_span = &first_span.children[0].children[0];
        assert!((text_in_span.dimensions.content.x - 10.0).abs() < 0.01);
        assert!((text_in_span.dimensions.content.y - 10.0).abs() < 0.01);
        assert!(matches!(layout.children[1].box_type, BoxType::BlockNode(_)));
    }

    #[test]
    fn handles_zero_width_viewport_and_root_display_none() {
        let dom = parse_html(r#"<div id="only"><span>hi</span></div>"#);
        let sheet = parse_css("#only { padding: 8px; }");
        let styled = style_tree(&dom, &sheet);
        let layout = layout_tree(&styled, viewport(0.0, 0.0)).unwrap();
        assert_eq!(layout.dimensions.content.width, 0.0);

        let hidden_sheet = parse_css("#only { display: none; }");
        let hidden = style_tree(&dom, &hidden_sheet);
        assert!(layout_tree(&hidden, viewport(100.0, 100.0)).is_none());
    }

    #[test]
    fn stacks_anonymous_block_below_preceding_block_child() {
        let dom = parse_html(r#"<div id="wrap"><div id="top"></div><span>below</span></div>"#);
        let sheet = parse_css("#wrap { width: 200px; } #top { height: 30px; }");
        let styled = style_tree(&dom, &sheet);
        let layout = layout_tree(&styled, viewport(200.0, 200.0)).unwrap();
        let anon = &layout.children[1];
        assert!((anon.dimensions.content.y - 30.0).abs() < 0.01);
    }

    #[test]
    fn collapses_negative_and_mixed_vertical_margins() {
        // Two negative margins (-10, -20) collapse to the most negative (-20).
        let dom = parse_html(r#"<div id="p"><div id="a"></div><div id="b"></div></div>"#);
        let neg_sheet = parse_css(
            "#p { width: 200px; } #a { height: 40px; margin-bottom: -10px; } #b { height: 20px; margin-top: -20px; }",
        );
        let neg_styled = style_tree(&dom, &neg_sheet);
        let neg_layout = layout_tree(&neg_styled, viewport(200.0, 200.0)).unwrap();
        assert!((neg_layout.children[1].dimensions.content.y - 20.0).abs() < 0.01);

        // Mixed margins (+30, -10) combine algebraically to +20.
        let mix_sheet = parse_css(
            "#p { width: 200px; } #a { height: 40px; margin-bottom: 30px; } #b { height: 20px; margin-top: -10px; }",
        );
        let mix_styled = style_tree(&dom, &mix_sheet);
        let mix_layout = layout_tree(&mix_styled, viewport(200.0, 200.0)).unwrap();
        assert!((mix_layout.children[1].dimensions.content.y - 60.0).abs() < 0.01);
    }
}

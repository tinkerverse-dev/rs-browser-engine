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
            let text_len = style.node.text_content().trim().len() as f32;
            layout_box.dimensions.content.height = if text_len > 0.0 { 16.0 } else { 0.0 };
        }
        BoxType::AnonymousBlock => {
            layout_box.dimensions.content.x = containing_block.content.x;
            layout_box.dimensions.content.y = containing_block.content.y;
            layout_box.dimensions.content.width = containing_block.content.width;
            let mut y = containing_block.content.y;
            let mut total_h = 0.0;
            for child in &mut layout_box.children {
                let mut child_cb = containing_block;
                child_cb.content.y = y;
                self::layout_box(child, child_cb);
                let h = child.dimensions.margin_box().height;
                y += h;
                total_h += h;
            }
            layout_box.dimensions.content.height = total_h;
        }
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

    // Layout children with vertical margin collapsing between adjacent sibling blocks.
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
            Some(prev_b) => prev_b.min(child_top_margin),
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

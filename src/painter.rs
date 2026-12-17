use std::fmt::Write as _;

use crate::css::Color;
use crate::dom::NodeType;
use crate::layout::{BoxType, LayoutBox, Rect};

#[derive(Debug, Clone)]
pub enum DisplayCommand {
    SolidColor(Color, Rect),
    DrawText {
        text: String,
        x: f32,
        y: f32,
        color: Color,
        scale: usize,
    },
}

pub fn build_display_list(layout_root: &LayoutBox<'_>) -> Vec<DisplayCommand> {
    let mut list = Vec::new();
    render_layout_box(&mut list, layout_root);
    list
}

fn render_layout_box(list: &mut Vec<DisplayCommand>, b: &LayoutBox<'_>) {
    render_background(list, b);
    render_borders(list, b);
    if let BoxType::InlineNode(style) = b.box_type {
        if let NodeType::Text(ref txt) = style.node.node_type {
            let trimmed = txt.trim();
            if !trimmed.is_empty() {
                let col = style.color_or("color", None).unwrap_or(Color {
                    r: 17,
                    g: 24,
                    b: 39,
                    a: 255,
                });
                list.push(DisplayCommand::DrawText {
                    text: trimmed.to_string(),
                    x: b.dimensions.content.x + 2.0,
                    y: b.dimensions.content.y + 4.0,
                    color: col,
                    scale: 2,
                });
            }
        }
    }
    for child in &b.children {
        render_layout_box(list, child);
    }
}

fn render_background(list: &mut Vec<DisplayCommand>, b: &LayoutBox<'_>) {
    let BoxType::BlockNode(style) = b.box_type else {
        return;
    };
    if let Some(color) = style
        .color_or("background-color", None)
        .or_else(|| style.color_or("background", None))
    {
        list.push(DisplayCommand::SolidColor(color, b.dimensions.border_box()));
    }
}

fn render_borders(list: &mut Vec<DisplayCommand>, b: &LayoutBox<'_>) {
    let BoxType::BlockNode(style) = b.box_type else {
        return;
    };
    let Some(color) = style.color_or("border-color", None) else {
        return;
    };
    let d = b.dimensions;
    let border_box = d.border_box();
    if d.border.left > 0.0 {
        list.push(DisplayCommand::SolidColor(
            color,
            Rect {
                x: border_box.x,
                y: border_box.y,
                width: d.border.left,
                height: border_box.height,
            },
        ));
    }
    if d.border.right > 0.0 {
        list.push(DisplayCommand::SolidColor(
            color,
            Rect {
                x: border_box.x + border_box.width - d.border.right,
                y: border_box.y,
                width: d.border.right,
                height: border_box.height,
            },
        ));
    }
    if d.border.top > 0.0 {
        list.push(DisplayCommand::SolidColor(
            color,
            Rect {
                x: border_box.x,
                y: border_box.y,
                width: border_box.width,
                height: d.border.top,
            },
        ));
    }
    if d.border.bottom > 0.0 {
        list.push(DisplayCommand::SolidColor(
            color,
            Rect {
                x: border_box.x,
                y: border_box.y + border_box.height - d.border.bottom,
                width: border_box.width,
                height: d.border.bottom,
            },
        ));
    }
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Color>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        let white = Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        };
        Self {
            width,
            height,
            pixels: vec![white; width * height],
        }
    }

    pub fn paint(&mut self, list: &[DisplayCommand]) {
        for cmd in list {
            match cmd {
                DisplayCommand::SolidColor(col, rect) => self.fill_rect(*col, *rect),
                DisplayCommand::DrawText {
                    text,
                    x,
                    y,
                    color,
                    scale,
                } => self.draw_text(text, *x as isize, *y as isize, *color, *scale),
            }
        }
    }

    fn fill_rect(&mut self, col: Color, rect: Rect) {
        let x0 = (rect.x.max(0.0) as usize).min(self.width);
        let y0 = (rect.y.max(0.0) as usize).min(self.height);
        let x1 = ((rect.x + rect.width).max(0.0) as usize).min(self.width);
        let y1 = ((rect.y + rect.height).max(0.0) as usize).min(self.height);
        for y in y0..y1 {
            let row = y * self.width;
            for x in x0..x1 {
                self.pixels[row + x] = col;
            }
        }
    }

    fn draw_text(&mut self, text: &str, x: isize, y: isize, color: Color, scale: usize) {
        let s = scale.max(1) as isize;
        let mut cursor_x = x;
        for ch in text.chars() {
            let glyph = glyph_5x7(ch);
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..5 {
                    if (bits >> (4 - col)) & 1 == 1 {
                        for dy in 0..s {
                            for dx in 0..s {
                                let px = cursor_x + (col as isize) * s + dx;
                                let py = y + (row as isize) * s + dy;
                                if px >= 0
                                    && py >= 0
                                    && (px as usize) < self.width
                                    && (py as usize) < self.height
                                {
                                    self.pixels[(py as usize) * self.width + (px as usize)] = color;
                                }
                            }
                        }
                    }
                }
            }
            cursor_x += 6 * s;
        }
    }

    pub fn to_ppm_p6(&self) -> Vec<u8> {
        let header = format!("P6\n{} {}\n255\n", self.width, self.height);
        let mut out = Vec::with_capacity(header.len() + self.pixels.len() * 3);
        out.extend_from_slice(header.as_bytes());
        for p in &self.pixels {
            out.push(p.r);
            out.push(p.g);
            out.push(p.b);
        }
        out
    }

    pub fn to_ppm_p3(&self) -> String {
        let mut out = format!("P3\n{} {}\n255\n", self.width, self.height);
        for p in &self.pixels {
            let _ = writeln!(out, "{} {} {}", p.r, p.g, p.b);
        }
        out
    }

    pub fn to_ascii(&self, step_x: usize, step_y: usize) -> String {
        let ramp = b" .:-=+*#%@";
        let sx = step_x.max(1);
        let sy = step_y.max(1);
        let mut out = String::new();
        for y in (0..self.height).step_by(sy) {
            for x in (0..self.width).step_by(sx) {
                let p = self.pixels[y * self.width + x];
                let luma =
                    (u32::from(p.r) * 299 + u32::from(p.g) * 587 + u32::from(p.b) * 114) / 1000;
                let idx = ((255 - luma) * (ramp.len() as u32 - 1) / 255) as usize;
                out.push(ramp[idx] as char);
            }
            out.push('\n');
        }
        out
    }
}

/// 5x7 bitmap font glyphs covering ASCII printable characters.
pub fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        '0'..='9' => [
            0b01110, 0b10011, 0b10101, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        ' ' => [0; 7],
        _ => [
            0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100,
        ],
    }
}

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

fn blend_pixel(dst: Color, src: Color) -> Color {
    if src.a == 255 {
        return src;
    }
    if src.a == 0 {
        return dst;
    }
    let a = u32::from(src.a);
    let inv = 255 - a;
    Color {
        r: ((u32::from(src.r) * a + u32::from(dst.r) * inv) / 255) as u8,
        g: ((u32::from(src.g) * a + u32::from(dst.g) * inv) / 255) as u8,
        b: ((u32::from(src.b) * a + u32::from(dst.b) * inv) / 255) as u8,
        a: 255,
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
                let dst = self.pixels[row + x];
                self.pixels[row + x] = blend_pixel(dst, col);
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
                                    let idx = (py as usize) * self.width + (px as usize);
                                    self.pixels[idx] = blend_pixel(self.pixels[idx], color);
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

/// 5x7 bitmap font glyphs covering ASCII uppercase letters, digits, and common punctuation.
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
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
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
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '0' => [
            0b01110, 0b10011, 0b10101, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
        ],
        '!' => [
            0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100,
        ],
        '.' => [
            0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100,
        ],
        ':' => [
            0b00000, 0b00100, 0b00000, 0b00000, 0b00000, 0b00100, 0b00000,
        ],
        '-' => [
            0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000,
        ],
        ' ' => [0; 7],
        _ => [
            0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::{glyph_5x7, Canvas, DisplayCommand};
    use crate::css::Color;
    use crate::layout::Rect;

    #[test]
    fn handles_zero_dimension_canvas_and_out_of_bounds_clipping() {
        let mut empty = Canvas::new(0, 0);
        empty.paint(&[DisplayCommand::SolidColor(
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            Rect {
                x: -5.0,
                y: -5.0,
                width: 20.0,
                height: 20.0,
            },
        )]);
        assert_eq!(empty.to_ppm_p6(), b"P6\n0 0\n255\n");
        assert_eq!(empty.to_ascii(0, 0), "");

        let mut c = Canvas::new(10, 10);
        c.paint(&[
            DisplayCommand::SolidColor(
                Color {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 255,
                },
                Rect {
                    x: -4.0,
                    y: -4.0,
                    width: 6.0,
                    height: 6.0,
                },
            ),
            DisplayCommand::DrawText {
                text: "XYZ123".to_string(),
                x: -3.0,
                y: 8.0,
                color: Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255,
                },
                scale: 1,
            },
        ]);
        assert_eq!(
            c.pixels[0],
            Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255
            }
        );
        let header = "P6\n10 10\n255\n";
        assert_eq!(c.to_ppm_p6().len(), header.len() + 10 * 10 * 3);
    }

    #[test]
    fn blends_translucent_rgba_over_white_canvas_and_distinct_glyphs() {
        let mut c = Canvas::new(4, 4);
        c.paint(&[DisplayCommand::SolidColor(
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 128,
            },
            Rect {
                x: 0.0,
                y: 0.0,
                width: 4.0,
                height: 4.0,
            },
        )]);
        // Half-opaque black over white (255) yields mid-gray (~127).
        assert!((i32::from(c.pixels[0].r) - 127).abs() <= 1);
        assert_ne!(glyph_5x7('0'), glyph_5x7('1'));
        assert_eq!(glyph_5x7('a'), glyph_5x7('A'));
    }
}

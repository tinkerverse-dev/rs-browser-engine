#[derive(Debug, Clone, PartialEq)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub selectors: Vec<Selector>,
    pub declarations: Vec<Declaration>,
}

/// Descendant chain from rootward (`parts[0]`) to subject (`parts.last()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    pub parts: Vec<SimpleSelector>,
}

impl Selector {
    pub fn specificity(&self) -> (usize, usize, usize) {
        self.parts.iter().fold((0, 0, 0), |acc, p| {
            let sp = p.specificity();
            (acc.0 + sp.0, acc.1 + sp.1, acc.2 + sp.2)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SimpleSelector {
    pub tag_name: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
}

impl SimpleSelector {
    pub fn specificity(&self) -> (usize, usize, usize) {
        let a = usize::from(self.id.is_some());
        let b = self.classes.len();
        let c = usize::from(self.tag_name.is_some());
        (a, b, c)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub name: String,
    pub value: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Px,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Keyword(String),
    Length(f32, Unit),
    ColorValue(Color),
}

impl Value {
    pub fn to_px(&self) -> f32 {
        match self {
            Value::Length(v, Unit::Px) => *v,
            _ => 0.0,
        }
    }
}

struct CssParser {
    chars: Vec<char>,
    pos: usize,
}

impl CssParser {
    fn new(src: &str) -> Self {
        Self {
            chars: src.chars().collect(),
            pos: 0,
        }
    }

    fn eof(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn consume_char(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            while let Some(c) = self.peek() {
                if !c.is_whitespace() {
                    break;
                }
                self.pos += 1;
            }
            if self.chars.get(self.pos..self.pos + 2) == Some(&['/', '*']) {
                self.pos += 2;
                while !self.eof() && self.chars.get(self.pos..self.pos + 2) != Some(&['*', '/']) {
                    self.pos += 1;
                }
                if self.chars.get(self.pos..self.pos + 2) == Some(&['*', '/']) {
                    self.pos += 2;
                }
            } else {
                break;
            }
        }
    }

    fn parse_identifier(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                s.push(c);
                self.pos += 1;
            } else {
                break;
            }
        }
        s
    }

    fn parse_rules(&mut self) -> Vec<Rule> {
        let mut rules = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.eof() {
                break;
            }
            let selectors = self.parse_selectors();
            self.skip_ws_and_comments();
            if self.peek() == Some('{') {
                self.consume_char();
            } else {
                // Skip malformed prelude up to next block boundary or EOF.
                let mut opened_block = false;
                while let Some(c) = self.peek() {
                    self.consume_char();
                    if c == '{' {
                        opened_block = true;
                        break;
                    }
                    if c == '}' {
                        break;
                    }
                }
                if !opened_block {
                    continue;
                }
            }
            let declarations = self.parse_declarations();
            if !selectors.is_empty() && !declarations.is_empty() {
                rules.push(Rule {
                    selectors,
                    declarations,
                });
            }
        }
        rules
    }

    fn parse_selectors(&mut self) -> Vec<Selector> {
        let mut selectors = Vec::new();
        loop {
            self.skip_ws_and_comments();
            let mut chain = Vec::new();
            let mut invalid = false;
            while let Some(c) = self.peek() {
                if c == ',' || c == '{' || c == '}' {
                    break;
                }
                if let Some(simple) = self.parse_simple_selector() {
                    chain.push(simple);
                } else {
                    invalid = true;
                    while let Some(skip) = self.peek() {
                        if skip == ',' || skip == '{' || skip == '}' {
                            break;
                        }
                        self.consume_char();
                    }
                    break;
                }
                self.skip_ws_and_comments();
            }
            if !invalid && !chain.is_empty() {
                selectors.push(Selector { parts: chain });
            }
            match self.peek() {
                Some(',') => {
                    self.consume_char();
                }
                _ => break,
            }
        }
        selectors.sort_by_key(|s| std::cmp::Reverse(s.specificity()));
        selectors
    }

    fn parse_simple_selector(&mut self) -> Option<SimpleSelector> {
        let mut sel = SimpleSelector::default();
        let mut parsed_any = false;
        while let Some(c) = self.peek() {
            match c {
                '#' => {
                    self.consume_char();
                    let id = self.parse_identifier();
                    if id.is_empty() {
                        return None;
                    }
                    sel.id = Some(id);
                    parsed_any = true;
                }
                '.' => {
                    self.consume_char();
                    let cls = self.parse_identifier();
                    if cls.is_empty() {
                        return None;
                    }
                    sel.classes.push(cls);
                    parsed_any = true;
                }
                '*' => {
                    self.consume_char();
                    parsed_any = true;
                }
                c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => {
                    sel.tag_name = Some(self.parse_identifier().to_ascii_lowercase());
                    parsed_any = true;
                }
                _ => break,
            }
        }
        parsed_any.then_some(sel)
    }

    fn parse_declarations(&mut self) -> Vec<Declaration> {
        let mut decls = Vec::new();
        loop {
            self.skip_ws_and_comments();
            match self.peek() {
                None => break,
                Some('}') => {
                    self.consume_char();
                    break;
                }
                _ => {}
            }
            let prop = self.parse_identifier().to_ascii_lowercase();
            self.skip_ws_and_comments();
            let has_colon = if self.peek() == Some(':') {
                self.consume_char();
                true
            } else {
                false
            };
            let mut raw_val = String::new();
            while let Some(c) = self.peek() {
                if c == ';' || c == '}' {
                    break;
                }
                if self.chars.get(self.pos..self.pos + 2) == Some(&['/', '*']) {
                    self.skip_ws_and_comments();
                    raw_val.push(' ');
                    continue;
                }
                raw_val.push(c);
                self.pos += 1;
            }
            if self.peek() == Some(';') {
                self.consume_char();
            }
            let trimmed = raw_val.trim();
            if has_colon && !prop.is_empty() && !trimmed.is_empty() {
                expand_shorthand(&prop, trimmed, &mut decls);
            }
        }
        decls
    }
}

fn split_css_tokens(raw: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut start: Option<usize> = None;
    let mut paren_depth = 0usize;
    for (idx, ch) in raw.char_indices() {
        match ch {
            '(' => {
                if start.is_none() {
                    start = Some(idx);
                }
                paren_depth += 1;
            }
            ')' => {
                paren_depth = paren_depth.saturating_sub(1);
            }
            c if c.is_whitespace() && paren_depth == 0 => {
                if let Some(s) = start.take() {
                    tokens.push(&raw[s..idx]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(idx);
                }
            }
        }
    }
    if let Some(s) = start {
        tokens.push(&raw[s..]);
    }
    tokens
}

fn expand_shorthand(prop: &str, raw: &str, out: &mut Vec<Declaration>) {
    let tokens = split_css_tokens(raw);
    match prop {
        "margin" | "padding" if (1..=4).contains(&tokens.len()) => {
            let vals: Vec<Value> = tokens.iter().map(|t| parse_single_value(t)).collect();
            let (top, right, bottom, left) = match vals.len() {
                1 => (
                    vals[0].clone(),
                    vals[0].clone(),
                    vals[0].clone(),
                    vals[0].clone(),
                ),
                2 => (
                    vals[0].clone(),
                    vals[1].clone(),
                    vals[0].clone(),
                    vals[1].clone(),
                ),
                3 => (
                    vals[0].clone(),
                    vals[1].clone(),
                    vals[2].clone(),
                    vals[1].clone(),
                ),
                _ => (
                    vals[0].clone(),
                    vals[1].clone(),
                    vals[2].clone(),
                    vals[3].clone(),
                ),
            };
            for (side, v) in [
                ("top", top),
                ("right", right),
                ("bottom", bottom),
                ("left", left),
            ] {
                out.push(Declaration {
                    name: format!("{prop}-{side}"),
                    value: v,
                });
            }
        }
        "border" if !tokens.is_empty() => {
            for tok in tokens {
                let lower = tok.to_ascii_lowercase();
                if lower.ends_with("px") || lower == "0" {
                    let v = parse_single_value(&lower);
                    for side in ["top", "right", "bottom", "left"] {
                        out.push(Declaration {
                            name: format!("border-{side}-width"),
                            value: v.clone(),
                        });
                    }
                } else if let Some(col) = parse_color(tok) {
                    out.push(Declaration {
                        name: "border-color".to_string(),
                        value: Value::ColorValue(col),
                    });
                } else {
                    out.push(Declaration {
                        name: "border-style".to_string(),
                        value: Value::Keyword(lower),
                    });
                }
            }
        }
        "border-width" => {
            let v = parse_single_value(raw);
            for side in ["top", "right", "bottom", "left"] {
                out.push(Declaration {
                    name: format!("border-{side}-width"),
                    value: v.clone(),
                });
            }
        }
        _ => out.push(Declaration {
            name: prop.to_string(),
            value: parse_single_value(raw),
        }),
    }
}

pub fn parse_single_value(raw: &str) -> Value {
    let trimmed = raw.trim();
    if let Some(col) = parse_color(trimmed) {
        return Value::ColorValue(col);
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(num) = lower.strip_suffix("px") {
        if let Ok(v) = num.trim().parse::<f32>() {
            if v.is_finite() {
                return Value::Length(v, Unit::Px);
            }
        }
    }
    if let Ok(v) = lower.parse::<f32>() {
        if v.is_finite() {
            return Value::Length(v, Unit::Px);
        }
    }
    Value::Keyword(lower)
}

pub fn parse_color(raw: &str) -> Option<Color> {
    if let Some(hex) = raw.strip_prefix('#') {
        if hex.len() == 6 {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            return Some(Color { r, g, b, a: 255 });
        }
        if hex.len() == 3 {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some(Color { r, g, b, a: 255 });
        }
    }
    let lower = raw.trim().to_ascii_lowercase();
    if let Some(inner) = lower.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 {
            let r = parts[0].parse::<u8>().ok()?;
            let g = parts[1].parse::<u8>().ok()?;
            let b = parts[2].parse::<u8>().ok()?;
            return Some(Color { r, g, b, a: 255 });
        }
    }
    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4 {
            let r = parts[0].parse::<u8>().ok()?;
            let g = parts[1].parse::<u8>().ok()?;
            let b = parts[2].parse::<u8>().ok()?;
            let alpha_f = parts[3].parse::<f32>().ok()?;
            if alpha_f.is_finite() {
                let a = (alpha_f.clamp(0.0, 1.0) * 255.0).round() as u8;
                return Some(Color { r, g, b, a });
            }
        }
    }
    match lower.as_str() {
        "black" => Some(Color {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        }),
        "white" => Some(Color {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        }),
        "red" => Some(Color {
            r: 220,
            g: 38,
            b: 38,
            a: 255,
        }),
        "green" => Some(Color {
            r: 22,
            g: 163,
            b: 74,
            a: 255,
        }),
        "blue" => Some(Color {
            r: 37,
            g: 99,
            b: 235,
            a: 255,
        }),
        "gray" | "grey" => Some(Color {
            r: 107,
            g: 114,
            b: 128,
            a: 255,
        }),
        "navy" => Some(Color {
            r: 30,
            g: 58,
            b: 138,
            a: 255,
        }),
        "yellow" => Some(Color {
            r: 234,
            g: 179,
            b: 8,
            a: 255,
        }),
        "orange" => Some(Color {
            r: 234,
            g: 88,
            b: 12,
            a: 255,
        }),
        _ => None,
    }
}

pub fn parse_css(source: &str) -> Stylesheet {
    let mut parser = CssParser::new(source);
    Stylesheet {
        rules: parser.parse_rules(),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_color, parse_css, Color, Unit, Value};

    #[test]
    fn parses_universal_compound_descendant_and_specificity_sorting() {
        let sheet =
            parse_css("/* reset */ * { margin: 0; } p, div#main.a.b span.c { color: #0f0; }");
        assert_eq!(sheet.rules.len(), 2);
        assert_eq!(sheet.rules[0].selectors[0].specificity(), (0, 0, 0));
        // Higher specificity selector must be sorted first in a comma list.
        assert_eq!(sheet.rules[1].selectors[0].specificity(), (1, 3, 2));
        assert_eq!(sheet.rules[1].selectors[1].specificity(), (0, 0, 1));
    }

    #[test]
    fn expands_margin_padding_and_border_shorthands() {
        let sheet = parse_css(
            "div { margin: 1px 2px 3px; padding: 4px 5px 6px 7px; border: 2PX solid #abc; }",
        );
        let decls = &sheet.rules[0].declarations;
        let find = |k: &str| decls.iter().find(|d| d.name == k).map(|d| d.value.clone());
        assert_eq!(find("margin-top"), Some(Value::Length(1.0, Unit::Px)));
        assert_eq!(find("margin-right"), Some(Value::Length(2.0, Unit::Px)));
        assert_eq!(find("margin-bottom"), Some(Value::Length(3.0, Unit::Px)));
        assert_eq!(find("margin-left"), Some(Value::Length(2.0, Unit::Px)));
        assert_eq!(find("padding-left"), Some(Value::Length(7.0, Unit::Px)));
        assert_eq!(find("border-top-width"), Some(Value::Length(2.0, Unit::Px)));
        assert_eq!(
            find("border-color"),
            Some(Value::ColorValue(Color {
                r: 0xaa,
                g: 0xbb,
                b: 0xcc,
                a: 255
            }))
        );
    }

    #[test]
    fn parses_rgb_rgba_and_recovers_from_invalid_rules() {
        assert_eq!(
            parse_color("rgb(10, 20, 30)"),
            Some(Color {
                r: 10,
                g: 20,
                b: 30,
                a: 255
            })
        );
        assert_eq!(
            parse_color("rgba(255, 0, 128, 0.5)"),
            Some(Color {
                r: 255,
                g: 0,
                b: 128,
                a: 128
            })
        );
        assert!(parse_color("rgb(999, 0, 0)").is_none());

        let messy = parse_css(
            "div } @@@ { bad; } #ok { width: /* inline comment */ 50px; border: 2px solid rgba(0, 0, 255, 0.5); broken_no_colon; }",
        );
        assert_eq!(messy.rules.len(), 1);
        let decls = &messy.rules[0].declarations;
        assert_eq!(
            decls
                .iter()
                .find(|d| d.name == "width")
                .map(|d| d.value.clone()),
            Some(Value::Length(50.0, Unit::Px))
        );
        assert_eq!(
            decls
                .iter()
                .find(|d| d.name == "border-color")
                .map(|d| d.value.clone()),
            Some(Value::ColorValue(Color {
                r: 0,
                g: 0,
                b: 255,
                a: 128
            }))
        );
    }
}

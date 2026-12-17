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
            }
            let declarations = self.parse_declarations();
            if !selectors.is_empty() {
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
            while let Some(c) = self.peek() {
                if c == ',' || c == '{' {
                    break;
                }
                let simple = self.parse_simple_selector();
                if simple == SimpleSelector::default() {
                    self.consume_char();
                    break;
                }
                chain.push(simple);
                while let Some(ws) = self.peek() {
                    if !ws.is_whitespace() {
                        break;
                    }
                    self.pos += 1;
                }
            }
            if !chain.is_empty() {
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

    fn parse_simple_selector(&mut self) -> SimpleSelector {
        let mut sel = SimpleSelector::default();
        while let Some(c) = self.peek() {
            match c {
                '#' => {
                    self.consume_char();
                    sel.id = Some(self.parse_identifier());
                }
                '.' => {
                    self.consume_char();
                    sel.classes.push(self.parse_identifier());
                }
                '*' => {
                    self.consume_char();
                }
                c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => {
                    sel.tag_name = Some(self.parse_identifier().to_ascii_lowercase());
                }
                _ => break,
            }
        }
        sel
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
            if self.peek() == Some(':') {
                self.consume_char();
            }
            let mut raw_val = String::new();
            while let Some(c) = self.peek() {
                if c == ';' || c == '}' {
                    break;
                }
                raw_val.push(c);
                self.pos += 1;
            }
            if self.peek() == Some(';') {
                self.consume_char();
            }
            if !prop.is_empty() {
                expand_shorthand(&prop, raw_val.trim(), &mut decls);
            }
        }
        decls
    }
}

fn expand_shorthand(prop: &str, raw: &str, out: &mut Vec<Declaration>) {
    let tokens: Vec<&str> = raw.split_whitespace().collect();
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
                if tok.ends_with("px") || tok == "0" {
                    let v = parse_single_value(tok);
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
                        value: Value::Keyword(tok.to_ascii_lowercase()),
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
    if let Some(num) = trimmed.strip_suffix("px") {
        if let Ok(v) = num.trim().parse::<f32>() {
            return Value::Length(v, Unit::Px);
        }
    }
    if let Ok(v) = trimmed.parse::<f32>() {
        return Value::Length(v, Unit::Px);
    }
    Value::Keyword(trimmed.to_ascii_lowercase())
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
    match raw.to_ascii_lowercase().as_str() {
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

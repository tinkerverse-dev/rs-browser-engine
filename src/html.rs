use std::collections::BTreeMap;

use crate::dom::Node;

const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

pub fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        if chars[i] == '&' {
            if let Some(rel_semi) = chars[i + 1..].iter().position(|&c| c == ';') {
                if rel_semi <= 10 {
                    let entity: String = chars[i + 1..i + 1 + rel_semi].iter().collect();
                    let decoded = match entity.as_str() {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" | "#39" => Some('\''),
                        "nbsp" => Some(' '),
                        s if s.starts_with('#') => {
                            s[1..].parse::<u32>().ok().and_then(char::from_u32)
                        }
                        _ => None,
                    };
                    if let Some(ch) = decoded {
                        out.push(ch);
                        i += rel_semi + 2;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

struct HtmlParser {
    input: Vec<char>,
    pos: usize,
}

impl HtmlParser {
    fn new(src: &str) -> Self {
        Self {
            input: src.chars().collect(),
            pos: 0,
        }
    }

    fn eof(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek(&self) -> Option<char> {
        self.input.get(self.pos).copied()
    }

    fn starts_with(&self, s: &str) -> bool {
        let pat: Vec<char> = s.chars().collect();
        self.input.get(self.pos..self.pos + pat.len()) == Some(pat.as_slice())
    }

    fn consume_char(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn consume_while<F: FnMut(char) -> bool>(&mut self, mut test: F) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if !test(c) {
                break;
            }
            s.push(c);
            self.pos += 1;
        }
        s
    }

    fn skip_ws(&mut self) {
        self.consume_while(char::is_whitespace);
    }

    fn parse_nodes(&mut self, closing_tag: Option<&str>) -> Vec<Node> {
        let mut nodes = Vec::new();
        while !self.eof() {
            if let Some(tag) = closing_tag {
                let end_marker = format!("</{tag}");
                if self.starts_with_ascii_ci(&end_marker) {
                    break;
                }
            }
            if self.starts_with("<!--") {
                self.skip_comment();
                continue;
            }
            if self.starts_with("<!") {
                self.consume_while(|c| c != '>');
                self.consume_char();
                continue;
            }
            if self.starts_with("</") {
                self.consume_while(|c| c != '>');
                self.consume_char();
                break;
            }
            if self.peek() == Some('<') {
                if let Some(el) = self.parse_element() {
                    nodes.push(el);
                }
            } else {
                let raw = self.consume_while(|c| c != '<');
                let decoded = decode_entities(&raw);
                if !decoded.trim().is_empty() {
                    nodes.push(Node::text(decoded));
                }
            }
        }
        nodes
    }

    fn starts_with_ascii_ci(&self, pat: &str) -> bool {
        let p: Vec<char> = pat.chars().collect();
        let Some(slice) = self.input.get(self.pos..self.pos + p.len()) else {
            return false;
        };
        slice
            .iter()
            .zip(p.iter())
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
    }

    fn skip_comment(&mut self) {
        self.pos += 4;
        while !self.eof() && !self.starts_with("-->") {
            self.pos += 1;
        }
        if self.starts_with("-->") {
            self.pos += 3;
        }
    }

    fn parse_element(&mut self) -> Option<Node> {
        if self.consume_char() != Some('<') {
            return None;
        }
        let tag_name = self
            .consume_while(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            .to_ascii_lowercase();
        if tag_name.is_empty() {
            return None;
        }

        let attrs = self.parse_attributes();
        let self_closing = if self.peek() == Some('/') {
            self.consume_char();
            true
        } else {
            false
        };
        if self.peek() == Some('>') {
            self.consume_char();
        }

        if self_closing || VOID_TAGS.contains(&tag_name.as_str()) {
            return Some(Node::elem(tag_name, attrs, Vec::new()));
        }

        let children = self.parse_nodes(Some(&tag_name));
        if self.starts_with("</") {
            self.consume_while(|c| c != '>');
            self.consume_char();
        }
        Some(Node::elem(tag_name, attrs, children))
    }

    fn parse_attributes(&mut self) -> BTreeMap<String, String> {
        let mut attrs = BTreeMap::new();
        loop {
            self.skip_ws();
            match self.peek() {
                None | Some('>') | Some('/') => break,
                _ => {}
            }
            let name = self
                .consume_while(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                .to_ascii_lowercase();
            if name.is_empty() {
                self.consume_char();
                continue;
            }
            self.skip_ws();
            let val = if self.peek() == Some('=') {
                self.consume_char();
                self.skip_ws();
                match self.peek() {
                    Some('"') => {
                        self.consume_char();
                        let v = self.consume_while(|c| c != '"');
                        self.consume_char();
                        decode_entities(&v)
                    }
                    Some('\'') => {
                        self.consume_char();
                        let v = self.consume_while(|c| c != '\'');
                        self.consume_char();
                        decode_entities(&v)
                    }
                    _ => decode_entities(&self.consume_while(|c| !c.is_whitespace() && c != '>')),
                }
            } else {
                String::new()
            };
            attrs.insert(name, val);
        }
        attrs
    }
}

pub fn parse_html(source: &str) -> Node {
    let mut parser = HtmlParser::new(source);
    let mut nodes = parser.parse_nodes(None);
    if nodes.len() == 1 {
        nodes.remove(0)
    } else {
        Node::elem("html", BTreeMap::new(), nodes)
    }
}

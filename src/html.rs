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
                        s if s.starts_with("#x") || s.starts_with("#X") => {
                            u32::from_str_radix(&s[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
                        }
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

    fn peek_closing_tag_name(&self) -> Option<String> {
        if !self.starts_with("</") {
            return None;
        }
        let mut idx = self.pos + 2;
        let mut name = String::new();
        while let Some(&c) = self.input.get(idx) {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                name.push(c.to_ascii_lowercase());
                idx += 1;
            } else {
                break;
            }
        }
        if name.is_empty() {
            return None;
        }
        match self.input.get(idx) {
            None | Some('>') => Some(name),
            Some(c) if c.is_whitespace() => Some(name),
            _ => None,
        }
    }

    fn parse_nodes(&mut self, open_tags: &mut Vec<String>) -> Vec<Node> {
        let mut nodes = Vec::new();
        while !self.eof() {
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
                if let Some(close_name) = self.peek_closing_tag_name() {
                    if open_tags.iter().any(|t| t == &close_name) {
                        // Break without consuming so the matching open ancestor closes itself.
                        break;
                    }
                }
                // Stray unmatched closing tag: discard and continue parsing siblings.
                self.consume_while(|c| c != '>');
                self.consume_char();
                continue;
            }
            if self.peek() == Some('<') {
                if let Some(el) = self.parse_element(open_tags) {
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

    fn skip_comment(&mut self) {
        self.pos += 4;
        while !self.eof() && !self.starts_with("-->") {
            self.pos += 1;
        }
        if self.starts_with("-->") {
            self.pos += 3;
        }
    }

    fn parse_element(&mut self, open_tags: &mut Vec<String>) -> Option<Node> {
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

        open_tags.push(tag_name.clone());
        let children = self.parse_nodes(open_tags);
        open_tags.pop();

        if self.peek_closing_tag_name().as_deref() == Some(tag_name.as_str()) {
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
    let mut open_tags = Vec::new();
    let mut nodes = parser.parse_nodes(&mut open_tags);
    if nodes.len() == 1 {
        nodes.remove(0)
    } else {
        Node::elem("html", BTreeMap::new(), nodes)
    }
}

#[cfg(test)]
mod tests {
    use super::{decode_entities, parse_html};
    use crate::dom::NodeType;

    #[test]
    fn decodes_named_decimal_hex_and_preserves_unknown_entities() {
        assert_eq!(
            decode_entities("&lt;&gt;&amp;&quot;&apos;&#39;&nbsp;&#65;&#x42;&#X43;"),
            "<>&\"'' ABC"
        );
        assert_eq!(decode_entities("&unknown; &amp"), "&unknown; &amp");
    }

    #[test]
    fn handles_comments_doctype_void_tags_and_attribute_variants() {
        let doc = parse_html(
            r#"<!DOCTYPE html><!-- ignore me --><div id='a' data-k=bare disabled><br><img src="a&amp;b.png"/>ok</div>"#,
        );
        let div = doc.get_element_by_id("a").unwrap();
        let NodeType::Element(ref data) = div.node_type else {
            panic!("expected element");
        };
        assert_eq!(
            data.attributes.get("data-k").map(String::as_str),
            Some("bare")
        );
        assert_eq!(
            data.attributes.get("disabled").map(String::as_str),
            Some("")
        );
        assert_eq!(div.get_elements_by_tag_name("br").len(), 1);
        let img = div.get_elements_by_tag_name("img")[0];
        let NodeType::Element(ref img_data) = img.node_type else {
            panic!("expected img");
        };
        assert_eq!(
            img_data.attributes.get("src").map(String::as_str),
            Some("a&b.png")
        );
        assert_eq!(div.text_content(), "ok");
    }

    #[test]
    fn recovers_from_unclosed_mismatched_and_prefix_similar_tags() {
        // Unclosed <span> inside <div> must let <div> close cleanly and keep sibling <p>.
        let doc = parse_html("<div><span>inner</div><p>after</p>");
        assert_eq!(doc.get_elements_by_tag_name("div").len(), 1);
        assert_eq!(
            doc.get_elements_by_tag_name("span")[0].text_content(),
            "inner"
        );
        assert_eq!(doc.get_elements_by_tag_name("p")[0].text_content(), "after");

        // Stray </pre> inside <p> must NOT prematurely close <p>.
        let p_doc = parse_html("<p>one</pre>two</p>");
        assert_eq!(p_doc.text_content(), "onetwo");

        // Unclosed comment and empty document must terminate cleanly.
        let unclosed = parse_html("<div><!-- unterminated");
        assert_eq!(unclosed.get_elements_by_tag_name("div").len(), 1);
        let empty = parse_html("   ");
        assert!(empty.children.is_empty());
    }
}

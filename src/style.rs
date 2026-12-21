use std::collections::BTreeMap;

use crate::css::{Color, Rule, Selector, SimpleSelector, Stylesheet, Value};
use crate::dom::{ElementData, Node, NodeType};

const INHERITED_PROPS: &[&str] = &["color", "font-size", "text-align"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Inline,
    Block,
    None,
}

#[derive(Debug, Clone)]
pub struct StyledNode<'a> {
    pub node: &'a Node,
    pub specified_values: BTreeMap<String, Value>,
    pub children: Vec<StyledNode<'a>>,
}

impl<'a> StyledNode<'a> {
    pub fn value(&self, name: &str) -> Option<&Value> {
        self.specified_values.get(name)
    }

    pub fn lookup(&self, name: &str, fallback_name: &str, default: &Value) -> Value {
        self.value(name)
            .or_else(|| self.value(fallback_name))
            .cloned()
            .unwrap_or_else(|| default.clone())
    }

    pub fn display(&self) -> Display {
        match self.value("display") {
            Some(Value::Keyword(s)) if s == "block" => Display::Block,
            Some(Value::Keyword(s)) if s == "inline" => Display::Inline,
            Some(Value::Keyword(s)) if s == "none" => Display::None,
            _ => match &self.node.node_type {
                NodeType::Element(el)
                    if matches!(
                        el.tag_name.as_str(),
                        "html"
                            | "body"
                            | "div"
                            | "p"
                            | "h1"
                            | "h2"
                            | "section"
                            | "header"
                            | "footer"
                            | "main"
                    ) =>
                {
                    Display::Block
                }
                _ => Display::Inline,
            },
        }
    }

    pub fn color_or(&self, prop: &str, default: Option<Color>) -> Option<Color> {
        match self.value(prop) {
            Some(Value::ColorValue(c)) => Some(*c),
            _ => default,
        }
    }
}

pub fn style_tree<'a>(root: &'a Node, stylesheet: &Stylesheet) -> StyledNode<'a> {
    let mut ancestors: Vec<&ElementData> = Vec::new();
    let empty_inherited = BTreeMap::new();
    build_styled(root, stylesheet, &mut ancestors, &empty_inherited)
}

fn build_styled<'a>(
    node: &'a Node,
    stylesheet: &Stylesheet,
    ancestors: &mut Vec<&'a ElementData>,
    inherited: &BTreeMap<String, Value>,
) -> StyledNode<'a> {
    let specified_values = match &node.node_type {
        NodeType::Element(el) => specified_values(el, ancestors, stylesheet, inherited),
        NodeType::Text(_) => inherited.clone(),
    };

    let mut next_inherited = BTreeMap::new();
    for &prop in INHERITED_PROPS {
        if let Some(val) = specified_values.get(prop) {
            next_inherited.insert(prop.to_string(), val.clone());
        }
    }

    if let NodeType::Element(el) = &node.node_type {
        ancestors.push(el);
    }
    let children = node
        .children
        .iter()
        .map(|c| build_styled(c, stylesheet, ancestors, &next_inherited))
        .collect();
    if matches!(node.node_type, NodeType::Element(_)) {
        ancestors.pop();
    }

    StyledNode {
        node,
        specified_values,
        children,
    }
}

fn specified_values(
    elem: &ElementData,
    ancestors: &[&ElementData],
    stylesheet: &Stylesheet,
    inherited: &BTreeMap<String, Value>,
) -> BTreeMap<String, Value> {
    let mut values = inherited.clone();
    let mut matches: Vec<((usize, usize, usize), usize, &Rule)> = Vec::new();

    for (order, rule) in stylesheet.rules.iter().enumerate() {
        if let Some(sel) = rule
            .selectors
            .iter()
            .find(|s| matches_selector(elem, ancestors, s))
        {
            matches.push((sel.specificity(), order, rule));
        }
    }

    matches.sort_by_key(|(spec, order, _)| (*spec, *order));
    for (_, _, rule) in matches {
        for decl in &rule.declarations {
            values.insert(decl.name.clone(), decl.value.clone());
        }
    }
    values
}

fn matches_selector(elem: &ElementData, ancestors: &[&ElementData], selector: &Selector) -> bool {
    let Some(last) = selector.parts.last() else {
        return false;
    };
    if !matches_simple(elem, last) {
        return false;
    }
    if selector.parts.len() == 1 {
        return true;
    }
    let mut anc_idx = ancestors.len();
    for part in selector.parts[..selector.parts.len() - 1].iter().rev() {
        let mut found = false;
        while anc_idx > 0 {
            anc_idx -= 1;
            if matches_simple(ancestors[anc_idx], part) {
                found = true;
                break;
            }
        }
        if !found {
            return false;
        }
    }
    true
}

fn matches_simple(elem: &ElementData, sel: &SimpleSelector) -> bool {
    if let Some(ref tag) = sel.tag_name {
        if !elem.tag_name.eq_ignore_ascii_case(tag) {
            return false;
        }
    }
    if let Some(ref id) = sel.id {
        if elem.id() != Some(id.as_str()) {
            return false;
        }
    }
    let elem_classes = elem.classes();
    sel.classes
        .iter()
        .all(|c| elem_classes.contains(c.as_str()))
}

#[cfg(test)]
mod tests {
    use super::{style_tree, Display};
    use crate::css::parse_css;
    use crate::html::parse_html;

    #[test]
    fn cascades_universal_tag_class_id_and_source_order() {
        let dom = parse_html(r#"<div id="a" class="x"><span class="y">hi</span></div>"#);
        let sheet = parse_css(
            r#"
            * { color: black; margin: 1px; }
            span { color: red; }
            span { color: blue; }
            #a span.y { color: green; }
            "#,
        );
        let styled = style_tree(&dom, &sheet);
        assert_eq!(styled.value("margin-top").unwrap().to_px(), 1.0);
        let span = &styled.children[0];
        let c = span.color_or("color", None).unwrap();
        assert_eq!((c.r, c.g, c.b), (22, 163, 74));
    }

    #[test]
    fn inherits_color_but_not_background_and_resolves_display() {
        let dom = parse_html(
            r#"<div class="box"><span>text</span><p class="hide">x</p><div class="inl">i</div></div>"#,
        );
        let sheet = parse_css(
            r#"
            .box { color: #112233; background-color: #ffffff; }
            .hide { display: none; }
            .inl { display: inline; }
            "#,
        );
        let styled = style_tree(&dom, &sheet);
        assert_eq!(styled.display(), Display::Block);
        let span = &styled.children[0];
        assert_eq!(span.display(), Display::Inline);
        assert_eq!(
            span.color_or("color", None).map(|c| (c.r, c.g, c.b)),
            Some((0x11, 0x22, 0x33))
        );
        assert!(span.color_or("background-color", None).is_none());
        assert_eq!(styled.children[1].display(), Display::None);
        assert_eq!(styled.children[2].display(), Display::Inline);
    }
}

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeType {
    Text(String),
    Element(ElementData),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementData {
    pub tag_name: String,
    pub attributes: BTreeMap<String, String>,
}

impl ElementData {
    pub fn id(&self) -> Option<&str> {
        self.attributes.get("id").map(String::as_str)
    }

    pub fn classes(&self) -> BTreeSet<&str> {
        match self.attributes.get("class") {
            Some(c) => c.split_whitespace().collect(),
            None => BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub node_type: NodeType,
    pub children: Vec<Node>,
}

impl Node {
    pub fn text(data: impl Into<String>) -> Self {
        Self {
            node_type: NodeType::Text(data.into()),
            children: Vec::new(),
        }
    }

    pub fn elem(
        tag: impl Into<String>,
        attributes: BTreeMap<String, String>,
        children: Vec<Node>,
    ) -> Self {
        Self {
            node_type: NodeType::Element(ElementData {
                tag_name: tag.into(),
                attributes,
            }),
            children,
        }
    }

    pub fn text_content(&self) -> String {
        match &self.node_type {
            NodeType::Text(t) => t.clone(),
            NodeType::Element(_) => self.children.iter().map(Node::text_content).collect(),
        }
    }

    pub fn get_element_by_id(&self, id: &str) -> Option<&Node> {
        if let NodeType::Element(ref data) = self.node_type {
            if data.id() == Some(id) {
                return Some(self);
            }
        }
        for child in &self.children {
            if let Some(found) = child.get_element_by_id(id) {
                return Some(found);
            }
        }
        None
    }

    pub fn get_elements_by_tag_name<'a>(&'a self, tag: &str) -> Vec<&'a Node> {
        let mut out = Vec::new();
        self.collect_by_predicate(&|d| d.tag_name.eq_ignore_ascii_case(tag), &mut out);
        out
    }

    pub fn get_elements_by_class_name<'a>(&'a self, class_name: &str) -> Vec<&'a Node> {
        let mut out = Vec::new();
        self.collect_by_predicate(&|d| d.classes().contains(class_name), &mut out);
        out
    }

    fn collect_by_predicate<'a>(
        &'a self,
        pred: &dyn Fn(&ElementData) -> bool,
        out: &mut Vec<&'a Node>,
    ) {
        if let NodeType::Element(ref data) = self.node_type {
            if pred(data) {
                out.push(self);
            }
        }
        for child in &self.children {
            child.collect_by_predicate(pred, out);
        }
    }
}

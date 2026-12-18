use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outline {
    #[serde(skip)]
    level: u32,
    id: Option<String>,
    title: String,
    children: Vec<Outline>,
}

#[derive(Default)]
pub(super) struct OutlineBuilder {
    outline: Vec<Outline>,
}

impl OutlineBuilder {
    pub(super) fn add_heading(&mut self, level: u32, id: Option<String>, title: String) {
        self.outline.push(Outline {
            level,
            id,
            title,
            children: Vec::new(),
        });
    }

    pub(super) fn finish(self) -> Vec<Outline> {
        let mut iter = self.outline.into_iter().peekable();
        let mut root = Vec::new();

        while let Some(level) = iter.peek().map(|node| node.level) {
            let mut node = iter.next().expect("peeked heading");
            build_children(level, &mut iter, &mut node.children);
            root.push(node);
        }

        root
    }
}

fn build_children(
    parent_level: u32,
    iter: &mut std::iter::Peekable<std::vec::IntoIter<Outline>>,
    out: &mut Vec<Outline>,
) {
    while let Some(level) = iter.peek().map(|node| node.level) {
        if level <= parent_level {
            return;
        }

        let mut node = iter.next().expect("peeked heading");
        build_children(level, iter, &mut node.children);
        out.push(node);
    }
}

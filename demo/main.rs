//! 闪电书签 · RustNotepad 内置示例
//!
//! 这是一个用于展示语法高亮的小程序：
//! 支持标签搜索、优先级排序和简单的统计。

use std::collections::HashMap;
use std::fmt;

/// 书签的重要程度。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low,
    Normal,
    High,
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Priority::Low => "稍后阅读",
            Priority::Normal => "普通",
            Priority::High => "必读",
        };
        write!(f, "{label}")
    }
}

#[derive(Debug, Clone)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    pub tags: Vec<String>,
    pub priority: Priority,
}

pub trait Searchable {
    fn matches(&self, query: &str) -> bool;
}

impl Searchable for Bookmark {
    fn matches(&self, query: &str) -> bool {
        let needle = query.to_lowercase();
        self.title.to_lowercase().contains(&needle)
            || self.tags.iter().any(|tag| tag.eq_ignore_ascii_case(query))
    }
}

#[derive(Default)]
pub struct Library {
    items: Vec<Bookmark>,
}

impl Library {
    pub fn add(&mut self, title: &str, url: &str, tags: &[&str], priority: Priority) {
        self.items.push(Bookmark {
            title: title.to_owned(),
            url: url.to_owned(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
            priority,
        });
    }

    pub fn search(&self, query: &str) -> Vec<&Bookmark> {
        let mut found: Vec<&Bookmark> = self.items.iter().filter(|b| b.matches(query)).collect();
        found.sort_by(|a, b| b.priority.cmp(&a.priority));
        found
    }

    pub fn stats(&self) -> HashMap<&'static str, usize> {
        let mut counts = HashMap::new();
        for item in &self.items {
            let key = match item.priority {
                Priority::High => "high",
                Priority::Normal => "normal",
                Priority::Low => "low",
            };
            *counts.entry(key).or_insert(0) += 1;
        }
        counts
    }
}

fn main() {
    let mut library = Library::default();
    library.add("The Rust Programming Language", "https://doc.rust-lang.org/book/", &["rust", "book"], Priority::High);
    library.add("Rust by Example", "https://doc.rust-lang.org/rust-by-example/", &["rust", "examples"], Priority::Normal);
    library.add("crates.io", "https://crates.io", &["rust", "packages"], Priority::Normal);
    library.add("Are we GUI yet?", "https://areweguiyet.com", &["gui", "rust"], Priority::Low);

    // 搜索包含 "rust" 的书签，并按优先级从高到低输出。
    let results = library.search("rust");
    println!("找到 {} 个结果：", results.len());
    for (index, bookmark) in results.iter().enumerate() {
        println!("{:>2}. [{}] {} — {}", index + 1, bookmark.priority, bookmark.title, bookmark.url);
    }

    let stats = library.stats();
    println!("统计：{:?}", stats);
}

use super::*;
use chrono::Local;
use std::collections::{BTreeMap, HashMap};
#[derive(Clone, Copy)]
pub struct Row {
    pub idx: usize,
    pub top: f32,
    pub group: &'static str,
    pub days: i64,
}
#[derive(Default)]
pub struct Index {
    pub invalid: bool,
    pub counts: HashMap<String, usize>,
    pub tags: BTreeMap<String, usize>,
    pub rows: Vec<Row>,
    pub height: f32,
    pub folder: String,
    pub search: String,
    day: Option<chrono::NaiveDate>,
    stamps: Vec<(String, i64, Vec<String>)>,
}
pub fn tags(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split_whitespace()
        .filter_map(|s| s.strip_prefix('#'))
        .filter_map(|s| {
            let v = s
                .chars()
                .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
                .collect::<String>();
            (!v.is_empty()).then(|| format!("#{}", v.to_lowercase()))
        })
}
impl App {
    pub fn refresh(&mut self) {
        let day = Local::now().date_naive();
        let full = self.index.invalid
            || self.index.day != Some(day)
            || self.index.stamps.len() != self.db.notes.len();
        if !full && self.index.folder == self.folder && self.index.search == self.search {
            return;
        }
        let ids = self.visible();
        let index = &mut self.index;
        if full {
            index.invalid = false;
            index.day = Some(day);
            index.tags.clear();
            index.counts.clear();
            index
                .stamps
                .resize_with(self.db.notes.len(), Default::default);
            for (n, stamp) in self.db.notes.iter().zip(&mut index.stamps) {
                if n.deleted {
                    *index.counts.entry("!".into()).or_default() += 1;
                    continue;
                }
                *index.counts.entry("*".into()).or_default() += 1;
                *index.counts.entry(n.folder.clone()).or_default() += 1;
                if stamp.0 != n.id || stamp.1 != n.time {
                    let mut tags = tags(&n.doc.text).collect::<Vec<_>>();
                    tags.sort();
                    tags.dedup();
                    *stamp = (n.id.clone(), n.time, tags)
                }
                for t in &stamp.2 {
                    *index.tags.entry(t.clone()).or_default() += 1
                }
            }
            for f in &self.db.folders {
                if !f.rule.is_empty() {
                    index.counts.insert(
                        f.id.clone(),
                        self.db
                            .notes
                            .iter()
                            .filter(|n| self.db.matches(n, &f.id))
                            .count(),
                    );
                }
            }
        }
        index.folder.clone_from(&self.folder);
        index.search.clone_from(&self.search);
        index.rows.clear();
        let mut top = 0.;
        let mut last = "";
        for idx in ids {
            let n = &self.db.notes[idx];
            let days = (day - panels::date(n.time).date_naive()).num_days();
            let head = if n.pin {
                "Pinned"
            } else {
                match days {
                    ..=0 => "Today",
                    1 => "Yesterday",
                    2..=7 => "Previous 7 Days",
                    8..=30 => "Previous 30 Days",
                    _ => "Older",
                }
            };
            let group = if last == head {
                ""
            } else {
                top += if last.is_empty() { 36. } else { 49. };
                last = head;
                head
            };
            index.rows.push(Row {
                idx,
                top,
                group,
                days,
            });
            top += if self.db.grid { 146. } else { 62. }
        }
        index.height = top;
    }
}

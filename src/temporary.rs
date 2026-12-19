//! UI state for the review of old files. The scan owns the paths. All groups,
//! individual choices and recycling use indices into that same immutable scan.
use crate::{
    index::Item,
    model::{size, Storage},
};
use std::collections::HashSet;
pub const PAGE: usize = 5;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Temp,
    Logs,
    Media,
    Packages,
    Other,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "Sem extensão",
            Self::Temp => "Arquivos TMP",
            Self::Logs => "Registros e diagnósticos",
            Self::Media => "Imagens e mídia",
            Self::Packages => "Pacotes e instaladores",
            Self::Other => "Outros arquivos",
        }
    }
    pub fn of(f: &Item) -> Self {
        let name = f
            .path
            .rsplit(|&u| u == 92 || u == 47)
            .next()
            .unwrap_or_default();
        let Some(i) = name.iter().rposition(|&u| u == 46) else {
            return Self::Plain;
        };
        if i == 0 || i + 1 == name.len() {
            return Self::Plain;
        }
        let ext = &name[i + 1..];
        let mut suffix = [0u8; 6];
        if ext.len() <= suffix.len() && ext.iter().all(|&u| u < 128) {
            for (b, &u) in suffix.iter_mut().zip(ext) {
                *b = (u as u8).to_ascii_lowercase();
            }
            match &suffix[..ext.len()] {
                b"tmp" | b"temp" => return Self::Temp,
                b"log" | b"dmp" | b"mdmp" | b"etl" | b"trace" | b"evtx" => return Self::Logs,
                b"msi" | b"exe" | b"msix" | b"appx" | b"cab" => return Self::Packages,
                _ => {}
            }
        }
        match f.category {
            0 | 2 | 4 => Self::Media,
            1 => Self::Packages,
            _ => Self::Other,
        }
    }
}

pub fn count(n: usize) -> String {
    if n == 1 {
        "1 arquivo".into()
    } else {
        format!("{n} arquivos")
    }
}
pub struct Group {
    pub kind: Kind,
    pub files: Vec<usize>,
    pub bytes: i64,
    pub marked: usize,
    pub selected: i64,
}
#[derive(Default)]
pub struct Review {
    pub groups: Vec<Group>,
    pub detail: Option<usize>,
    pub page: usize,
    pub total: i64,
    pub selected: i64,
    pub skipped: u64,
    pub checked: bool,
    pub notice: String,
    pub revision: u64,
    pub changed: Option<f32>,
    pub reverse: bool,
}
impl Review {
    pub fn group(&self) -> Option<&Group> {
        self.groups.get(self.detail?)
    }
    pub fn open(&mut self, detail: Option<usize>, page: usize, now: f32) {
        if let Some(i) = detail {
            let Some(group) = self.groups.get(i) else {
                return;
            };
            if page >= group.files.len().div_ceil(PAGE) {
                return;
            }
        }
        self.reverse = detail.is_none() || self.detail == detail && page < self.page;
        self.detail = detail;
        self.page = page;
        self.changed = Some(now);
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn elapsed(&self, now: f32) -> f32 {
        self.changed.map_or(1., |v| (now - v).max(0.))
    }
    pub fn pending(&self) -> bool {
        !self.notice.is_empty() || self.skipped != 0
    }
    pub fn list(rows: &[Item], skipped: u64) -> Self {
        let mut result = Self {
            checked: true,
            skipped,
            ..Self::default()
        };
        for (i, f) in rows.iter().enumerate() {
            let kind = Kind::of(f);
            let n = result
                .groups
                .iter()
                .position(|g| g.kind == kind)
                .unwrap_or_else(|| {
                    result.groups.push(Group {
                        kind,
                        files: Vec::new(),
                        bytes: 0,
                        marked: 0,
                        selected: 0,
                    });
                    result.groups.len() - 1
                });
            let g = &mut result.groups[n];
            g.files.push(i);
            g.bytes += f.size;
            result.total += f.size;
        }
        result.groups.sort_by(|a, b| b.bytes.cmp(&a.bytes));
        result
    }
}
impl Storage {
    pub fn set_temp_results(&mut self, rows: Vec<Item>, mut review: Review, now: f32) {
        review.changed = Some(now);
        review.revision = self.review.revision.wrapping_add(1);
        self.temps = rows;
        self.chosen = HashSet::new();
        self.review = review;
    }
    fn editable(&self) -> bool {
        !self.temp_busy && !self.cleaning && !self.temps.is_empty()
    }
    pub fn toggle_file(&mut self, i: usize) {
        if !self.editable() {
            return;
        }
        let Some(f) = self.temps.get(i) else { return };
        let k = Kind::of(f);
        let Some(g) = self.review.groups.iter_mut().find(|g| g.kind == k) else {
            return;
        };
        if self.chosen.insert(i) {
            self.review.selected += f.size;
            g.marked += 1;
            g.selected += f.size;
        } else {
            self.chosen.remove(&i);
            self.review.selected -= f.size;
            g.marked -= 1;
            g.selected -= f.size;
        }
    }
    pub fn toggle_group(&mut self, i: usize) {
        if !self.editable() {
            return;
        }
        let Some(g) = self.review.groups.get_mut(i) else {
            return;
        };
        let clear = g.files.len() == g.marked;
        for &id in &g.files {
            if clear {
                if self.chosen.remove(&id) {
                    self.review.selected -= self.temps[id].size;
                }
            } else if self.chosen.insert(id) {
                self.review.selected += self.temps[id].size;
            }
        }
        g.selected = if clear { 0 } else { g.bytes };
        g.marked = if clear { 0 } else { g.files.len() };
    }
    pub fn toggle_all(&mut self, clear: bool) {
        if !self.editable() {
            return;
        }
        let clear = clear || self.chosen.len() == self.temps.len();
        if clear {
            self.chosen.clear()
        } else {
            self.chosen = (0..self.temps.len()).collect()
        }
        self.review.selected = if clear { 0 } else { self.review.total };
        for g in &mut self.review.groups {
            g.selected = if clear { 0 } else { g.bytes };
            g.marked = if clear { 0 } else { g.files.len() }
        }
    }
    pub fn finish_temp(&mut self, ids: Vec<usize>, bytes: i64, now: f32) -> String {
        let moved = ids.len();
        let failed = self.chosen.len().saturating_sub(moved);
        let mut msg = match moved {
            0 => "Nenhum arquivo foi movido".to_string(),
            1 => format!("1 arquivo movido para a Lixeira  ·  {}", size(bytes)),
            _ => format!(
                "{moved} arquivos movidos para a Lixeira  ·  {}",
                size(bytes)
            ),
        };
        if failed > 0 {
            msg.push_str(&format!("  ·  {failed} sem alteração"));
        }
        let mut removed = vec![false; self.temps.len()];
        for id in ids {
            removed[id] = true;
        }
        let mut i = 0;
        self.temps.retain(|_| {
            i += 1;
            !removed[i - 1]
        });
        let rows = std::mem::take(&mut self.temps);
        let mut review = Review::list(&rows, self.review.skipped);
        review.notice = msg.clone();
        self.cleaning = false;
        self.set_temp_results(rows, review, now);
        msg
    }
}

#[cfg(any(test, feature = "checks"))]
pub fn example(path: &str, bytes: i64, days: i64) -> Item {
    let path = path.encode_utf16().collect::<Vec<_>>().into_boxed_slice();
    Item {
        category: crate::index::kind(&path),
        path,
        size: bytes,
        stamp: crate::os::cutoff() - (days - 7) * 864000000000,
        prior: -1,
        dir: false,
        direct: false,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Storage {
        let mut s = Storage::default();
        let mut rows = (0..178)
            .map(|i| example(&format!(r"C:\Temp\pasta.{i}\asset"), 100, 8))
            .collect::<Vec<_>>();
        rows.extend([
            example(r"C:\Temp\debug.LOG", 40, 10),
            example(r"C:\Temp\cópia.TMP", 60, 20),
        ]);
        let groups = Review::list(&rows, 2);
        s.set_temp_results(rows, groups, 0.);
        s
    }
    #[test]
    fn groups_and_partial_selection() {
        let mut s = sample();
        assert_eq!(s.review.groups.len(), 3);
        assert_eq!(s.review.groups[0].kind, Kind::Plain);
        assert_eq!(s.review.groups[1].kind, Kind::Temp);
        assert_eq!(s.review.total, 17900);
        assert!(s.chosen.is_empty());
        s.toggle_file(171);
        s.toggle_group(0);
        assert_eq!(s.review.selected, 17800);
        s.toggle_file(153);
        assert_eq!(s.review.groups[0].marked, 177);
        assert_eq!(s.review.groups[0].selected, 17700);
        s.toggle_all(false);
        assert_eq!(s.chosen.len(), 180);
        assert_eq!(s.review.groups[0].selected, 17800);
        s.toggle_group(0);
        assert_eq!(s.review.selected, 100);
        s.toggle_all(true);
        assert_eq!(s.review.selected, 0)
    }
    #[test]
    fn pages_and_cleaning_guard() {
        let mut s = sample();
        s.review.open(Some(0), 35, 1.);
        s.review.open(Some(0), 36, 2.);
        assert_eq!(s.review.page, 35);
        s.toggle_file(177);
        s.toggle_file(178);
        s.cleaning = true;
        s.toggle_group(0);
        s.toggle_all(false);
        s.toggle_file(171);
        assert_eq!(s.chosen.len(), 2);
        assert!(s
            .finish_temp(vec![177], 100, 3.)
            .contains("1 sem alteração"));
        assert_eq!(s.temps.len(), 179);
        assert!(s.chosen.is_empty() && s.review.detail.is_none());
        assert_eq!(s.review.total, 17800);
        s.toggle_file(177);
        assert_eq!(s.review.selected, 40)
    }
}

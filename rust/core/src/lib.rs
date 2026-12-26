//! Platform-independent documents and tabs for the Rust transition.
//! Offsets are Unicode scalar indices, never UTF-8 byte offsets.

use ropey::Rope;
use serde::{Deserialize, Serialize};
use std::{cell::OnceCell, ops::Range};

const HISTORY_LIMIT: usize = 256;

#[derive(Clone)]
struct Snapshot {
    text: Rope,
    state: u64,
    selection: Selection,
}

/// Directed Unicode character offsets. Moving the caret does not change history.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub anchor: usize,
    pub caret: usize,
}

struct Edit {
    before: Snapshot,
    after: Snapshot,
}

pub struct Document {
    pub id: u64,
    pub name: String,
    /// Opaque platform identity: a canonical desktop path or browser import name.
    pub key: Option<String>,
    text: Rope,
    flat: OnceCell<String>,
    state: u64,
    next_state: u64,
    saved_state: Option<u64>,
    selection: Selection,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    transaction: Option<bool>,
}

impl Document {
    pub fn new(id: u64, name: String, key: Option<String>, text: &str) -> Self {
        Self {
            id,
            name,
            key,
            text: Rope::from_str(text),
            flat: OnceCell::new(),
            state: 0,
            next_state: 1,
            saved_state: Some(0),
            selection: Selection::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            transaction: None,
        }
    }

    /// Cached for contiguous-text UI widgets. Core editing never needs flattening.
    pub fn text(&self) -> &str {
        self.flat.get_or_init(|| self.text.to_string())
    }

    pub fn len_chars(&self) -> usize {
        self.text.len_chars()
    }
    pub fn len_bytes(&self) -> usize {
        self.text.len_bytes()
    }
    pub fn len_lines(&self) -> usize {
        self.text.len_lines()
    }
    pub fn revision(&self) -> u64 {
        self.state
    }
    pub fn is_dirty(&self) -> bool {
        self.saved_state != Some(self.state)
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn mark_saved(&mut self, revision: u64) {
        self.saved_state = Some(revision);
    }

    pub fn char_to_byte(&self, index: usize) -> usize {
        self.text.char_to_byte(index.min(self.len_chars()))
    }

    pub fn cursor_position(&self, index: usize) -> (usize, usize) {
        let index = index.min(self.len_chars());
        let line = self.text.char_to_line(index);
        (line + 1, index - self.text.line_to_char(line) + 1)
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            text: self.text.clone(),
            state: self.state,
            selection: self.selection,
        }
    }

    pub fn selection(&self) -> Selection {
        self.selection
    }

    pub fn select(&mut self, anchor: usize, caret: usize) {
        let len = self.len_chars();
        self.selection = Selection {
            anchor: anchor.min(len),
            caret: caret.min(len),
        };
        if self.transaction == Some(true) {
            self.undo.last_mut().unwrap().after.selection = self.selection;
        }
    }

    /// Group a UI input event's delete/insert operations into one undo step.
    pub fn begin_edit(&mut self) {
        self.transaction = Some(false);
    }
    pub fn end_edit(&mut self) {
        self.transaction = None;
    }

    /// Reject invalid ranges without changing content or history.
    pub fn replace(&mut self, range: Range<usize>, text: &str) -> bool {
        if range.start > range.end || range.end > self.len_chars() {
            return false;
        }
        if self.text.slice(range.clone()) == text {
            return false;
        }
        let before = (self.transaction != Some(true)).then(|| self.snapshot());
        self.redo.clear();
        self.text.remove(range.clone());
        self.text.insert(range.start, text);
        self.state = self.next_state;
        self.next_state += 1;
        self.flat.take();
        let caret = range.start + text.chars().count();
        self.selection = Selection {
            anchor: caret,
            caret,
        };
        let after = self.snapshot();
        if let Some(before) = before {
            if self.undo.len() == HISTORY_LIMIT {
                self.undo.remove(0);
            }
            self.undo.push(Edit { before, after });
            if self.transaction.is_some() {
                self.transaction = Some(true);
            }
        } else {
            self.undo.last_mut().unwrap().after = after;
        }
        true
    }

    fn restore(&mut self, snapshot: &Snapshot) {
        self.text = snapshot.text.clone();
        self.state = snapshot.state;
        self.selection = snapshot.selection;
        self.transaction = None;
        self.flat.take();
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.restore(&previous.before);
        self.redo.push(previous);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.restore(&next.after);
        self.undo.push(next);
        true
    }
}

#[derive(Serialize, Deserialize)]
pub struct SavedDocument {
    pub name: String,
    pub key: Option<String>,
    pub text: String,
    pub dirty: bool,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Session {
    pub documents: Vec<SavedDocument>,
    pub active: usize,
}

#[derive(Default)]
pub struct Workspace {
    pub documents: Vec<Document>,
    pub active: usize,
    next_id: u64,
    next_untitled: u64,
}

impl Workspace {
    /// Select existing files without reordering; append new files on the right.
    pub fn open(&mut self, name: String, key: Option<String>, text: &str) -> u64 {
        if key.is_none()
            && let Some(number) = name
                .strip_prefix("Untitled ")
                .and_then(|n| n.parse::<u64>().ok())
        {
            self.next_untitled = self.next_untitled.max(number);
        }
        if let Some(key) = &key
            && let Some(index) = self
                .documents
                .iter()
                .position(|doc| doc.key.as_ref() == Some(key))
        {
            self.active = index;
            return self.documents[index].id;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.documents.push(Document::new(id, name, key, text));
        self.active = self.documents.len() - 1;
        id
    }

    pub fn new_document(&mut self) -> u64 {
        self.open(format!("Untitled {}", self.next_untitled + 1), None, "")
    }

    pub fn active(&self) -> Option<&Document> {
        self.documents.get(self.active)
    }
    pub fn active_mut(&mut self) -> Option<&mut Document> {
        self.documents.get_mut(self.active)
    }

    pub fn close(&mut self, id: u64) {
        if let Some(index) = self.documents.iter().position(|doc| doc.id == id) {
            self.documents.remove(index);
            if index < self.active {
                self.active -= 1;
            }
            self.active = self.active.min(self.documents.len().saturating_sub(1));
        }
    }

    pub fn session(&self) -> Session {
        Session {
            documents: self
                .documents
                .iter()
                .map(|doc| SavedDocument {
                    name: doc.name.clone(),
                    key: doc.key.clone(),
                    text: doc.text().to_owned(),
                    dirty: doc.is_dirty(),
                })
                .collect(),
            active: self.active,
        }
    }

    pub fn restore(session: Session) -> Self {
        let mut workspace = Self::default();
        for saved in session.documents {
            workspace.open(saved.name, saved.key, &saved.text);
            if saved.dirty {
                workspace.active_mut().unwrap().saved_state = None;
            }
        }
        workspace.active = session
            .active
            .min(workspace.documents.len().saturating_sub(1));
        workspace
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(text: &str) -> Document {
        Document::new(0, "test".into(), None, text)
    }

    #[test]
    fn history_keeps_both_selection_directions_even_after_navigation() {
        let mut doc = document("one 🦀\n日本語");
        doc.select(9, 6);
        doc.begin_edit();
        doc.replace(6..9, "");
        doc.replace(6..6, "é");
        doc.select(7, 7);
        doc.end_edit();
        doc.select(0, 0);
        assert!(doc.undo());
        assert_eq!(doc.text(), "one 🦀\n日本語");
        assert_eq!(
            doc.selection(),
            Selection {
                anchor: 9,
                caret: 6
            }
        );
        doc.select(1, 2);
        assert!(doc.redo());
        assert_eq!(doc.text(), "one 🦀\né");
        assert_eq!(
            doc.selection(),
            Selection {
                anchor: 7,
                caret: 7
            }
        );
    }

    #[test]
    fn unicode_edits_and_branching_history() {
        let mut doc = document("Olá 🦀\r\n日本語\n");
        assert!(doc.replace(4..5, "Rust"));
        assert_eq!(doc.text(), "Olá Rust\r\n日本語\n");
        assert_eq!(doc.len_lines(), 3);
        assert!(doc.is_dirty());
        let saved = doc.revision();
        doc.mark_saved(saved);
        assert!(!doc.is_dirty());
        doc.undo();
        assert_eq!(doc.text(), "Olá 🦀\r\n日本語\n");
        assert!(doc.is_dirty());
        doc.redo();
        assert!(!doc.is_dirty());
        doc.undo();
        doc.replace(0..0, "!");
        assert!(!doc.redo());
        assert!(
            doc.is_dirty(),
            "new history branch must not match an old save revision"
        );
    }

    #[test]
    fn invalid_and_identical_edits_do_not_change_history() {
        let mut doc = document("é");
        assert!(!doc.replace(0..2, "bad"));
        assert!(!doc.replace(0..1, "é"));
        assert_eq!(doc.char_to_byte(1), 2);
        assert!(!doc.can_undo());
        assert!(!doc.is_dirty());
    }

    #[test]
    fn selection_replacement_is_one_undo_step() {
        let mut doc = document("original");
        doc.begin_edit();
        doc.replace(0..8, "");
        doc.replace(0..0, "replacement");
        doc.end_edit();
        assert_eq!(doc.text(), "replacement");
        assert!(doc.undo());
        assert_eq!(doc.text(), "original");
        assert!(!doc.can_undo());
        assert!(doc.redo());
        assert_eq!(doc.text(), "replacement");
    }

    #[test]
    fn delayed_save_does_not_clear_newer_edits() {
        let mut doc = document("a");
        doc.replace(1..1, "b");
        let revision = doc.revision();
        doc.replace(2..2, "c");
        doc.mark_saved(revision);
        assert!(doc.is_dirty());
        doc.undo();
        assert!(!doc.is_dirty());
    }

    #[test]
    fn reopen_focuses_without_overwriting_or_reordering() {
        let mut workspace = Workspace::default();
        let first = workspace.open("a".into(), Some("/a".into()), "saved");
        workspace.active_mut().unwrap().replace(0..0, "unsaved ");
        let second = workspace.open("b".into(), Some("/b".into()), "");
        assert_eq!(workspace.open("a".into(), Some("/a".into()), "disk"), first);
        assert_eq!(workspace.active, 0);
        assert_eq!(workspace.active().unwrap().text(), "unsaved saved");
        let third = workspace.new_document();
        assert_eq!(
            workspace
                .documents
                .iter()
                .map(|doc| doc.id)
                .collect::<Vec<_>>(),
            [first, second, third]
        );
        workspace.close(first);
        assert_eq!(workspace.active().unwrap().id, third);
    }

    #[test]
    fn session_restores_unsaved_content_order_and_active_tab() {
        let mut workspace = Workspace::default();
        workspace.open("saved".into(), Some("/saved".into()), "hello\r\n");
        workspace.new_document();
        workspace.active_mut().unwrap().replace(0..0, "🦀");
        let restored = Workspace::restore(workspace.session());
        assert_eq!(restored.active, 1);
        assert!(!restored.documents[0].is_dirty());
        assert!(restored.documents[1].is_dirty());
        assert_eq!(restored.documents[1].text(), "🦀");
    }

    #[test]
    fn edits_match_a_string_reference() {
        let mut doc = document("");
        let mut reference = String::new();
        let mut seed = 42_u64;
        for step in 0..2000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let len = reference.chars().count();
            let start = seed as usize % (len + 1);
            let end = (start + (step % 4)).min(len);
            let text = ["a", "é", "🦀", "\r\n", "日本", ""][step % 6];
            let byte_start = reference
                .char_indices()
                .nth(start)
                .map_or(reference.len(), |(i, _)| i);
            let byte_end = reference
                .char_indices()
                .nth(end)
                .map_or(reference.len(), |(i, _)| i);
            reference.replace_range(byte_start..byte_end, text);
            doc.replace(start..end, text);
            assert_eq!(doc.text(), reference);
        }
    }
}

//! Decides when a config change is previewed on the board and when it is saved.

pub const PREVIEW_MIN_MS: u64 = 100;
pub const SAVE_AFTER_MS: u64 = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Out {
    Preview,
    Save,
}

#[derive(Default)]
pub struct Autosave {
    preview_pending: bool,
    dirty: bool,
    last_change: u64,
    last_preview: Option<u64>,
}

impl Autosave {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn changed(&mut self, now_ms: u64) {
        self.preview_pending = true;
        self.dirty = true;
        self.last_change = now_ms;
    }

    pub fn poll(&mut self, now_ms: u64) -> Vec<Out> {
        let mut out = Vec::new();
        if self.preview_pending
            && self
                .last_preview
                .is_none_or(|t| now_ms.saturating_sub(t) >= PREVIEW_MIN_MS)
        {
            self.preview_pending = false;
            self.last_preview = Some(now_ms);
            out.push(Out::Preview);
        }
        if self.dirty && now_ms.saturating_sub(self.last_change) >= SAVE_AFTER_MS {
            self.dirty = false;
            out.push(Out::Save);
        }
        out
    }

    /// On exit: the save carries the latest config, so a pending preview is dropped too.
    pub fn flush(&mut self) -> Option<Out> {
        self.preview_pending = false;
        std::mem::take(&mut self.dirty).then_some(Out::Save)
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_change_previews_then_saves() {
        let mut a = Autosave::new();
        a.changed(0);
        assert_eq!(a.poll(0), vec![Out::Preview]);
        assert_eq!(a.poll(1999), vec![]);
        assert_eq!(a.poll(2000), vec![Out::Save]);
        assert_eq!(a.poll(5000), vec![]);
    }

    #[test]
    fn drag_is_throttled() {
        let mut a = Autosave::new();
        let mut previews = 0;
        for t in (0..=1000).step_by(10) {
            a.changed(t);
            let out = a.poll(t);
            assert!(!out.contains(&Out::Save));
            previews += out.iter().filter(|o| **o == Out::Preview).count();
        }
        assert!((9..=11).contains(&previews), "previews = {previews}");
        for t in (1010..3000).step_by(10) {
            assert!(!a.poll(t).contains(&Out::Save), "save at {t}");
        }
        let saves = a.poll(3000).iter().filter(|o| **o == Out::Save).count();
        assert_eq!(saves, 1);
    }

    #[test]
    fn flush_saves_only_when_dirty() {
        let mut a = Autosave::new();
        assert_eq!(a.flush(), None);
        a.changed(0);
        assert_eq!(a.flush(), Some(Out::Save));
        assert!(!a.is_dirty());
        assert_eq!(a.poll(5000), vec![]);
    }

    #[test]
    fn last_change_previewed() {
        let mut a = Autosave::new();
        a.changed(0);
        a.poll(0);
        a.changed(50);
        assert_eq!(a.poll(60), vec![]);
        assert_eq!(a.poll(100), vec![Out::Preview]);
    }
}

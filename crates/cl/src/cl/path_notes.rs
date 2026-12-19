//! The builder's notes (moved from `path.rs` by #7479, the 400-line
//! law), and the notes named after the fact (#7479): a law that states
//! its verdict once per path (`note_once`) can be read per level when
//! the caller prefixes what one level said. Provenance: our own path
//! container; no outside source.

use super::PathBuilder;

impl PathBuilder {
    /// State something about the path being built (M8.1): a
    /// substitution the moves alone cannot show - an entry motion that
    /// could not be honored and the motion taken in its place. Notes
    /// ride the finished path to the status line; they are never
    /// geometry and never posted. Log, never silence.
    pub fn note(&mut self, msg: impl Into<String>) {
        self.notes.push(msg.into());
    }

    /// [`note`](Self::note) unless the very same statement was already
    /// made on this path: a law that fires per level or per pass is
    /// said once, not once per occurrence.
    pub fn note_once(&mut self, msg: &str) {
        if !self.notes.iter().any(|n| n == msg) {
            self.notes.push(msg.to_owned());
        }
    }

    /// The notes stated so far.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Prefix every note stated since `mark` (an earlier
    /// `notes().len()`) with `prefix`. A prefixed note no longer equals
    /// its bare text, so the next occurrence of the same law, at a later
    /// level, is stated again under its own prefix. A `mark` past the end
    /// touches nothing.
    pub fn tag_notes_since(&mut self, mark: usize, prefix: &str) {
        for n in self.notes.iter_mut().skip(mark) {
            n.insert_str(0, prefix);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::cl::PathBuilder;
    use crate::geometry::Point3;

    #[test]
    fn a_tagged_note_is_said_again_at_the_next_level() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 0.0));
        b.note_once("before");
        let mark = b.notes().len();
        b.note_once("entry: blocked");
        b.tag_notes_since(mark, "level R 3.000: ");
        let mark = b.notes().len();
        b.note_once("entry: blocked");
        b.tag_notes_since(mark, "level R 2.000: ");
        b.tag_notes_since(99, "never: ");
        assert_eq!(b.notes(), ["before", "level R 3.000: entry: blocked", "level R 2.000: entry: blocked"]);
    }
}

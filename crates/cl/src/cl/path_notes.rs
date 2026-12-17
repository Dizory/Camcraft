//! The builder's notes, named after the fact (#7479): a law that states
//! its verdict once per path (`note_once`) can be read per level when
//! the caller prefixes what one level said. Provenance: our own path
//! container; no outside source.

use super::PathBuilder;

impl PathBuilder {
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

//! #6570 / #6571: the favourites and the defaults of the two libraries
//! (machines now, posts next): the person's marks on the shipped and own
//! entries, kept per user in `prefs.json` beside the theme. An id is the
//! text that names the entry (a machine's mount path, a post's name); the
//! file may name an entry that is gone, so nothing here resolves an id.
//! A mark is a view of the catalogue: it queues no command, never touches a
//! document, and never changes which machine or post writes a program.
//! Provenance: our own design (plans/6570-6571, slice 6); no HSMWorks
//! material involved.

use serde::{Deserialize, Serialize};

/// The marks of the two libraries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryPrefs {
    /// Machine ids that carry a star, in the order they were starred.
    pub favorite_machines: Vec<String>,
    /// The machine the person made the default, if any.
    pub default_machine: Option<String>,
    /// Post ids that carry a star.
    pub favorite_posts: Vec<String>,
    /// The post the person made the default, if any.
    pub default_post: Option<String>,
}

/// The four keys of the file, each written only when it holds something.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LibraryDisk {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    favorite_machines: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_machine: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    favorite_posts: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_post: Option<String>,
}

/// `ids` without a blank or a repeat.
fn clean(ids: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        if !id.trim().is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

impl LibraryPrefs {
    pub(crate) fn to_disk(&self) -> LibraryDisk {
        LibraryDisk {
            favorite_machines: self.favorite_machines.clone(),
            default_machine: self.default_machine.clone(),
            favorite_posts: self.favorite_posts.clone(),
            default_post: self.default_post.clone(),
        }
    }

    /// Read the keys. A blank or repeated id is dropped; an id that names
    /// nothing any more stays (the page says "missing").
    pub(crate) fn from_disk(d: LibraryDisk) -> Self {
        Self {
            favorite_machines: clean(d.favorite_machines),
            default_machine: d.default_machine.filter(|i| !i.trim().is_empty()),
            favorite_posts: clean(d.favorite_posts),
            default_post: d.default_post.filter(|i| !i.trim().is_empty()),
        }
    }

    /// Star or unstar machine `id`. Returns whether it is starred now.
    pub fn toggle_machine(&mut self, id: &str) -> bool {
        toggle(&mut self.favorite_machines, id)
    }

    /// Star or unstar post `id`. Returns whether it is starred now.
    pub fn toggle_post(&mut self, id: &str) -> bool {
        toggle(&mut self.favorite_posts, id)
    }

    #[must_use]
    pub fn machine_is_favorite(&self, id: &str) -> bool {
        self.favorite_machines.iter().any(|i| i == id)
    }

    #[must_use]
    pub fn post_is_favorite(&self, id: &str) -> bool {
        self.favorite_posts.iter().any(|i| i == id)
    }
}

fn toggle(ids: &mut Vec<String>, id: &str) -> bool {
    if let Some(at) = ids.iter().position(|i| i == id) {
        ids.remove(at);
        false
    } else if id.trim().is_empty() {
        false
    } else {
        ids.push(id.to_owned());
        true
    }
}

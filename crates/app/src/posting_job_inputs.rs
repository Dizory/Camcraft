//! Press-time disk inputs for the post job.
//! Provenance: CamCraft's post-job review and its existing post and path rules.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::PostRequest;
use crate::posting;
use crate::schema::PostRef;

type Scripts = BTreeMap<String, Result<String, String>>;

thread_local! {
    static SNAPSHOT: RefCell<Option<Arc<Scripts>>> = const { RefCell::new(None) };
}

/// The exact file-backed scripts and output identities of one Post press.
#[derive(Clone)]
pub struct Inputs {
    scripts: Arc<Scripts>,
    destination: Arc<Result<Destination, String>>,
}

impl std::fmt::Debug for Inputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inputs").field("script_count", &self.scripts.len()).finish_non_exhaustive()
    }
}

impl Inputs {
    /// Capture external inputs once, on the caller's thread.
    pub fn capture(world: &World, request: &PostRequest) -> Self {
        let mounts = crate::setup_mount::program_mounts(world, true);
        let mut scripts = Scripts::new();
        for post in mounts.iter().map(|mount| mount.post.clone()).chain(mounts.is_empty().then(|| posting::post_of(world))) {
            if let PostRef::File(path) = post {
                scripts.entry(path).or_insert_with_key(|path| read_script(path));
            }
        }
        let split = crate::posting::setup_change::split(world, mounts).len() > 1;
        Self { scripts: Arc::new(scripts), destination: Arc::new(Destination::capture(request, split)) }
    }

    /// Check the disk before a queued or failed-copy job falls back to the window.
    pub fn verify(&self) -> Result<(), String> {
        self.verify_scripts()?;
        self.destination()?.verify()
    }

    pub(super) fn verify_outputs(&self, outputs: &[&Path]) -> Result<Vec<PathBuf>, String> {
        self.verify_scripts()?;
        let destination = self.destination()?;
        destination.verify_folder()?;
        outputs.iter().map(|path| destination.checked_target(path)).collect()
    }

    fn destination(&self) -> Result<&Destination, String> {
        self.destination.as_ref().as_ref().map_err(Clone::clone)
    }

    /// Compare the file-backed sources before reporting the worker’s verdict.
    pub fn verify_scripts(&self) -> Result<(), String> {
        for (path, staged) in self.scripts.iter() {
            if &read_script(path) != staged {
                return Err(format!("post script {path} changed while the post was checking it; press Post again"));
            }
        }
        Ok(())
    }

    pub(super) fn with_scripts<T>(&self, check: impl FnOnce() -> T) -> T {
        struct Restore(Option<Arc<Scripts>>);
        impl Drop for Restore {
            fn drop(&mut self) {
                SNAPSHOT.with(|slot| slot.replace(self.0.take()));
            }
        }
        let _restore = Restore(SNAPSHOT.with(|slot| slot.replace(Some(Arc::clone(&self.scripts)))));
        check()
    }
}

fn read_script(path: &str) -> Result<String, String> {
    crate::session_files::read_post(path).map_err(|err| format!("post script {path}: {err}"))
}

pub(in crate::posting) fn snapshot_script(path: &str) -> Option<Result<String, String>> {
    SNAPSHOT.with(|slot| {
        let slot = slot.borrow();
        slot.as_ref().map(|scripts| {
            scripts.get(path).cloned().unwrap_or_else(|| Err(format!("post script {path} was not captured for this post")))
        })
    })
}

/// The worker's script readers must bypass caches keyed by a disk path.
pub(crate) fn using_script_snapshot() -> bool {
    SNAPSHOT.with(|slot| slot.borrow().is_some())
}

#[derive(PartialEq, Eq)]
struct Directory {
    resolved: PathBuf,
    #[cfg(unix)]
    device_and_inode: (u64, u64),
    #[cfg(not(unix))]
    created: std::time::SystemTime,
}

impl Directory {
    fn read(path: &Path) -> std::io::Result<Self> {
        let resolved = path.canonicalize()?;
        let meta = std::fs::metadata(&resolved)?;
        if !meta.is_dir() {
            return Err(std::io::Error::from(std::io::ErrorKind::NotADirectory));
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            resolved,
            #[cfg(unix)]
            device_and_inode: (meta.dev(), meta.ino()),
            #[cfg(not(unix))]
            created: meta.created()?,
        })
    }
}

/// A generated output that was a symlink at the press. A broken existing
/// link retains its refusal so it cannot silently become a usable target.
type Links = BTreeMap<PathBuf, Result<PathBuf, std::io::ErrorKind>>;

struct Destination {
    folder: PathBuf,
    original: Directory,
    links: Links,
    single: Option<PathBuf>,
}

impl Destination {
    fn capture(request: &PostRequest, split: bool) -> Result<Self, String> {
        let target = request.target();
        let (folder, single) = match request {
            PostRequest::Program(_) => {
                let parent = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
                (parent, (!split).then(|| target.to_path_buf()))
            }
            PostRequest::PerOp { .. } => (target, None),
        };
        let original = Directory::read(folder).map_err(|err| format!("cannot write {}: {err}", target.display()))?;
        let links = if let Some(path) = &single {
            let mut links = Links::new();
            if let Some(to) = link_target(path) {
                links.insert(path.clone(), to);
            }
            links
        } else {
            folder_links(folder).map_err(|err| format!("cannot read post destination {}: {err}", folder.display()))?
        };
        Ok(Self { folder: folder.to_path_buf(), original, links, single })
    }

    fn verify_folder(&self) -> Result<(), String> {
        if Directory::read(&self.folder).ok().as_ref() != Some(&self.original) {
            return Err(changed(&self.folder));
        }
        Ok(())
    }

    fn verify(&self) -> Result<(), String> {
        self.verify_folder()?;
        if let Some(path) = &self.single {
            self.verify_link(path)?;
        } else {
            let now = folder_links(&self.folder).map_err(|_| changed(&self.folder))?;
            if self.links != now {
                return Err(changed(&self.folder));
            }
        }
        Ok(())
    }

    fn checked_target(&self, path: &Path) -> Result<PathBuf, String> {
        let file_name = path.file_name().ok_or_else(|| format!("{}: no file name", path.display()))?;
        match self.verify_link(path)? {
            Some(target) => target.map_err(|err| format!("cannot write {}: the link's target cannot be resolved: {err}", path.display())),
            None => Ok(self.original.resolved.join(file_name)),
        }
    }

    fn verify_link(&self, path: &Path) -> Result<Option<std::io::Result<PathBuf>>, String> {
        // read_dir and generated names can differ by a leading "./".
        let before = self.links.get(path).or_else(|| {
            path.file_name().and_then(|name| self.links.get(&self.folder.join(name)))
        });
        let current = read_link_target(path);
        if current.as_ref().map(link_stamp).as_ref() != before {
            return Err(changed(path));
        }
        Ok(current)
    }
}

fn changed(path: &Path) -> String {
    format!("post destination {} changed while the post was checking it; press Post again", path.display())
}

fn link_target(path: &Path) -> Option<Result<PathBuf, std::io::ErrorKind>> {
    read_link_target(path).as_ref().map(link_stamp)
}

fn read_link_target(path: &Path) -> Option<std::io::Result<PathBuf>> {
    match path.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => Some(path.canonicalize()),
        _ => None,
    }
}

fn link_stamp(result: &std::io::Result<PathBuf>) -> Result<PathBuf, std::io::ErrorKind> {
    result.as_ref().cloned().map_err(std::io::Error::kind)
}

fn folder_links(folder: &Path) -> std::io::Result<Links> {
    let mut links = Links::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_symlink() {
            let path = entry.path();
            links.insert(path.clone(), path.canonicalize().map_err(|err| err.kind()));
        }
    }
    Ok(links)
}

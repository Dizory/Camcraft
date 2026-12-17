//! #7054 S3: the post runs on a worker, on a copy of the document, so the
//! window does not freeze while the program is checked. The worker writes
//! nothing: the checked program comes back here, and this thread writes it,
//! only if the document is still the one of the press. Cancel, a new
//! document and a newer press drop the job, so nothing is written and the
//! previous file stays. What the job cannot take posts in the window, as
//! before (`posting::job::in_window`, `document_copy::NotCopyable`).
//! Ephemeral UI state: never a command, never in the project file.
//! Provenance: our own code over std's mpsc and threads, the pattern of
//! `gen_worker`; no HSMWorks material.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;

use camcraft_app::clock::Instant;
use camcraft_app::document_copy::{DocumentPrint, Staged};
use camcraft_app::jobs::BeforeRun;
use camcraft_app::posting::{
    self,
    job::{self, Checked, InWindow, PostRequest, Published},
};

use crate::egui_app::post_dialog::PostDialogState;
use crate::state::State;

mod land;

/// The status line while the job runs.
pub(crate) const CHECKING: &str = "Post: checking the program - nothing is written yet";
/// The status line while a new post waits for the stopped one.
pub(crate) const WAITING: &str = "the post waits for the cancelled check to stop";
pub(crate) const CANCELLED: &str = "post cancelled - nothing was written, the previous file stays";
/// The refusal of a post whose document changed while it ran.
pub(crate) const STALE: &str = "the document changed while the post was checking it; press Post again";
/// How long the Jobs tab keeps the end of a post, in seconds.
const SHOW_SECS: f64 = 8.0;

/// The document's cheap identity: the history, its top, its length and the
/// document version. The [`DocumentPrint`] is the authority behind it.
type Stamp = (u64, Option<u64>, usize, u64);

/// One press of Post and the document it was made on.
struct Asked {
    request: PostRequest,
    stamp: Stamp,
    print: DocumentPrint,
    /// The Post dialog of the press: a refusal brings it back.
    dialog: Option<PostDialogState>,
    since: Instant,
}

struct Running {
    asked: Asked,
    rx: Receiver<Checked>,
    worker: JoinHandle<()>,
}

/// How a post of the job ended, for the Jobs tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostEnd {
    Written,
    /// Refused, failed or out of date: nothing was written.
    Refused,
    Cancelled,
}

/// The post job: one check at a time, and one press that waits for it.
#[derive(Default)]
pub struct PostJobs {
    /// Off (the default) posts in the window: tests and headless runs see
    /// the file as soon as the queue drains. The shell turns it on.
    pub background: bool,
    running: Option<Running>,
    queued: Option<Asked>,
    /// A dropped check: it has no listener, and runs to its end.
    stopping: Option<JoinHandle<()>>,
    ended: Option<(PostEnd, Instant)>,
    /// For tests: runs on the next worker before its check.
    pub(crate) before: Option<BeforeRun>,
}

/// What the card and the Jobs row show of the post.
#[derive(Clone, Debug, PartialEq)]
pub struct PostProgress {
    /// "Posting part.nc".
    pub name: String,
    /// It waits for the cancelled check to stop.
    pub waiting: bool,
    pub secs: f64,
}

impl PostJobs {
    /// A post is checked or waits.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.running.is_some() || self.queued.is_some()
    }

    /// Drop the running check and the waiting press: nothing of them is
    /// written. Returns whether there was one.
    pub(crate) fn stop(&mut self) -> bool {
        let was = self.busy();
        self.queued = None;
        self.ended = None;
        if let Some(run) = self.running.take() {
            self.stopping = Some(run.worker);
        }
        was
    }

    /// The dropped check still runs on its worker.
    fn stopping(&mut self) -> bool {
        if self.stopping.as_ref().is_some_and(JoinHandle::is_finished) {
            self.stopping = None;
        }
        self.stopping.is_some()
    }

    /// How the last post ended and how many seconds ago, for a short time.
    pub(crate) fn ended(&self) -> Option<(PostEnd, f64)> {
        self.ended.map(|(end, at)| (end, at.elapsed().as_secs_f64())).filter(|(_, ago)| *ago < SHOW_SECS)
    }
}

#[cfg(test)]
thread_local! {
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// For tests: how often this thread read the whole document for a post.
#[cfg(test)]
pub(crate) fn document_reads() -> usize {
    READS.with(std::cell::Cell::get)
}

fn count_read() {
    #[cfg(test)]
    READS.with(|n| n.set(n.get() + 1));
}

#[cfg(test)]
impl PostJobs {
    /// Wait until the dropped check has ended.
    pub(crate) fn join_stopped(&mut self) {
        if let Some(worker) = self.stopping.take() {
            let _ = worker.join();
        }
    }

    /// Wait until the running check has sent its answer, and keep it there.
    pub(crate) fn wait_checked(&self) {
        while self.running.as_ref().is_some_and(|r| !r.worker.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// Give the running job this answer (`None`: its worker is lost).
    pub(crate) fn answer(&mut self, checked: Option<Checked>) {
        let (tx, rx) = mpsc::channel();
        if let Some(checked) = checked {
            let _ = tx.send(checked);
        }
        if let Some(run) = self.running.as_mut() {
            run.rx = rx;
        }
    }
}

impl State {
    /// The post in work, `None` while there is none.
    #[must_use]
    pub fn post_progress(&self) -> Option<PostProgress> {
        let jobs = &self.post_jobs;
        let asked = jobs.running.as_ref().map(|r| &r.asked).or(jobs.queued.as_ref())?;
        let what = match &asked.request {
            PostRequest::Program(path) => path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            PostRequest::PerOp { program, .. } => program.clone(),
        };
        Some(PostProgress { name: format!("Posting {what}"), waiting: jobs.running.is_none(), secs: asked.since.elapsed().as_secs_f64() })
    }

    fn post_stamp(&self) -> Stamp {
        (self.history.identity(), self.history.top_id(), self.history.done_len(), self.doc_version)
    }

    /// The document is still the one of this press.
    fn still_asked(&self, asked: &Asked) -> bool {
        count_read();
        self.post_stamp() == asked.stamp && asked.print.still(&self.world)
    }

    /// Post, or be refused by name. On the job when background posting is
    /// on and the job can take it, else here and now. A new press ends the
    /// post that is in work.
    pub(crate) fn post(&mut self, request: PostRequest) {
        self.post_jobs.stop();
        if !self.post_jobs.background {
            self.post_in_window(request, None);
            return;
        }
        match job::in_window(&self.world, &request) {
            None => {}
            Some(InWindow::Refuses) => {
                self.post_in_window(request, None);
                return;
            }
            Some(InWindow::Because(cause)) => {
                self.post_in_window(request, Some(&cause));
                return;
            }
        }
        count_read();
        match Staged::of(&self.world).and_then(|staged| Ok((staged.print()?, staged))) {
            Ok((print, staged)) => {
                let asked = Asked { request, stamp: self.post_stamp(), print, dialog: None, since: Instant::now() };
                if self.post_jobs.stopping() {
                    *self.status = WAITING.to_owned();
                    self.post_jobs.queued = Some(asked);
                } else {
                    self.start_check(asked, staged);
                }
            }
            Err(why) => {
                self.post_in_window(request, Some(&why.cause));
            }
        }
    }

    fn start_check(&mut self, asked: Asked, staged: Staged) {
        let (tx, rx) = mpsc::channel();
        let (request, before) = (asked.request.clone(), self.post_jobs.before.take());
        // A send with no listener (Cancel) is dropped, by design.
        let work = move || drop(tx.send(job::check(staged, request, before)));
        match std::thread::Builder::new().name("post".into()).spawn(work) {
            Ok(worker) => {
                *self.status = CHECKING.to_owned();
                self.post_jobs.running = Some(Running { asked, rx, worker });
            }
            Err(e) => {
                let out = self.post_in_window(asked.request, Some(&format!("no worker could start: {e}")));
                self.return_dialog(asked.dialog, out);
            }
        }
    }

    /// The post in the window: the whole post on this thread. `cause`: why
    /// it did not run on the job. Returns whether a program went out.
    fn post_in_window(&mut self, request: PostRequest, cause: Option<&str>) -> bool {
        count_read();
        let out = match request {
            PostRequest::Program(path) => {
                let result = posting::post_mounts(&self.world, &path);
                self.show_program_post(path, result)
            }
            PostRequest::PerOp { dir, program } => {
                let result = posting::post_per_op(&self.world, &dir, &program).map(|files| {
                    let left = posting::leftover_files(&dir, &program, &files);
                    (files, left)
                });
                self.show_per_op_post(dir, result)
            }
        };
        if let Some(cause) = cause {
            diag_warn!("the post ran in the window: {cause}");
            if out {
                self.status.push_str(&format!("; the post ran in the window: {cause}"));
            }
        }
        out
    }

    /// Hold the Post dialog while its post is in work (#7054). Returns
    /// whether a post is in work; then its result comes later.
    pub(crate) fn hold_post_dialog(&mut self) -> bool {
        let jobs = &mut self.post_jobs;
        let Some(asked) = jobs.running.as_mut().map(|r| &mut r.asked).or(jobs.queued.as_mut()) else { return false };
        asked.dialog = self.post_dialog.take();
        true
    }

    /// A refusal brings the dialog of the press back, with its word, as
    /// the post in the window keeps it open. A newer dialog stays.
    fn return_dialog(&mut self, dialog: Option<PostDialogState>, out: bool) {
        if let (false, None, Some(mut dialog)) = (out, &self.post_dialog, dialog) {
            dialog.error = Some(crate::status_reasons::word_line("Post refused"));
            self.post_dialog = Some(dialog);
        }
    }

    /// The user's Cancel on the card or the Jobs row.
    pub(crate) fn cancel_post(&mut self) {
        if self.post_jobs.stop() {
            self.post_jobs.ended = Some((PostEnd::Cancelled, Instant::now()));
            *self.status = CANCELLED.to_owned();
        }
    }

    /// Once a frame: write a checked post, then start the waiting press.
    pub(crate) fn poll_post_job(&mut self) {
        if let Some(run) = &self.post_jobs.running {
            let checked = match run.rx.try_recv() {
                Ok(checked) => checked,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Checked::Refused(job::STOPPED.to_owned()),
            };
            if let Some(run) = self.post_jobs.running.take() {
                self.land_post(run.asked, checked);
            }
        } else if self.post_jobs.queued.is_some() && !self.post_jobs.stopping()
            && let Some(asked) = self.post_jobs.queued.take()
        {
            // The press was made on the document of that moment.
            match Staged::of(&self.world) {
                Ok(staged) if self.still_asked(&asked) => self.start_check(asked, staged),
                _ => self.refuse_stale(asked.request),
            }
        }
    }

    /// The one place where a checked post is written. The document must
    /// still be the one of the press, whatever the check says: an answer
    /// about an older document is not shown as one about this document.
    fn land_post(&mut self, asked: Asked, checked: Checked) {
        if !self.still_asked(&asked) {
            return self.refuse_stale(asked.request);
        }
        let published = match checked {
            Checked::Passed(post) => job::publish(post),
            Checked::Refused(why) => Err(why),
            Checked::NotCopied(why) => {
                let out = self.post_in_window(asked.request, Some(&why.cause));
                return self.end_post(asked.dialog, out);
            }
        };
        let out = match (published, asked.request) {
            (Ok(Published::Mounts(files)), request) => self.show_program_post(request.target().to_path_buf(), Ok(files)),
            (Ok(Published::PerOp(files, left)), request) => self.show_per_op_post(request.target().to_path_buf(), Ok((files, left))),
            (Err(why), PostRequest::Program(path)) => self.show_program_post(path, Err(why)),
            (Err(why), PostRequest::PerOp { dir, .. }) => self.show_per_op_post(dir, Err(why)),
        };
        self.end_post(asked.dialog, out);
    }

    fn end_post(&mut self, dialog: Option<PostDialogState>, out: bool) {
        self.post_jobs.ended = Some((if out { PostEnd::Written } else { PostEnd::Refused }, Instant::now()));
        self.return_dialog(dialog, out);
    }

    /// Nothing is written: the document is not the one of the press.
    fn refuse_stale(&mut self, request: PostRequest) {
        diag_warn!("post not written: {STALE}");
        *self.status = format!("post not written - {STALE}");
        let target: PathBuf = request.target().to_path_buf();
        self.post_refusal = Some(crate::egui_app::post_refusal::PostRefusal::new(self, target, STALE.to_owned()));
        self.post_jobs.ended = Some((PostEnd::Refused, Instant::now()));
    }
}

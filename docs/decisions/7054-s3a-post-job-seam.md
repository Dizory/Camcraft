## #7054 - S3a: the post job of the app (check on a copy, then publish)

Slice S3a of part 2 (the post job). App code only, with no caller in the
window. It stands on S1 (the document copy).

**What was decided**

- `posting::job::check` runs the post's own path (`post_mounts_with` and
  `per_op_by_setup` with `write` false) on the document copy. It is not a
  second gate. Its result `Unwritten` has private fields: only `check`
  makes one, and only `publish` reads one. `publish` is the only function
  of the job that writes.
- `publish` shares the atomic single-file and multi-file writers with the
  post in the window.
  The earlier files of the folder are read after the write.
- `in_window` names the posts that the job does not take: a native Agie
  job (`agie_one_mount`, one function for the dialog's hold and for the
  job) and a post that refuses before any long check. Such a post runs in
  the window, so its refusal has the same words and the same place in the
  order. The worker also keeps the synchronous destination preflight if a
  per-operation folder disappears after dispatch.
- A panic in the check is a refusal by name (`STOPPED`).
- `DocumentPrint` is the length and two 64-bit hashes of the project text,
  with the incoming-stock acknowledgements. `still` stages the document
  again and compares. A document that cannot be staged any more (for
  example, a session post was opened) is not the same document.

**What was dropped**

- A compare of the whole project text: it keeps a second copy of the text
  in memory for the time of the job.

**Cost to change later**

Low. The seam has three functions and one request type.

## Independent review fixes

- Capture file-backed post sources at dispatch and use those bytes for every
  worker read, including the offset and rotation checks. Compare them with
  the current sources at landing. The stored document and mounted tool and
  machine snapshots keep their existing meaning.
- Capture the output directory's identity and relevant symbolic links.
  Recheck the directory and the actual outputs before publication, and
  write to those verified targets. Leave
  duplicate destination aliases to the separate shared-writer issue.
- Keep the synchronous destination refusal in the per-operation check, after
  script resolution and before the program gate. The dialog hold remains
  independent of the destination.

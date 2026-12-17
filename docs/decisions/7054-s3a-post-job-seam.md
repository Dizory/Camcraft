## #7054 - S3a: the post job of the app (check on a copy, then publish)

Slice S3a of part 2 (the post job). App code only, with no caller in the
window. It stands on S1 (the document copy).

**What was decided**

- `posting::job::check` runs the post's own path (`post_mounts_with` and
  `per_op_by_setup` with `write` false) on the document copy. It is not a
  second gate. Its result `Unwritten` has private fields: only `check`
  makes one, and only `publish` reads one. `publish` is the only function
  of the job that writes.
- `publish` uses `write_one` for one program and `write_all` for several
  mounts and for one file per operation, as the post in the window does.
  The earlier files of the folder are read after the write.
- `in_window` names the posts that the job does not take: a native Agie
  job (`agie_one_mount`, one function for the dialog's hold and for the
  job) and a post that refuses before any long check. Such a post runs in
  the window, so its refusal has the same words and the same place in the
  order. A per-operation destination that is no folder is one of them: the
  check does not read the destination, so a check on the job would report
  a different problem first.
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

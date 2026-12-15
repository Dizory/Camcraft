## #7085 - A project file that saves also opens: the cache_gz limit grows with the payload

**What was decided.** `open` keeps a guard on each `cache_gz` payload, but
the limit is no longer a fixed 64 MiB. A payload may expand to 64 MiB, or
to 64 times its own gzip size, whichever is larger
(`cache_codec::decompressed_limit`). Save uses the same function: when a
cache would expand past that limit (a path so regular that its gzip
stream looks like a bomb), save writes it inline in `cache` instead of
`cache_gz`. Thus every file that save writes is a file that `open` reads.

**Why.** The 64 MiB cap guards against a small, crafted or corrupt file
that expands without bound when it opens (#5902 review). Save did not
know about the cap. A long 3D Finish at a fine tolerance has a cache JSON
above 64 MiB. Save wrote it, and `open` refused the file as malformed: the
user lost the generated paths, or thought that the file was corrupt. A
toolpath's JSON compresses about 5 to 15 times (a self-made 3D Finish of
446 813 moves: 12.4 times). A gzip bomb expands by hundreds
of times. A cap in proportion to the compressed size separates the two,
and it bounds what a file can make `open` allocate to a multiple of the
file's own size. The 64 MiB floor keeps every file that opened before
this change openable.

**Considered and dropped.**
- A larger fixed cap (for example 1 GiB): a bigger part crosses it again,
  and a small file could still expand to the full cap.
- Refuse the save when a cache is too large: the user then cannot save
  the work at all. The inline fallback always saves and opens.
- A total budget for all caches of one file: it needs a state passed
  through `validate.rs` and `apply.rs`, which are at or past the 400-line
  limit. The proportional cap already bounds the total by 64 times the
  file size, plus the old 64 MiB floor for each cache.
- Streaming the gzip stream into the JSON parser: it saves one buffer,
  but it does not bound the parsed path. The cap is still needed.

**Cost to change later.** The ratio is one constant (`MAX_EXPANSION`). A
lower ratio makes more regular caches go inline (larger files, never
unreadable ones). A higher ratio loosens the bomb guard. No file format
change: older builds open the new files when each cache is at most
64 MiB, as before.

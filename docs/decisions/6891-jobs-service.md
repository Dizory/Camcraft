## #6891 - One generation job service in app for the GUI and MCP

**Decided.** A new app module `camcraft_app::jobs` is the one service for a
single-operation generation job:

- `GenRun`: the handle of one job. It holds the operation name, the inputs
  that the job read (`GenRead`), the cancel flag and the progress counter.
- `jobs::start`: runs a `StagedGeneration` on a worker thread and gives
  the outcome to a sink of the caller. A panic in the generator becomes a
  refusal by name. If no thread starts, the job runs on the caller's
  thread (`Started::Here`).
- `jobs::land`: the one landing. A cancelled run lands nothing and
  records nothing. A background result whose operation changed while it
  ran is discarded and not recorded. A success goes through the History as
  one undo step. A refusal goes on the operation through `record_refusal`
  (#6876), and the result says if a record was written and if the
  operation reads Failed.
- `jobs::lost`: the refusal of a worker that ended without a result.

The GUI (`crates/ui/src/gen_worker.rs`, `gen_worker/land.rs`) and the MCP
background lane (`crates/app/src/mcp/background.rs`) use this service. Each
keeps its own queue and its own text and log.

**Why.** The issue asks that landing and failure recording are in one
place, for the GUI and MCP. The two runners had two copies of the thread,
the cancel flag and the landing. The copies differed: the GUI did not
record a worker that stopped without a result, and the MCP worker had no
progress counter. The logic is in app, not in the UI, so it adds no
front-end bypass (the spirit of #6886): `history.execute` leaves
`gen_worker/land.rs` and `mcp/background.rs`, and the UI adds no
`flecs_ecs` line.

**Behaviour changes.**

- GUI: a worker that ends without a result, or that cannot start and finds
  no job, is now a refusal that is recorded on the operation (it reads
  Failed), shown with the usual `generate failed:` text and logged. Before,
  it was only shown and logged. A generator panic on the GUI worker is now
  a refusal by name; before, the channel closed and the GUI showed "the
  worker stopped without a result".
- MCP: the worker counts progress (`finish_watched` instead of
  `finish_cancellable`). No MCP tool reads the counter yet. A staging
  refusal now lands through the same path as each other refusal (the same
  record and the same text). A worker that cannot start runs the job on the
  session thread, as before; if it finds no job, that is a refusal by name
  that the queue notes, not an error answer that ends the call.
- The worker thread of MCP is named `generate`, not `mcp-generate`.
- The live `generate` call of the window (#7031, `crates/ui/src/mcp_generate.rs`)
  notes a worker that ends without a result as a refusal, as each other
  refusal: its text goes in the answer and the call's queue goes on
  (#6127). Before, that case ended the call with its own answer
  (`LiveGenerate::failed`). That answer and the `Failed` note have no
  caller now, so they are removed.

**Dropped.**

- One shared queue type for the GUI and MCP. Their queues differ: MCP has
  one queue per call, skips an unnamed operation that is Ok, and answers
  once at the end; the GUI has one session queue, supersedes a running job
  of the same operation and holds a single job while a batch runs. A merge
  of the two is a bigger change. It is follow-up work.
- The batch lanes (`RegenerateAll`, `RegenerateProgram`;
  `crates/ui/src/gen_batch.rs`) on the service. They land rounds, not one
  `GenerateOperation`, and have their own record (`regenerate_program.rs`).
  Follow-up work.
- A trait object for the sink. A closure (`FnOnce(Outcome) + Send`) lets
  the GUI use an `mpsc` channel and MCP use its event channel, with no new
  type.

**Cost to change later.** Small. The module is 172 lines with two callers.
A shared queue can be added to it without a change to `land`.

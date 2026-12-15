## #7033 - A gated live call opens an approval request in the window

**Decided.** A gated call (file write, post, machine or limit edit, file
path) from `camcraft-cli --ui` or the MCP port is no longer only refused.
The window holds one request (`LiveApproval`, app crate) and shows a kit
`Confirm` with the tool, the exact path, the document and the arguments,
with Approve and Refuse. The caller gets `approval pending ... send this
same call again`. After Approve, the next identical call runs once. The
request and the approval end after 5 minutes or when the window opens
another document. A refusal is told to the caller one time.

**Why.** The CLI call is one request and one answer; holding it open
until a click would block the window's frame and the CLI's 5-minute idle
window. A repeat of the same call is a simple check that binds the tool,
the arguments, the document and one use. The caller has no door to the
click: only the window's button calls `approve`.

**Dropped.** (1) Holding the call open until the click: it blocks the
caller and needs a timer thread. (2) Auto-approve for save paths: the
gate stays. (3) One approval for a tool name: the path is the risk, so
the arguments are bound. (4) A new `CommandKind`: the answer is not a
document change; it only lets one call run, and that call is an
ordinary undoable command.

**Cost to change.** Small: the state machine is one file with its tests.

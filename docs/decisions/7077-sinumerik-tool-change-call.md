## #7077 - Siemens 840D tool-change call is `tooling.change_call`

**What was decided.** A machine file may state `tooling.change_call`, an
object `{ "call": "<word>", "d_after": true|false }`. `call` is one block
word: an ASCII letter, then letters, digits or `_`, 1 to 32 characters.
Anything else (a space, a semicolon, a parenthesis, an empty word, another
key) is refused by name when the file is read, on the file-form door and
the raw engine door. `d_after` defaults to false. The Siemens 840D post
(`assets/posts/sinumerik.cps`) reads it as `machine.toolChangeCall`
(`call`, `dAfter`). Unstated, the tool change stays one block `T n D M6`
and the recorded goldens stay byte-identical. Stated with `d_after` false:
`T n D` on one block, then the call. Stated with `d_after` true: `T n`,
then the call, then `D`, each on its own numbered block. `onOpen` writes
one header note, and the setup sheet prints one line, only when the field
is stated.

**Why.** The issue's example key is `tool_change: { call, d_after }`. That
name is already `tooling.tool_change`, the physical procedure enum
`manual` | `manual-retract-top` | `changer` (#3181). Reusing it would
refuse every shipped file that states the enum, or would make an object
and a string the same key. The new key keeps the procedure and the posted
word apart. The posted `M6` does not run the change cycle on a machine
whose builder subprogram (the reported case is `L6`) does that work, so
the next operation can run with the wrong tool. A word that is not one
block is refused rather than written raw (Prime Directive).

**Dropped.**
- Putting the call on `tooling.tool_change`. That key is the physical mode.
- A default other than today's `M6`. The goldens and every machine that
  states no call keep the one block.
- Inventing a Siemens cycle parameter list. The call is the word the
  machine file states. No cycle manual is copied.
- An editor row. The file, the post, the program header and the setup
  sheet carry the fact. A Machines-pane editor for the key is not part
  of this fix.

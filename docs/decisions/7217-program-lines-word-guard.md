## #7217 - the start/end-line guard reads G-code words

**Decided:** the guard of the `programStartLines` / `programEndLines` post
options splits each line into RS-274 words (a letter and its number, after
the comments are removed) and tests each word. It is not a text-prefix
regex. It refuses an axis word (`X Y Z A B C U V W`), `T` and `S` with any
value; a G word whose whole-number part is a motion, a canned cycle, a
plane, units or distance mode, an offset, a compensation or a rotation
(`G0`-`G3`, `G5`, `G10`, `G17`-`G21`, `G28`, `G30`, `G33`, `G38`,
`G40`-`G43`, `G49`, `G52`-`G59`, `G68`, `G69`, `G73`, `G74`, `G76`,
`G80`-`G89`, `G90`-`G92`); an M word that stops or ends the program, runs
the spindle, changes the tool or calls a sub-program (`M0`-`M6`, `M30`,
`M98`, `M99`); and a G or M word with a variable or an expression as its
number.

**Why:** review 6410635503 found that `N10G1X5`, `G1.` and other words
passed the regex guard and were posted (Prime Directive: a line that moves
the machine must be refused, not posted). A word reader closes the class:
a line number, a missing space, a trailing point or lower case cannot hide
a word. The extra words of the review's SHOULD-FIX move the machine, change
the tracked state, end the program in the middle, or run code that the post
does not see, so the stricter list is taken.

**Dropped:** a longer regex with more prefix cases (the same class of miss
stays open); allowing `M30` / `M2` in the end lines (the post writes its
own program end after them).

**Cost to change later:** one list in `crates/post/src/post/program_lines.rs`
and the cases of `program_start_end_lines.rs`. A word that a machine needs
can be taken off the list with a test that pins why it is safe.

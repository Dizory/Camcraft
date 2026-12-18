//! Shared validation and emission helper for user-supplied
//! `programStartLines` / `programEndLines` post options (#7217).
//!
//! Provenance: RS-274 / ISO 6983 tracked machine-state words per #7216/#7217;
//! original clean-room JS prelude helper.

/// Appended to [`super::js::PRELUDE`]: plain JS, no host calls.
///
/// The guard reads each line as RS-274 words (a letter and its number, with
/// comments removed), not as a text prefix, so a line number or a missing
/// space cannot hide a word (`N10G1X5`, `G1.`, `G01X5`). It refuses:
/// - an axis word (`X Y Z A B C U V W`), a tool word (`T`) or a spindle-speed
///   word (`S`) with any value;
/// - a G word whose whole-number part moves the machine or changes the
///   tracked modal state: motion (`G0`-`G3`, `G5`, `G28`, `G30`, `G33`,
///   `G38`, `G53`), canned cycles (`G73`, `G74`, `G76`, `G80`-`G89`), plane,
///   units and distance mode (`G17`-`G21`, `G90`, `G91`), offsets and
///   compensation (`G10`, `G40`-`G43`, `G49`, `G52`, `G54`-`G59`, `G92`),
///   coordinate rotation (`G68`, `G69`);
/// - an M word that stops or ends the program, starts or stops the spindle,
///   changes the tool or calls a sub-program (`M0`-`M6`, `M30`, `M98`,
///   `M99`);
/// - a G or M word whose number is a variable or an expression (`#`, `[`).
pub const PROGRAM_LINES_JS: &str = r##"
var PROGRAM_LINES_G = [0, 1, 2, 3, 5, 10, 17, 18, 19, 20, 21, 28, 30, 33, 38,
  40, 41, 42, 43, 49, 52, 53, 54, 55, 56, 57, 58, 59, 68, 69, 73, 74, 76,
  80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92];
var PROGRAM_LINES_M = [0, 1, 2, 3, 4, 5, 6, 30, 98, 99];
function programLineForbiddenWord(line) {
  var text = line.replace(/\([^)]*\)/g, " ").replace(/;.*$/, "").toUpperCase();
  var word = /([A-Z])\s*([-+]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)|[#\[])?/g;
  var m;
  while ((m = word.exec(text)) !== null) {
    var letter = m[1];
    var value = m[2];
    if (value === undefined) continue;
    if ("XYZABCUVWTS".indexOf(letter) >= 0) return letter + value;
    if (letter !== "G" && letter !== "M") continue;
    if (value === "#" || value === "[") return letter + value;
    var n = Math.floor(Math.abs(parseFloat(value)));
    if (isNaN(n)) return letter + value;
    var list = letter === "G" ? PROGRAM_LINES_G : PROGRAM_LINES_M;
    if (list.indexOf(n) >= 0) return letter + value;
  }
  return null;
}
function programLines(raw, label) {
  if (raw === null || raw === undefined) return [];
  var text = String(raw);
  if (!text.trim()) return [];
  var lines = text.split(/\r?\n/);
  var out = [];
  for (var i = 0; i < lines.length; i++) {
    var line = lines[i].trim();
    if (!line) continue;
    var bad = programLineForbiddenWord(line);
    if (bad !== null) {
      throw new Error(label + " refuses line " + (i + 1) + " ('" + line + "'): changes tracked machine state (" + bad + ")");
    }
    out.push(line);
  }
  return out;
}
function writeProgramLines(lines) {
  for (var i = 0; i < lines.length; i++) writeln(lines[i]);
}
function writeStartProgramLines() {
  var o = typeof postOptions !== "undefined" && postOptions ? postOptions : {};
  programLines(o.programEndLines, "Program end lines");
  writeProgramLines(programLines(o.programStartLines, "Program start lines"));
}
function writeEndProgramLines() {
  var o = typeof postOptions !== "undefined" && postOptions ? postOptions : {};
  writeProgramLines(programLines(o.programEndLines, "Program end lines"));
}
"##;

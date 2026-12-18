//! Shared validation and emission helper for user-supplied
//! `programStartLines` / `programEndLines` post options (#7217).
//!
//! Provenance: RS-274 / ISO 6983 tracked machine-state words per #7216/#7217;
//! original clean-room JS prelude helper.

/// Appended to [`super::js::PRELUDE`]: plain JS, no host calls.
pub const PROGRAM_LINES_JS: &str = r#"
function programLines(raw, label) {
  if (raw === null || raw === undefined) return [];
  var text = String(raw);
  if (!text.trim()) return [];
  var lines = text.split(/\r?\n/);
  var out = [];
  var forbidden = /(?:^|[^A-Z0-9_])(G0*[0-3](?![0-9.])|G0*1[789](?![0-9])|G0*2[01](?![0-9])|G0*43(?:\.[0-9]+)?(?![0-9])|G0*49(?![0-9])|G0*5[4-9](?:\.[0-9]+)?(?![0-9])|G0*9[01](?![0-9.])|M0*6(?![0-9])|M0*[345](?![0-9])|[XYZABC]\s*(?:[-+]?[0-9.]|\[|#)|[TS]\s*(?:[0-9]|#))/i;
  for (var i = 0; i < lines.length; i++) {
    var line = lines[i].trim();
    if (!line) continue;
    var stripped = line.replace(/\([^)]*\)/g, " ").replace(/;.*$/, "");
    var m = forbidden.exec(stripped);
    if (m) {
      throw new Error(label + " refuses line " + (i + 1) + " ('" + line + "'): changes tracked machine state (" + m[1] + ")");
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
"#;

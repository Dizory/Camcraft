#!/bin/bash
# mutation checks for #7014; each arm must go red, then the file is restored
cd "$1" || exit 2
G=gates; mkdir -p $G
APP='cargo test -p camcraft-app --test klartext_builtin program_name'
UI='cargo test -p camcraft-ui --lib program_info_tests::the_klartext'
run() { name=$1; shift; "$@" > $G/mut-$name.log 2>&1; echo "$name rc=$?"; grep -E "^test |panicked|assertion|left:|right:|test result|^error" $G/mut-$name.log | head -14; }
run baseline-app bash -c "$APP"
P=crates/app/src/posting_program.rs
cp $P /tmp/p7014.bak
sed -i 's/if id.numbered { id.number.to_string() } else { KLARTEXT_UNNUMBERED_NAME.to_owned() }/KLARTEXT_UNNUMBERED_NAME.to_owned()/' $P
run mut-always-camcraft bash -c "$APP"; cp /tmp/p7014.bak $P
sed -i 's/if id.numbered { id.number.to_string() }/if id.numbered { id.comment.clone() }/' $P
run mut-comment-as-name bash -c "$APP"; cp /tmp/p7014.bak $P
sed -i 's/if super::post_name(post) != Some(KLARTEXT_POST) {/if true {/' $P
run mut-no-name bash -c "$APP"; cp /tmp/p7014.bak $P
sed -i 's/    check(info)?;\n//' $P
python3 - <<'PY'
p='crates/app/src/posting_program.rs'
s=open(p).read()
s=s.replace("    check(info)?;\n    Ok(Some(klartext","    Ok(Some(klartext")
open(p,'w').write(s)
PY
run mut-no-check bash -c "$APP"; cp /tmp/p7014.bak $P
M=crates/app/src/mcp/setup_tools.rs
cp $M /tmp/m7014.bak
sed -i "s/but not on Heidenhain Klartext, where BEGIN PGM and END PGM hold the number, or CAMCRAFT when no number is set/and Heidenhain/" $M
run mut-old-help bash -c "$APP"; cp /tmp/m7014.bak $M
U=crates/ui/src/egui_app/program_info.rs
cp $U /tmp/u7014.bak
sed -i 's/if let Ok(Some(name)) = posting::posted_program_name/if let Ok(Some(name)) = Ok::<Option<String>, String>(None).and_then(|_: Option<String>| posting::posted_program_name/;' $U
cp /tmp/u7014.bak $U
python3 - <<'PY'
p='crates/ui/src/egui_app/program_info.rs'
s=open(p).read()
s=s.replace('let lab = ui.label("Program name on control");','let lab = ui.label("Program name");')
open(p,'w').write(s)
PY
run mut-ui-label bash -c "$UI"; cp /tmp/u7014.bak $U
run restored-app bash -c "$APP"
run restored-ui bash -c "$UI"
git status --short

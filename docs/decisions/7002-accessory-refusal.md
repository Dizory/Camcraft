## #7002 - A refused accessory kind is named, not given a made-up size

**Decided:** The "Add accessory…" opener no longer falls back to a
1-2-3 block of 76.2 x 50.8 x 25.4 mm when `Accessory::default_of` answers
`None`. `State::open_accessory_dialog` now delegates to
`open_accessory_dialog_on(kind, setup)`, which refuses in one step:

    let Some(params) = Accessory::default_of(kind) else {
        self.refuse(ErrorScope::Setup, no_builtin_accessory(kind));
        return;
    };

The return comes before `self.fixture_lib` is assigned, so the dialog opens
nothing and the previous dialog state is untouched. The message reuses the
MCP `add_accessory` wording, so both surfaces refuse a bad kind alike:
`no built-in accessory '<kind>' (one of parallels, block, ...)`.
`AccessoryDraft::pick` refuses the same way: it returns the message, keeps
the draft's figures, and records it in the draft's `error`; the dialog
window raises it through `State::refuse(ErrorScope::Setup, ...)` on the
caller's side, where the state is not already borrowed by the draft. Both
refusals name the kind that failed.

**Why:** the Prime Directive forbids a silent wrong answer. A block the
user never asked for, at sizes no file states, is exactly that: it invites a
Place that produces the wrong workholding. A refusal is visible, names the
cause, and costs the user one dialog. It is latent today - each of the 9
`accessory::KINDS` has a default, pinned by
`crates/app/tests/builtin_accessory.rs` - and must stay a refusal if that
ever stops being true.

**Testing:** every real kind has a default, so no click in the dialog can
reach the refusal. The pinning test
`an_accessory_kind_without_a_default_refuses_to_open_the_dialog` drives the
opener's kind parameter directly with a bogus kind and asserts that no
dialog opens, that the message names it, and that it lands in the setup
feedback. `picking_a_kind_without_a_default_keeps_the_figures_and_names_it`
drives the draft's pick the same way. The kind parameter exists for that
reason; the real opener still passes `KINDS[0]`.

**Dropped:** making `AccessoryDraft::params` an `Option<Accessory>`. It
would push a `None` case through every reader - `placement`, `fits_stock`,
the dims grid, `place_command` - and each one would need a rule for a draft
that cannot be placed, for a state that can never legitimately exist (a
dialog that is open has a kind). Refusing at the two entry points costs one
early return and leaves every reader total. Also dropped: keeping the
`unwrap_or` fallback (the defect itself), and refusing with a generic
"cannot open the dialog" that does not name the kind.

**Cost to change later:** low. One free function (`no_builtin_accessory`),
two refusal sites, and two tests; the message text is the only thing a later
change would move, and it is shared verbatim with the MCP tool.

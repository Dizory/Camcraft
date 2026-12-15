## #7017 - one first-steps list for the Browser and Properties

**Decided.** `egui_app::first_steps` holds the one list of first setup
steps: Machine, Stock, Origin (WCS), Tools. Each step names its control.
The Browser footer and the Properties empty page both draw this list. The
Properties page also has a `Choose machine` button. It opens the Machine
page of the active setup, as a click on the Browser Machine row does.

**Why.** The two guides had separate text and differed. The Setup ribbon
has no Machine button, so the guide must say where Machine is. The steps
are constant strings that are built once, so a still frame builds no new
text.

**Dropped.** Buttons for Stock, Origin and Tools: the ribbon has them and
the issue asks only that machine selection opens from the guidance. The
closing "then the operations" line in the Browser: at 1280x720 it was cut
off. The Properties page keeps its operation steps below the list. The
reasons why a step is not done stay in the Issues card.

**Cost to change.** One const array in `first_steps.rs`.

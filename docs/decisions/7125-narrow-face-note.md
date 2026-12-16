## #7125 - a pocket piece narrower than the tool is named, and the other pieces still cut

**Decided:** When a 2D Pocket region has more than one piece and the tool has a centre in at least one of them, each other piece with no centre is left out and named in a note: `a pocket piece at (x, y) is narrower than the tool and was left out`. The place is the centre of that piece's box, in millimetres, to three decimals. A region whose every piece has no centre stays refused with `pocket is narrower than the tool`. A piece of at most 0.01 mm² stays the sliver door and is not named.

**Why:** Several picked floors become one region. The generator already drops a piece that erodes to nothing and cuts the rest, with no note. The same piece alone is refused. A user who sees `ok` thinks every floor was cut. The issue allows a note or a refusal of the whole operation. The note keeps the cut of the pieces that fit.

**Dropped:** A refusal of the whole operation when one piece does not fit. That stops the pieces that do fit. An edit-time warning in `pocket_fit_advice`. That door warns only when the whole region has no centre, and Generate is the step the issue runs.

**Change later:** The note could name a picked face id when the app still has that id. The motion generator sees only the region.

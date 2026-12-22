## #8082 - The diamond list-order law records the plan on main

**Decided.**

- The law
  `hairpin_load_the_list_of_the_diamond_is_not_a_cut_order_and_the_front_order_is`
  stays. It pins the diamond plan on main
  `2ea0306d349d2a7b4315c4ff9ce52667068ce7f2`.
- Each branch of the diamond keeps one rank from front to front.
- The list stays rank, then front. A later front of a low rank is listed
  before an earlier front of a high rank. The list is not a front order.
- Cut in the list order or in the front order, the deepest cut of the
  diamond is 1.801 mm. The limit is 2.0 mm. Both orders stay at or under
  the limit.
- The hairpin stage does not change. The link stage (b4) still orders the
  strokes.
- `docs/decisions/7937-hairpin-list-order.md` records a list-order reading
  of 3.200 mm. That reading is not the plan on this main.

**Readings** (diamond pocket R25, step 1.6, first front 12; the deepest new
material of a cut; the limit is 2.0 mm; 17 strokes):

| Cut order | Deepest cut |
|---|---|
| the order of the list (by rank, then by front) | 1.801 mm |
| the front order | 1.801 mm |

Front 0 has branch 0 only. Fronts 1 to 4 each have branches 0, 1, 2 and 3.
Each branch keeps its rank: branch 0 is rank 0, branch 1 is rank 1, branch 2
is rank 2, and branch 3 is rank 3. Front 4 of rank 0 is listed before front
1 of rank 1.

Control 4 was read and was not the pin. It has 82 strokes. A branch rank
changes between two fronts. The list order and the front order are both
1.661 mm.

**Why.**

- PR #7960 merged the law with the 3.200 mm claim and with no checks on
  that head. On this main the rank assert fails, and the list-order depth
  is 1.801 mm.
- The rank assignment, the branch order and the diamond fixture are the
  same since that law. The pin does not match the plan.
- The quick gate of PR #8071 fails on this law. The failure is on main.
  This issue records the readings. PR #8071 stays a separate change.

**Dropped.**

- A required rank change on the diamond. The plan keeps each rank.
- A required list-order load above the limit. Both orders are 1.801 mm.
- A move of the pin onto control 4. A rank changes there, and both orders
  stay at 1.661 mm, under the limit.
- A change of the planner. The stage already refuses a cut above the limit.
  The law was the false record.

**Cost to change later.** Low. This law and this file. A later rank change
on the diamond fails the rank assert, and the readings are taken again.

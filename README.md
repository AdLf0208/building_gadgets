# Building Gadgets 2 for Horizon

A native Horizon port of **Building Gadgets 2** (`Direwolf20-MC/BuildingGadgets2`,
MIT). The building gadget is ported: sneak right click a block to select it, then
`/buildinggadgets2 mode` picks one of upstream's eight modes (`build_to_me` by
default, `vertical_wall`, `vertical_column`, `surface`, `horizontal_wall`,
`stairs`, `horizontal_row`, `grid`) within the 1..15 range. A sneak click stores
upstream's **cleaned** state (`GadgetUtils.cleanBlockState`): a transient property
(a crop's `age`, a furnace's `lit`, a door's `open`, a log's `waterlogged`) falls
back to the block's own default while the orientation ones (`facing`, `axis`,
`hinge`, `powered`, `shape`) are carried over, and `/buildinggadgets2` names the
stored state string. The carried `buildinggadgets2:deny` block tag refuses a sneak
click on any of its members (upstream's `Invalid Block`) and a build destination
whose block it names. Four more gadgets are carried as **destination plans only**
(the write stays held): the destruction gadget (`gadget_destruction`), the exchange
gadget (`gadget_exchanging`, the jar's item id; `GadgetExchanger` is the Java class),
the Copy/Paste gadget (`gadget_copy_paste`, the jar's item id; `GadgetCopyPaste`
is the Java class — the 0.2.9 brief's `gadget_paste` is shipped by no file) and the
Cut/Paste gadget (`gadget_cut_paste`, the jar's item id; `GadgetCutPaste` is the Java
class). A sneak click with the destruction, Copy/Paste or Cut/Paste gadget plans
or collects a horizontal layer around the clicked block, refusing air, a
`destroy_speed < 0` block (bedrock) and a `buildinggadgets2:deny` member (piston
head); the Copy and Cut plans also refuse a flowing fluid (a source and the empty
fluid are accepted). The exchange gadget selects on a sneak click (upstream's
`onShiftAction`, the same cleaned state the building gadget stores) and plans on a
plain click (`onAction`): its plan refuses a flowing fluid and, unless
`affecttiles` is on, a block-entity destination (a chest), while `fuzzy` decides
the state clause — off, only a destination whose state equals the clicked
crosshair state; on, every valid destination except the selected state. Both
toggles travel in the gadget's component and are set with
`/buildinggadgets2 fuzzy on|off` and `affecttiles on|off` (the command stand-in
for the settings screen). `connectedarea on` keeps only the planned cells
reachable from the clicked one through face-adjacent planned cells (upstream's
`BaseMode.removeUnConnected`). `/buildinggadgets2 anchor save|clear` is the
anchor keybind's stand-in for the exchange, building, destruction, Copy/Paste and
Cut/Paste gadgets: save stores the anchored block, its hit side and the plan
collected there (upstream's `ANCHOR_POS`/`ANCHOR_LIST`/`ANCHOR_SIDE`) on the
stack, a later click then plans the saved cells instead of the world (the
exchange, building, Copy/Paste and Cut/Paste collections, `BaseMode.collect`'s
saved-list branch) or centres the destruction area on the anchored block
(`BaseGadget.getHitPos`), and clear drops it.
`/buildinggadgets2` names the cell
count with `0 placed, 0 removed` (exchange, Copy/Paste and Cut/Paste) or `0 removed`
(destruction). Upstream's `RenderBlock` clause is recorded
`blocked(no-render-block-surface)` — the pin has no stamped block-class query.
Nothing is removed, swapped or pasted. Every gadget also has its own upstream FE
buffer (building 500000, exchanging 500000 at 100 FE a cell, Cut/Paste 5000000 at
50, Copy/Paste 1000000, destruction 2000000 at 50), registered as that item's
energy capability: a destination plan is capped to what the buffer pays for and
names `not enough energy` when it is short (Copy's collection is free), and
`/buildinggadgets2 energy <n>` reads and sets the held gadget's buffer.
While the building gadget is held, the client also draws a green-tinted ghost-cube
preview of the planned cells from the client's own held stack component
(`local_equipment` at `ee172b7`), disappearing when an ordinary block is held.

**The build is held in this version.** The SDK at the campaign pin has no
placement call that names the acting player *and* lets a protection mod cancel
one destination, so a plain right click writes no block and spends no item; it
answers on the action bar with `blocked: no-cancellable-placement` and the number
of cells the player's own placement gate would have allowed. `notes.md` →
`## Review repair (0.2.4)` records the symbols that were checked, why each one
falls short, and the issue shape that would lift the hold.

This is a clean-room Rust rewrite against the pinned Horizon APIs. The Java
repository was read for behaviour only; no code was translated and no jar was
decompiled. Local-only until the maintainer approves publishing.

## The package

One flat `.hmod` (the SDK format): `horizon-mod.toml` is the manifest, `src/` is the
code, and `assets/` + `data/` are the gadget it carries. The launcher builds it
against the pinned game build; the SDK in `.horizon/sdk/` is fetched by
`cargo horizon-mod` and never packed.

```text
horizon-mod.toml               id, version 0.2.29, api 0.2, side both, [native] pins (ee172b7, game 26.4.1)
Cargo.toml                     one crate; the only dependency is horizon-mod-api
src/lib.rs                     the one `impl Hooks` (five item parts, component, commands, wheel, client preview hooks)
src/support.rs                 game glue: component, inventory, the cleaned selection, the four destination plans, the template manager's container/menu/store, commands, wheel, client held-cell preview
src/runtime.rs                 pure mode planners, the selection rules (deny tag, cleanBlockState), the shared destruction/exchange/Copy/Cut destination rule and plans, the per-gadget FE buffers, the placement hold, the border gate, the template rules, redprint store and ghost preview (149 tests)
assets/buildinggadgets2/       item definitions, models, textures, lang (five gadgets, template, redprint, manager)
data/buildinggadgets2/         item behaviour rows, the template manager block and menu, recipes, advancements, tab, the deny tag
LICENSE, LICENSE-NOTICE.md     the MIT text and where the port came from (packed)
icon.png                       optional package icon (packed)
buildinggadgets2.hmod          the delivered package
tools/e2e.sh                   fail-capable in-game check (five recipes, every mode, borders, the deny tag, the cleaned selection, all four destination plans, the template manager's menu and container)
tools/craft_gadget.py          crafts the carried building recipe in a real crafting table
tools/craft_destruction.py     crafts the carried destruction recipe in a real crafting table
tools/craft_exchanging.py      crafts the carried exchange recipe in a real crafting table
tools/craft_copy.py            crafts the carried Copy/Paste recipe in a real crafting table
tools/craft_cut.py             crafts the carried Cut/Paste recipe in a real crafting table
notes.md, FINDINGS.md, VALIDATION.md, REPIN-AUDIT.md
```

## Checks

Run these in the port; the SDK layout needs no staging (`CARGO_INCREMENTAL=0`,
no `--target-dir`).

```sh
CARGO_INCREMENTAL=0 cargo test                            # 144 runtime/support tests
CARGO_INCREMENTAL=0 cargo clippy --all-targets -- -D warnings
cargo fmt --check                                          # NOT --all: it would format the SDK
rm -f Cargo.lock                                           # a packed lock changes the artifact
CARGO_INCREMENTAL=0 cargo horizon-mod build                # -> target/horizon-mod/buildinggadgets2.hmod
cp target/horizon-mod/buildinggadgets2.hmod ./buildinggadgets2.hmod
cargo horizon-mod check buildinggadgets2.hmod              # the registry's own check
cargo horizon-mod fits buildinggadgets2.hmod --build ee172b7
```

## In-game check

`tools/e2e.sh` needs a **launcher-built** game that carries the package, because a
native mod is compiled into `horizon-client`:

```sh
ports/tools/launcher-game.sh build buildinggadgets2
eval "$(ports/tools/launcher-game.sh env buildinggadgets2)"
bash tools/e2e.sh                    # 5 recipes + 9 modes + 2 borders + 3 deny-tag + 2 clean-state + 2 destruction + 7 exchange + 3 anchor (exchange/building/destruction) + 1 anchored-list + 2 Copy/Paste + 2 Cut/Paste + 2 gadget-energy + manager/template/redprint phases: PASS
GAME=$CONTROL_GAME bash tools/e2e.sh # no package: FAIL (recipe/id unknown)
SELFTEST=1 bash tools/e2e.sh         # every phase inverted: FAIL
```

It launches an `--offscreen` survival world (a crafting screen needs a renderer),
crafts the carried recipe in a real crafting table (and shows the same pattern
without lapis matches nothing), then runs one phase per mode at a floating stone
block and two world-border phases. Every phase asserts that the click **wrote no
block** and **spent no stone**, and that the action bar carried the exact cell
count the gate would have allowed (the upstream shape's cell count for the modes,
and the two sides of the border's upper edge for the border phases). The
`mode`/`range`/`placeontop`/status replies are asserted by value too. Three
deny-tag phases close the tag family: a sneak click on `minecraft:piston_head`
answers `Invalid Block` and leaves `minecraft:stone` selected, and the grid's
held count is 8 with ordinary `minecraft:snow` at two destinations but 6 once a
test-world data pack names snow in the tag (the pair that proves the read). Two
clean-state phases close the selection family: a lit furnace's stored state is
`minecraft:furnace[facing=west,lit=false]` (`lit` dropped, `facing` kept) and a
ripe wheat's is `minecraft:wheat[age=0]`, both read back from `/buildinggadgets2`
— 0.2.5's raw state string is the inverted expectation, so a run that stores the
click as it was read fails the phase. Three destruction phases (refusals, control, anchor), nine exchange
phases (refusals, control, a water source against a flowing cell, a chest
destination, fuzzy, affect-tiles, connected-area, anchor), a building anchor
phase, an anchored-list Copy/Paste phase, two Copy/Paste phases and two Cut/Paste
phases close the destination-plan
families: each rig puts a deny-tag piston head and a `-1`-speed bedrock beside the
clicked stone (1 planned/collected cell) and the control puts two ordinary stones
there (3 cells), with the exact action bar and parsed `/buildinggadgets2` replies
asserted in both directions by `SELFTEST=1`. The exchange phases select the
clicked stone first (its sneak click is the selection, its plain click the plan)
and the two toggle phases prove the fuzzy state clause (two stones with fuzzy
off, only the planks with fuzzy on) and the affect-tiles block-entity gate
(a chest refused at 1, planned at 2); the connected-area phase proves the
connectivity filter (a 2x2 patch plus a detached stone: 5 planned off, 4 on);
and the anchor phase proves the saved plan wins over the world (a 3-cell row
saved, the row gone and another stone standing elsewhere: still 3 planned,
then 2 once the anchor is cleared); the anchored-list phase proves the same
branch on the Copy/Paste collection (a 3-cell row saved and then filled with
air: the click still collects 3, and 1 after the clear).
Neither rig loses or gains a block.

The energy phase closes the FE family: the gadget's buffer is charged through its item energy
capability and read back from `/buildinggadgets2` (`energy <n>/500000`), and one held click per
budget asserts the exact number of cells 50 FE pays for (0 FE → 0 cells and the reply names
`not enough energy`, 100 → 2, 250 → 5, a full buffer → all 8 of the grid plan) while a creative
player gets the whole plan from an empty buffer. A held click spends nothing, so every readback
is unchanged, and `SELFTEST=1` expects one cell more at each budget and rejects. Two more phases
do the same for the other gadgets' buffers on a three-cell rig: the exchange buffer allows 0, 2
and 3 cells at 0, 200 and 500000 FE (100 FE a cell) and the Cut/Paste buffer 2 at 100 FE (50 a
cell), each read back from its own status line and each inverted under `SELFTEST=1`.

## Scope and gaps

All eight building modes, the mode/place-on-top commands, the cleaned selection
(`cleanBlockState`), the `buildinggadgets2:deny` tag (selection and destination)
and the per-destination placement gate (build permission, `mayUseItemAt`, the
world border with its exclusive upper edges, a dedicated server's spawn
protection), and the destruction, exchange (its selection and its fuzzy/affect-tiles/connected-area
settings included), Copy/Paste and Cut/Paste gadgets' destination
plans are ported (each with its own FE buffer on the energy capability), as is the Template Manager family: its block and facing, its two-slot
container, its template/redprint items, its menu (which opens with the two own slots and the
player's inventory) and the redprint world store with its `/buildinggadgets2 redprint`
commands (the store is upstream's BiMap of stack UUID to name: one redprint item cannot be
saved twice, and `give` takes a target player); the writes themselves are held as described above. The radial
mode wheel (a client screen),
undo, the gadget GUI (its energy tooltip is ported: the shift hint and
the buffer's energy line on every gadget), the manager screen's buttons and text
field, bound inventories, the preview/
build-animation queue, the actual block removal/swap/paste, the block-entity data
copy the real paste needs, and the rotate gadget are deferred; see `notes.md`
(its `## Review repair (0.2.4)` and `### Gaps` sections) for the exact list.

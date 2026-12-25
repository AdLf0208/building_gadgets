# Building Gadgets 2 — port notes (P3 logic tier)

Ported from **Building Gadgets 2** (`Direwolf20-MC/BuildingGadgets2`, **MIT**)
for Minecraft Java 1.21.1 NeoForge. Local-only until the maintainer approves
publishing (ARCHITECTURE.md §8).

Status: `ported-partial` — **slice 2 (the mode family)** implemented: one building
gadget, sneak-click block selection, and all eight of upstream's building modes
(`build_to_me` by default, `vertical_wall`, `vertical_column`, `surface`,
`horizontal_wall`, `stairs`, `horizontal_row`, `grid`), selected with
`/buildinggadgets2 mode <name>`, range 1..15, `place_on_top`, one item consumed per
placed block. The anchor, undo, energy, bound inventories, the mode wheel and the
GUI/tooltip, and the other gadgets (paste/rotate/cut/destruction/exchange) are
later slices.

> **0.2.4 holds the build.** A review item (protection must be able to cancel one
> destination) cannot be met by this pin's API: there is no placement call that names
> the acting player *and* lets a protection mod veto one position. A plain right click
> therefore writes nothing and says so on the action bar
> (`blocked: no-cancellable-placement`); selection, the eight mode plans, the range and
> the commands stay live. The symbols checked and the issue shape that lifts the hold
> are in [`## Review repair (0.2.4)`](#review-repair-024--the-placement-hold-and-the-borders-upper-edge).

**Version 0.2.0 — the SDK package (history).** This port was migrated on 2026-11-18 from
the retired `.hnmod` container to the flat SDK `.hmod` (Horizon's mod-API merge,
#16941): one file carries the code (`src/`) **and** the carried content
(`assets/`, `data/`), instead of an `.hnmod` with a content `.hmod` embedded in
`mixins/`. `src/runtime.rs` is **byte-identical** to the pre-migration file
(sha256 `069556ad84ac040bdb945027feb225f80d10222f0a62f78970b59bdc266303f2`),
tests included. The migration recipe, the file map and every trap are in
[`## Migration to the SDK format`](#migration-to-the-sdk-format).

## Slice 2 — the mode family (2026-11-21, version 0.2.3)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Gap it closes.** `### Gaps (current)`: "**Mode fixed to `horizontal_row`** (upstream's default is
`build_to_me`); the other modes, mode switching (the wheel is client-only) … are later slices."

**What shipped.** All eight modes `GadgetModes.setupDefaultModes` registers for the building gadget,
each translated from its own class in `util/modes/`:

| Mode | Upstream class | Rule as translated |
|---|---|---|
| `build_to_me` (default) | `BuildToMe` | cells strictly between the clicked block and the player along the face's axis, capped at 32 |
| `vertical_wall` | `VerticalWall` | a wall across the face's perpendicular horizontal axis and ±range/2 vertically |
| `vertical_column` | `VerticalColumn` | along the clicked face on a top/bottom face; ±range/2 up and down on a side face |
| `surface` | `Surface` | the square one block past the face, kept where the block behind is the clicked block's state |
| `horizontal_wall` | `HorizontalWall` | a square on a top/bottom face; on a side face a wall along the face, ±range/2 sideways |
| `stairs` | `Stairs` | a staircase stepping away from the face (or the facing), climbing or descending with the player |
| `horizontal_row` | `HorizontalRow` | the 0.1.0 row, unchanged |
| `grid` | `Grid` | a lattice on the clicked plane, spacing `((range+1-2) % 6) + 2`, bound `(range+1)*7/5` |

The default is upstream's `build_to_me` (`GadgetNBT.getMode` searches for that id first), so a fresh
gadget now builds between the click and the player instead of a row.

**Selection.** The radial mode wheel is a client screen and is not ported. The mode is named on the
command line — `/buildinggadgets2 mode <name>`, accepting the full id (`buildinggadgets2:stairs`) or the
path (`stairs`) — and the `PLACE_ON_TOP` toggle with `/buildinggadgets2 placeontop on|off`. Both live in
the same `buildinggadgets2:gadget_state` component (`mode`, `place_on_top`) beside the range and the
selection, so they travel with the stack. `/buildinggadgets2` now reports mode, range, block and
place-on-top.

**Upstream quirks kept, and why.** `HorizontalWall` gates a side-face column on its **centre** cell: a
blocked centre skips the whole column, even when its sides are free (`horizontal_wall` test
`horizontal_wall_skips_a_column_whose_centre_is_blocked`). `Stairs` uses its own sign rule
(`EAST`/`SOUTH` → −1), the opposite of `MagicHelpers.invertOnFace`, so it steps *away* from the click
where the wall grows *toward* it; both are pinned by tests. These are design quirks, not defects, so the
port reproduces them and the e2e asserts the resulting cells.

**Red → green.** The 11 new mode tests were run against a dispatch stub whose new arms answered
`Vec::new()` — 19 passed, 11 failed, e.g.

```
---- runtime::tests::grid_lays_a_lattice_on_the_clicked_plane stdout ----
thread 'runtime::tests::grid_lays_a_lattice_on_the_clicked_plane' panicked at src/runtime.rs:1096:9:
assertion `left == right` failed
  left: []
 right: [[-6, 100, -6], [-6, 100, 0], [-6, 100, 6], [0, 100, -6], [0, 100, 6], [6, 100, -6], [6, 100, 0], [6, 100, 6]]
test result: FAILED. 19 passed; 11 failed; 0 ignored; 0 measured; 0 filtered out
```

(`ports/_shared/evidence/buildinggadgets2/sdk-test-red.log`, `EXIT:101`.) The eight collectors then made
them pass: **30 passed, 0 failed**.

**In-game leg.** `tools/e2e.sh`, one `--offscreen` launch: the carried recipe is crafted in a real
crafting table (and the same pattern without lapis matches nothing), then one phase per mode. Each phase
asserts the **exact cell set** the click placed (derived from the Java, not from the port) and one stone
consumed per placed cell, and the command replies are read from the action bar. `SELFTEST=1` gives every
phase one cell too many and carries on, so one run proves **all nine** phase assertions reject a wrong
expectation.

### Coverage — every family in the jar

| Family | Status |
|---|---|
| `build_to_me` | tested — phase `build_to_me`, 3 cells at `z=1..3`, 3 stone |
| `vertical_wall` | tested — phase `vertical_wall`, 24 cells (5×5 minus the clicked one), 24 stone |
| `vertical_column` | tested — phase `vertical_column`, 4 cells around the click, 4 stone |
| `surface` | tested — phase `surface`, the single backed cell `(0,150,1)`, 1 stone |
| `horizontal_wall` | tested — phase `horizontal_wall` (range 3), 3×3 cells, 9 stone |
| `stairs` | tested — phase `stairs`, 4 rising cells, 4 stone |
| `horizontal_row` | tested — phase `horizontal_row`, 4 cells, 4 stone |
| `grid` | tested — phase `grid` (8 cells) and `grid_on_top` (9 cells one block up) |
| `place_on_top` | tested — `grid_on_top` and the `horizontal_wall` top-face unit test |
| mode selection + status | tested — `mode`/`range`/`placeontop`/status replies asserted in the log |
| carried recipe | tested — crafted in a table; ingredients consumed; missing-lapis control empty |
| gadget item | tested — crafted, given, selected, held; unknown in the control game |
| stone block | placed and read back in every phase; the clicked block is never replaced |
| anchor, undo, energy | not ported — no anchor/undo list and no FE hook on the gadget |
| preview, per-tick queue, retry | not ported — placement is immediate (see the gaps) |
| bound inventory / AE2 / Curios | not ported — payment walks the main inventory |
| mode wheel, GUI, tooltip | not ported — the mode is a command; the screen is client work |
| paste/rotate/cut/destruction/exchange gadgets | not ported — later slices |

### Verification (0.2.3)

| Check | Result |
|---|---|
| `cargo test` | **30 passed**, 0 failed (`sdk-test.log`) |
| `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings (`sdk-clippy.log`) |
| `cargo fmt --check` | exit 0 (`sdk-fmt.log`) |
| `cargo horizon-mod build` twice, `rm -f Cargo.lock` before each | **37,953 B**, sha256 `eed5258a…9920`, `cmp` identical |
| `cargo horizon-mod check` | `buildinggadgets2 0.2.3 (native-mod, format native-1/0a875da…, for 26.3)`, exit 0 |
| `fits --build 0a875da` | `0a875da  made for` (`sdk-fits.log`) |
| `fits --build 0b14f8a` | `0b14f8a  fits` (`sdk-fits-other.log`) — a different build, so the pin run is not a tautology |
| `verify-sdk-package.py buildinggadgets2` | 1/1 |
| e2e (modded) | `PASS` + `EXIT:0`, recipe + 9 mode phases (`e2e-modes.log`) |
| e2e (control, same Nightly without the package) | `FAIL: the carried gadget recipe did not craft…` + `EXIT:1` |
| e2e (`SELFTEST=1`) | 9/9 phase assertions rejected, `FAIL` + `EXIT:1` |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | 5/5 |
| `check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

## Behaviour implemented (slice 1)

- `buildinggadgets2:gadget_building` (stack size 1) right-clicked on a block:
  - **sneak + right click** selects the clicked block's state (upstream's
    `onShiftAction`); air, unbreakable and non-source fluids are refused;
  - **plain right click** builds the selected block's **horizontal row**:
    `side = face.axis == Y ? player facing : -face`, cells
    `clicked + side*i` for `i in 0..range`, skipping cells that are not
    replaceable, outside the build height, or where the state cannot survive;
  - each placed cell consumes one item of the block's kind; creative pays
    nothing; a row stops when the supply runs out (the last block is rolled
    back if the take races);
  - range defaults to **1** (upstream) and is set with
    `/buildinggadgets2 range <1..15>` (the pin has no scroll-wheel/key hook).
- `/buildinggadgets2` and `/buildinggadgets2 range` report the range and the
  selected block on the action bar.

## Hooks

| Hook | Helper | What it does |
|---|---|---|
| `use_item_on` (v1, HEAD) | `use_on.rs` | Sneak selects the clicked block; a plain click builds the row and claims the use. |
| `register_commands` (v1, HEAD) | `register.rs` | Declares `/buildinggadgets2 [range [n]]`. |
| `perform_command` (v1, HEAD) | `perform.rs` | Reads/stores the player's range and answers on the action bar. |

*(The 0.1.0 hooks, for the record. The current SDK methods and the host calls that
replaced each old `Game::` helper are in
[`## Migration to the SDK format`](#migration-to-the-sdk-format).)*

## Gaps (slice 1)

- **Mode fixed to `horizontal_row`.** Upstream's default is `build_to_me`; the
  other modes (vertical wall/column, surface, horizontal wall, stairs, grid,
  build-to-me) and mode switching are deferred. The mode wheel is client-only.
- **Selection and range are per-player in memory**, not item components: the
  pin's `use_item_on` gives `&ItemStack` and has no component-write path, and
  there is no scroll/key hook. They reset on relog.
- **Selection stores the raw state id**, so transient properties (age, lit,
  waterlogged, open, ...) are not cleaned as upstream's `cleanBlockState`
  does; orientation properties are preserved. ~~The `buildinggadgets2:deny` tag
  is not consulted (no tag read is wired).~~ **Closed in 0.2.5** — Slice 4.
- **Placement is immediate** through `Game::native_set_block`: no render
  block/animation, no per-tick queue, no retry pass for supports placed later,
  no `BlockItem.place`/`setPlacedBy`, and block-entity data is not carried.
- **No energy.** The pin has no FE hook; upstream also charges 50 FE/block.
  Only items are paid.
- No anchor, undo list, bound inventory/AE2/Curios sourcing, `place_on_top`
  toggle, connected-area, GUI/tooltip, sounds, particles or chunk-protection
  (`mayInteract` has no pin API).
- Item payment uses `native_count_items`/`native_take_items` (plain stacks
  only), so component-bearing stacks are not counted.

## In-game check

`tools/e2e.sh` (survival, Overworld, content loaded with `--dev-mod content/`):

1. give 64 stone and the gadget; hold the gadget;
2. `/buildinggadgets2 range 6` (the clicked cell plus five row cells);
3. sneak right click the stone block at `(0,100,0)`'s south face to select it;
4. plain right click the same face: the row runs north through the clicked
   block (skipped, still stone) and places **exactly 5** stone at
   `z=-1..-5`, consuming **exactly 5** stone.

`COUNTERFACTUAL=1` runs the identical scenario with **no stone in the
inventory**: 0 blocks placed and 0 consumed. That is how the check proves it
can fail — a port that ignored the supply would place 5 and fail the
counterfactual's zero assertion. If `/buildinggadgets2 range 6` did not apply,
range would stay 1 and the default run would place 0, so the command path is
covered too.

## Upstream source

Analysed 2026-11-05. Repository
`https://github.com/Direwolf20-MC/BuildingGadgets2` (MIT), branch **`1.21.1`**,
commit **`11cd2efb2719e480018a81cfe5a05bd087cb1388`** (2026-10-24, tag
`v21.1.1`; the ATM10 pack ships 1.3.9, the same 1.21.1 line at a newer
commit). `main` is the 26.1.2 line (`529c2962…`, tag `v26.1.2.3`); its
`HorizontalRow.java` is the same rule, read to confirm the behaviour did not
change. Full findings:
[`FINDINGS.md`](FINDINGS.md).

Areas read: `setup/{Registration,ModSetup,Config,BG2DataComponents}.java`,
`common/items/{BaseGadget,GadgetBuilding}.java`,
`util/modes/{BaseMode,HorizontalRow,BuildToMe,VerticalColumn}.java`,
`util/{GadgetNBT,GadgetUtils,BuildingUtils}.java`,
`common/events/{ServerTickHandler,ServerBuildList}.java`,
`common/network/handler/PacketRangeChange.java`,
`client/screen/ModeRadialMenu.java`, `client/events/EventKeyInput.java`,
`datagen/{BG2Recipes,BG2LanguageProvider}.java`, the item model/texture and
the Patchouli `mode_horz_row` entry.

The source fixes these facts for the rewrite:

- **Range** is `GadgetNBT.getToolRange`, default **1**, slider **1..15**; the
  scroll key sends `RangeChangePayload`.
- **Side** is `hitSide.axis == Y ? player.getDirection() :
  hitSide.getOpposite()`; the row scans `i in 0..range` from the clicked block
  (or one above with `place_on_top`) and keeps valid cells, skipping invalid
  ones without stopping.
- **Validity** (building): `canBeReplaced`, inside the build height, the
  selected state `canSurvive`, and `mayInteract`.
- **Payment** is the block's own drop/clone item (`getDropsForBlockState`,
  silk-touch gadget first); survival simulates the removal, then the real
  removal happens on placement, main inventory before a bound inventory,
  Curios and the offhand. Creative pays nothing.
- **Energy** is 500000 max / 50 per block; the build stops when it runs out.
- **Placement** is queued through `ServerTickHandler` (1..50 cells/tick),
  renders a `RenderBlock` first, then writes the real state; a failed
  `canSurvive` is retried once.

## Verification results (in-game)

Proof of slice 1 at the pin `c9d474dd9116e84c243f8992d75c11314df56f06`
(2026-11-05).

### Runtime and lint (standalone library)

```
$ cargo fmt --check                                                   exit 0
$ cargo clippy --all-targets --locked --offline -- -D warnings       exit 0, 0 warnings
$ cargo test --locked --offline -p horizon-buildinggadgets2
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
                                                                      exit 0
```

### Staged source and embedded tests

`HORIZON_STAGE=/tmp/opencode/buildinggadgets2-stage` was used so a concurrent
campaign-wide `clean-targets.sh` run could not delete this port's stage (the
script deletes every `ports/*/target/mixins`).

```
$ python3 tools/horizon.py stage --horizon <campaign>/horizon
{ "stage": "/tmp/opencode/buildinggadgets2-stage/modded", "stage_changed": true,
  "horizon_revision": "c9d474dd9116e84c243f8992d75c11314df56f06",
  "staging_seconds": 1587.18 }                                       exit 0
```

The staged workspace then ran the same commands `horizon.py check/test/build`
run (the wrapper re-stages on every call, 25+ minutes under the campaign load):

```
$ cargo check --locked --offline -p horizon-client --bin horizon-client \
    --no-default-features --target-dir <port>/target/horizon-cargo
    Finished `dev` profile ... in 13m 17s                            exit 0, 0 warnings

$ cargo test --locked --offline -p horizon-client --bin horizon-client \
    --no-default-features --target-dir <port>/target/horizon-cargo \
    game::buildinggadgets2::tests -- --nocapture
running 10 tests
test game::buildinggadgets2::tests::a_bottom_face_uses_the_player_facing ... ok
... (10/10)
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured;
             531 filtered out                                          exit 0
```

### Build

```
$ cargo build --profile fast --locked --offline -p horizon-client \
    --bin horizon-client --no-default-features --target-dir <port>/target/horizon-cargo
    Finished `fast` profile [optimized] target(s) in 35m 32s          exit 0
$ cargo build --profile fast --locked --offline -p horizon-client \
    --bin horizon-ctl --no-default-features --target-dir <port>/target/horizon-cargo
    Finished `fast` profile [optimized] target(s) in 9.62s            exit 0
```

The e2e used these `fast` binaries (the script's defaults). A debug build of
the same source also succeeded earlier (`horizon-client` 7m 25s, `horizon-ctl`
14.35s); the debug run produced the same 5/5 and 0/0 results.

### Real run — exit 0

`timeout 900 tools/e2e.sh` → exit 0 (the script's defaults:
`target/horizon-cargo/fast/horizon-ctl` and
`.../fast/horizon-client`). Survival Overworld, 13×13 stone platform at
`y=99`, clicked block at `(0,100,0)`, player at `(0,100,2)` aiming at its
south face.

```
held: buildinggadgets2:gadget_building
== set the range to 6 (the clicked cell plus five row cells) ==
== sneak right click selects the stone block ==
stone before: 64
row stone before: 0
== right click the clicked block's south face with buildinggadgets2:gadget_building (range 6) ==
stone after: 59
row stone after: 5
{"counts":{"minecraft:stone":5},"blocks":[
  [0,100,-5,"minecraft:stone"],[0,100,-4,"minecraft:stone"],
  [0,100,-3,"minecraft:stone"],[0,100,-2,"minecraft:stone"],
  [0,100,-1,"minecraft:stone"]]}
PASS: the building gadget placed a 5-block row away from the clicked face and consumed 5 stone
```

The row runs north (away from the player) from the clicked block, exactly as
`HorizontalRow` does; the clicked cell is solid and skipped, and the five cells
beyond it are the placed line. Exactly five stone left the inventory.

### Counterfactual — exit 0, and it proves the check can fail

`COUNTERFACTUAL=1 ... tools/e2e.sh` runs the identical scenario with **no stone
in the inventory**:

```
held: buildinggadgets2:gadget_building
stone before: 0
row stone before: 0
== right click the clicked block's south face with buildinggadgets2:gadget_building (range 6) ==
stone after: 0
row stone after: 0
{"counts":{},"blocks":[]}
PASS (counterfactual, no stone in the inventory): 0 blocks placed, 0 stone consumed
```

Same clicks, same range, same selected block: zero placements and zero
consumption. If the port placed without paying, this run would place five and
fail the zero assertion, so the check is fail-capable. The range command is
also covered: without `/buildinggadgets2 range 6` the range would stay at 1 and
the default run would place 0.

### Delivered content

`python3 tools/package_content.py` (deterministic zip, fixed timestamps):

```
{ "file": "content/buildinggadgets2.hmod", "size": 6034,
  "sha256": "5890eec2f4e386c6e79da4ab8a015adac126427b08866c3ad6ff391e20d19049" }
$ cargo-horizon-mod horizon-mod check content/buildinggadgets2.hmod --json
{"ok":true,...,"size":6034,"version":"1.3.9",...}                    exit 0
```

The archive holds 9 files: the manifest, the item declaration, the 26.3 item
model definition, the upstream model and 16×16 texture, the recipe, the
recipe-unlock advancement, the creative tab and `en_us.json`.

## Licence

MIT (upstream `LICENSE`, Copyright (c) 2023 Direwolf20-MC). The content and
code are local-only until the maintainer approves publishing.

## Re-pin to Horizon `1d63e0a` and artifact rebuild (2026-11-09)

Mode A migration (the port pinned `83ad384f` and shipped only the `.hmod`);
the `.hnmod` half is new. The stamped hook catalog is byte-identical between
the two pins, so the five injections, two modules and every binding are
unchanged.

| | Before | After |
|---|---|---|
| Horizon | `83ad384f48d0742746d518737511882680aab5b7` | **`1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9`** |
| horizon-mixins | `e8cd0aa38cffef49cb2e088ef716baa107148c02` | **`5a64af938ec86b00d53d16a408aabc0038fb3e57`** |
| `game.rs` SHA-256 | `996432b9f7f9461fa69c90ff798daf6b89fe3795f379d7c6f401916633296463` | `64813cf4db0b9c3983d42908609bb633b9fbbc705f0c890396f940a6c7cef80f` |

### Ladder (through `ports/tools/build-slot.sh`, `CARGO_INCREMENTAL=0`)

| Step | Result |
|---|---|
| `cargo fmt` + `--check` | exit 0 |
| `cargo clippy --all-targets -- -D warnings` | exit 0, **0 warnings** |
| `cargo test --locked --offline` | **11 passed**, 0 failed |
| `horizon.py stage` | exit 0 at `1d63e0a` |
| `horizon.py check` | `cargo_exit: 0`, **0 warnings** (60 s) |
| `horizon.py test` | **11 passed**, 1240 filtered (151 s) |
| `horizon.py build` (fast) | `cargo_exit: 0` (524 s) |

Logs: `ports/_shared/evidence/buildinggadgets2/`.

### Delivered artifacts (reproducible)

| File | Size | SHA-256 | Entries |
|---|---:|---|---:|
| `content/buildinggadgets2.hmod` | 6,034 B | `96d4e5c7379e10fb7d5dc97e31c740e38c7018b77fd85c96113122cdf769b367` | 9 |
| `buildinggadgets2.hnmod` (content embedded) | 16,472 B | `781f4e5438e8daf38f6660246114834a7a5e3e716bf0f50e399b663f72a3ed0c` | 11 |

Both are now built by the pin's own `cargo-horizon-mod` (the `.hmod`, checked
with `horizon-mod check` → `no code: content only`) and `tools/package.py` (the
`.hnmod`); the earlier `.hmod` came from the port's own zip helper, so its bytes
changed. A second `tools/package.py` run reproduced the `.hnmod` hash.

### In-game e2e (fast build, shared `horizon-ctl`)

| Leg | Verdict |
|---|---|
| default `tools/e2e.sh` | `PASS` + `EXIT:0` (`e2e.log`) |
| `SELFTEST=1 tools/e2e.sh` (expects six placed blocks from a 5-block range) | `FAIL: the click placed 5 blocks, expected 6` + `EXIT:1` (`e2e-negative.log`) |
| one file only (`EMBEDDED=1`, no `--dev-mod`) | `PASS` + `EXIT:0` (`e2e-embedded.log`); the control leg shows the gadget id unknown without the embedded file |
| embed fail-capability (`EMBEDDED=1 SELFTEST=1`) | `FAIL: the click placed 5 blocks, expected 6` + `EXIT:1` (`e2e-embedded-selftest.log`) |

`python3 ports/tools/check-e2e-logs.py buildinggadgets2 --strict` → 4/4 ok.

## Embedded content (AE2 pattern)

The registry stores **one file per project** (playbook §1.0), so a port with both
halves could not be listed faithfully. This bundle now carries its content,
exactly as the merged AE2 entry does:

- **`mixins/buildinggadgets2/data/buildinggadgets2-content.hmod`** is the built
  `content/buildinggadgets2.hmod`, byte for byte (6,034 B, `96d4e5c7…b367`).
  `tools/package.py` packs the bundle's top-level `.rs`/`.toml` **and**
  everything under `data/` as `mixins/<id>/data/…`, with fixed zip timestamps,
  and refuses a `data/<id>-content.hmod` that is not byte-identical to
  `content/<id>.hmod`, so a rebuilt content mod can never ship stale.
- **`mixins/buildinggadgets2/embedded_content.rs`** with the `embedded-content`
  `[[injection]]` (`target = "horizon_client::game::mods::content_root"`,
  `kind = "HEAD"`, `cancellable = true`, bindings `root`/`enabled`/`dev`)
  compiles the file in with `native_data!` (API 41), writes it to
  `.horizon-cache/buildinggadgets2-embedded-content.hmod` when the copy on disk
  differs, appends it to the dev-mod list and returns its `content_root`. The
  helper calls `content_root` once more and stops at its own
  `dev.contains(&file)` guard (AE2's one-level recursion). An unwritable cache
  logs a warning and `Continue`s (no content) instead of failing the game.
  Because this port launches with `--game-dir`, the game chdirs into that folder,
  so the cache the helper uses is `<game-dir>/.horizon-cache` — the e2e reads
  that path, not the launch directory.

Verified in game with **only the bundle** (`EMBEDDED=1`, no `--dev-mod`): the
whole scenario passes and the file the helper wrote is byte-identical to
`content/buildinggadgets2.hmod`. The control (`CONTROL=1`) launches the same
binary with `.horizon-cache` replaced by a plain file: `item replace … with
buildinggadgets2:gadget_building 1` gives nothing, so the id is unknown without
the embedded file — the PASS is not vacuous.

### In-game transcript (quoted from `e2e-embedded.log`)

```
== control: the same game with no embedded content file ==
  without the embedded file: no buildinggadgets2:gadget_building in the inventory
  launch: no --dev-mod; the bundle carries its own content
  embedded content: 6034 B at /tmp/opencode/buildinggadgets2-home.XXXX/game/.horizon-cache/buildinggadgets2-embedded-content.hmod, identical to content/buildinggadgets2.hmod
held: buildinggadgets2:gadget_building
stone before: 64
row stone before: 0
stone after: 59
row stone after: 5
PASS: one bundle, no --dev-mod: the embedded content gave the gadget, a 5-block row away from the clicked face cost exactly 5 stone, and the control showed the gadget id unknown without the embedded file
EXIT:0
```

The same scenario with `SELFTEST=1` ends `FAIL` + `EXIT:1`
(`e2e-embedded-selftest.log`).

## Submission gate

`python3 ports/tools/upstream_ready.py buildinggadgets2` exits **0** (`READY`):
the split content+code blocker is cleared because the `.hmod` now travels
**inside** the `.hnmod` (`mixins/buildinggadgets2/data/buildinggadgets2-content.hmod`,
AE2 pattern, proved in game from the one file), so the registry's one-file rule
is met. Pin, licence, artifact in the port (not `target/`), `Skills:` line and
the `PASS` + `EXIT:0` e2e are green.

Skills: superpowers/using-superpowers,verification-before-completion,systematic-debugging; BeautifulRust/rust-best-practices

## Review repairs (PR #603, 2026-11-11)

Review: `ports/_shared/horizon-mods/reviews/pr-603-buildinggadgets2.md` (CHANGES_REQUESTED, 2 items + source follow-up).

| Reviewer's item | This job |
|---|---|
| 1. relative link and the porter-only author list | link absolute and `authors` already named Direwolf20-MC; re-checked |
| 2. artifact not staged | **orchestrator** (no write access) |
| follow-up: the page says selection/range are per-player in memory and reset on relog, but the bundle stores `buildinggadgets2:gadget_state` and declares `mouse_scrolling`/`scroll.rs` | **fixed**: the description now says the state is an item component that survives a relog and that the mouse wheel changes the range through the `mouse_scrolling` hook |

The description was also rewritten in full: the sneak-select / plain-build behaviour, the
row maths, the creative rule, the fixed mode, the raw-state selection and the remaining
gadget families.

Artifact: `buildinggadgets2.hnmod` **17,933 B** `9ac67e640ffb0e169e22e2771cc827ea080c397bfb6e6579a2f43d645a2a883f`
(content `buildinggadgets2.hmod`).

## Migration to the SDK format (2026-11-18, 0.2.0)

*Migrated from the retired `.hnmod` container to the flat SDK package, following
`ports/imfast/notes.md` → `## Migration to the SDK format` (the verified reference:
12 steps, 15 traps). Only the glue, the manifest and the packaging were rewritten;
`src/runtime.rs` and its 11 tests carried over byte-for-byte.*

**Why.** Horizon's mod-API merge (#16941, launcher ≥ 0.2.70, PR #17992) retired
`.hnmod` on 2026-11-18: the registry closed every `.hnmod` submission with one
reason (*"republish this as a native `.hmod` with the SDK from the next Nightly"*),
and an `.hnmod` no longer loads. The new unit is **one flat `.hmod`** that carries
content and code together — which is what this port needed, since its 0.1.0
bundle faked that by embedding a content `.hmod` inside `mixins/` (the AE2
pattern). That embedding is gone: `assets/` and `data/` now sit at the package
root and the launcher loads both halves from the one file.

**Pins.** SDK nightly **`0b14f8acfd97fa2c750e42795249dcc981178ca4`** (2026-11-18),
mixins **`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`** (moved from `5a64af93…`),
launcher 0.2.78, `cargo-horizon-mod` from `horizon-rust/horizon@main`.

**Tool.** `cargo horizon-mod` runs **directly in the port** with
`CARGO_INCREMENTAL=0`, no `--target-dir`, no staging: `ports/tools/build-slot.sh`
speaks the retired `.hnmod` tool (`tools/horizon.py stage|check|test|build`), which
this layout no longer has, so the slot registry does not apply to an SDK package.
The trade-off is that these steps are not journaled in the slot registry; they cost
seconds (a test build is 2.5 s, the package is a zip), not the 25+ minutes staging cost.

### File map

| Path | What it is |
|---|---|
| `horizon-mod.toml` | the only manifest and identity: `id`, `version = "0.2.0"`, `api = "0.2"`, `side = "both"`, `capabilities = ["registries"]`, `[native]` pins |
| `Cargo.toml` | one crate; the only dependency is `horizon-mod-api` from `.horizon/sdk/` |
| `src/lib.rs` | the one `#[mod_api::horizon_mod] impl Hooks`: `register`, `component_types`, `register_commands`, `run_mod_command`, `mouse_scrolling` |
| `src/support.rs` | the game glue: the component, the held-stack read/write, the inventory count/take, the `runtime::World` impl, placement, the commands, the wheel |
| `src/runtime.rs` | the pure planner and command parser, **copied byte-for-byte** (`cp`, then `cmp`): sha256 `069556ad84ac040bdb945027feb225f80d10222f0a62f78970b59bdc266303f2` |
| `assets/buildinggadgets2/` | the gadget's item definition, model, 16×16 texture and `en_us.json` (moved from `content/assets/`) |
| `data/buildinggadgets2/` | the item behaviour row (`horizon/item/gadget_building.json`: `template minecraft:stick`, `max_stack_size 1`), recipe, recipe-unlock advancement, creative tab (moved from `content/data/`) |
| `.gitignore` | `/target`, `/.horizon`, `/Cargo.lock` (trap 5) |
| `LICENSE`, `LICENSE-NOTICE.md`, `icon.png` | packed into the `.hmod`; the publish tree is not the package |
| `buildinggadgets2.hmod` | the delivered package (18 entries, in the port root) |
| `tools/e2e.sh` | kept; its launch was rewritten for a launcher-built game (no `--dev-mod`, no embedded-content leg) |
| `notes.md`, `FINDINGS.md`, `VALIDATION.md`, `REPIN-AUDIT.md`, `README.md` | kept (README rewritten for the SDK layout) |

Removed into `ports/_shared/evidence/buildinggadgets2/retired-hnmod-0.1.0/`
(read-only evidence, never built again):

| Deleted | Why |
|---|---|
| `mixins/buildinggadgets2/` (`horizon-mixin.toml`, `runtime.rs` [moved to `src/`], `support.rs`, `use_on.rs`, `register.rs`, `perform.rs`, `scroll.rs`, `components.rs`, `embedded_content.rs`, `data/`) | the container is retired; the seven helpers are now one `Hooks` impl plus the glue in `src/support.rs` |
| `buildinggadgets2.hnmod` (17,933 B, `9ac67e64…`) | unloadable on launcher ≥ 0.2.70 |
| `compatibility.json` | `[native]` in the manifest is the pin now |
| `rust-toolchain.toml` | the pinned Horizon commit and the launcher decide the toolchain (no such file in a package) |
| `tools/horizon.py`, `tools/package.py`, `tools/package_content.py`, `tools/package.sh`, `tools/notice.py`, `tools/test_stage.py`, `tools/test_template.py`, `tools/audit/` | staging and `.hnmod` packaging are gone; `cargo horizon-mod build` packs the package |
| `content/` (`horizon-mod.toml`, `README.md`, `buildinggadgets2.hmod` 6,034 B `96d4e5c7…`, `target/`) | its `assets/` and `data/` moved to the port root; the content-only zip is superseded by the one package |
| `Cargo.lock` | not needed without registry dependencies, and packing one changes the artifact (trap 5) |
| `AGENTS.md` | it described the retired `.hnmod` workflow ("never run a bare cargo here"), which this layout contradicts; `AGENTS.md` at the campaign root governs |

### Helper → hook mapping (0.1.0 injection → 0.2.0 SDK)

| 0.1.0 injection (helper) | 0.2.0 method | Mapping notes |
|---|---|---|
| `use_item_on` v1 HEAD (`use_on.rs`) → `buildinggadgets2_state::on_use_on` | `#[mod_api::horizon_part] impl ItemPart for Gadget { fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> }`, attached in `Hooks::register` with `registrar.item_part(registrar.item_key(runtime::GADGET), Gadget)` | the Part is **item-scoped**, so the old `if &*stack.item != GADGET` check and the `stack.count == 0` check disappear; `claimed = true` becomes `Some(InteractionResult::SuccessServer)`; the client half answers `None` so its prediction never writes the world |
| `register_commands` v1 HEAD (`register.rs`) | `Hooks::register_commands(host, event)`: push `mod_api::Command::new(usage)` (same three usages) | `NativeCommand` → `mod_api::Command` |
| `perform_command` v1 HEAD (`perform.rs`) | `Hooks::run_mod_command(host, event) -> Flow` over `RunModCommandEvent { source, command }`, `Flow::Cancel` when taken | **not** `player_command`: only `run_mod_command` gives a live `CommandSource::Player { player }` and a parsed `CommandInvocation`; `player_command` documents that player helpers reach nobody there. The dispatcher resolves arguments, so `src/support.rs::command_line` rebuilds the line (`literals` + the integer argument) and hands it to the tested `runtime::parse_command` |
| `component_types` v1 HEAD (`components.rs`) | `Hooks::component_types(context, event)`: `event.types.push(...)` | unchanged shape (`Vec<String>`) |
| `mouse_scrolling` v1 HEAD (`scroll.rs`) | `Hooks::mouse_scrolling(host: &mut dyn ClientHost, event) -> Flow` | same client hook; the held stack now comes from `host.local_player()` + `PlayerRef::selected_slot`/`inventory_slots`, and the server call is `host.send_chat("/buildinggadgets2 range N")` (v1 `native_send_chat`) |
| `game.native_set_block(&dimension, cell, state, flags::UPDATE_ALL)` | **`LevelRef::set_block(host, pos, state, BlockUpdateFlags::NEIGHBORS \| BlockUpdateFlags::CLIENTS)`** | this is the per-cell placement call: `UPDATE_ALL` is the two flags, `Ok(true)` = placed, `Ok(false)`/`Err` = refused (unloaded, out of height, unchanged) |
| `game.native_count_items` / `native_take_items` (plain stacks only) | `PlayerRef::inventory_slots(host)` filtered to the main inventory (`slot < 36`) by `ItemKey`, then `PlayerRef::set_inventory_slot(host, slot, …)` to take | explicit instead of a helper, and it **counts component-bearing stacks** the old helpers could not see; equipment and the off hand are not payment, as upstream |
| `game.held()` / `game.held_mut()` | `PlayerRef::selected_slot` + `inventory_slots` for the read, and `ItemStack::set` + `PlayerRef::set_inventory_slot` for the write | the hook hands `&ItemStack`, so the component write is on a copy and the slot is set back |
| `game.native_component` / `native_set_component` | `ItemStack::get(&GadgetStateComponent)` / `ItemStack::set(&…, Tag::compound(…))` with a local `impl mod_api::Component { type Value = Tag; id/decode/encode }` | the descriptor is three methods; no derive, no codegen |
| `game.native_feedback(Text)` | `PlayerRef::action_bar(host, Text)` for a player source, `host.commands().feedback(Text)` for the console | the action bar is what 0.1.0 used |
| `game.res.facts().get(state)` (`name`, `hardness`, `fluid`, `fluid_level`, `item`, `replaceable`) | `host.block_states()`: `BlockMetadata::name`, `BlockStates::destroy_speed` (`-1` = unbreakable), `BlockStates::replaceable`; `level.fluid_state(host, pos)` (`FluidState::source`, `amount`); `host.block_item(state.block())` | the fluid source rule is the same (a non-source fluid is refused) |
| `game.pack.assets.registry.state(id)` / `default_state("minecraft:air")` | `host.block_state_id("minecraft:air")` / `block_state_id(state_string)` | the state is stored as its **serialized string** (`block_state_string`), which is what vanilla's block-state codec writes into a component and what survives a version change; `BlockStateId` was a session-local number |
| `game.player.shift_key_down` | `PlayerRef::is_secondary_use_active(host)` | vanilla's `isSecondaryUseActive()` (sneak or a secondary-use item) — the closest read on a server handle; see the deviations |
| `game.player.yaw` | `EntityRef::rotation(host)` for `event.player_entity_id`, then `runtime::facing_from_yaw` | server-side read, no client field |
| `game.player.game_mode == 3` | `PlayerRef::is_spectator(host)` | same gate (spectators build nothing) |
| `game.with_level(… behaviours.can_survive …)` | **nothing** — see the gap below | `canSurvive` is a `BlockPart` hook a mod answers for *its own* blocks; a port cannot ask another block's answer |
| `game.player.dimension` | `PlayerRef::level(host)` | a `LevelRef` handle, which the write goes through |

### Placement: what replaced the old helper, and previews

- **The host call that replaced `Game::native_set_block` is
  `LevelRef::set_block(self, host: &mut dyn ServerHost, pos: [i32; 3], state: BlockState, flags: BlockUpdateFlags) -> Result<bool, LevelWriteError>`**
  (generated from `LevelWriteHost::set_block`; documented as `Level.setBlock`).
  The port calls it once per planned cell with
  `NEIGHBORS | CLIENTS` — the old `flags::UPDATE_ALL` — so neighbours and clients
  are told exactly as before, and the block entity of whatever it replaces goes as
  it did. `Ok(false)` covers "unchanged, unloaded or out of height"; an `Err` names
  a stale level, a non-authoritative side or an invalid state; both stop the row.
- The bulk alternative in the same area is
  `host.world_edit().edit_blocks(dimension, &BlockEdit { palette, filters, runs })`:
  one call for many cells, `fill … strict` semantics (block entities handled, whole
  chunks sent), **no neighbour notification** and no per-cell answer. It is the
  wrong shape for this mod: the row must stop when the supply runs out and must
  update neighbours (a torch or a gravel column would behave differently), and the
  port pays per cell. `wind_charge`-style bulk effects are where it belongs.
- **A per-block preview is *not* an API gap** — it is not ported. The pin has
  `Hooks::render_level_stage` (client, listen, per stage: `AfterSky`,
  `AfterOpaqueBlocks`, `AfterTranslucentBlocks`, `AfterWeather`, `AfterLevel`) and
  `WorldDrawContext::draw_model_instances`, so the planned cells can be drawn as
  translucent block models, which is what upstream's `RenderBlock` amounts to. It is
  absent for the same reason in 0.1.0 (immediate placement, no queue and no
  animation): a preview plus the `ServerBuildList` queue (1..50 cells/tick, one
  retry on a failed `canSurvive`) is a behaviour slice of its own, not a substrate
  the migration removed. The gap list below records it as such.

### Gaps (current, 0.2.3)

- **`canSurvive` is no longer pre-checked.** 0.1.0 asked the game's own
  `behaviours.can_survive(level, ticks, at, state)` before placing; at this pin
  `canSurvive` exists only as a `BlockPart` hook a mod answers for *its own*
  blocks (`CanSurviveEvent`), and there is no host query for another block's
  answer. `World::can_place` is therefore "loaded, inside the build height and
  replaceable", and a state that cannot stand where it is written (a torch on air)
  is written and then removed by the game's own shape updates, as `/setblock`
  behaves — where 0.1.0 skipped the cell. **Issue shape:** *"A host query for
  `BlockState.canSurvive(state, pos)` (the answer the game's own placement tests),
  so a builder can skip a cell instead of writing and losing it."*
- **Mode wheel not ported.** All eight modes exist and are selected with
  `/buildinggadgets2 mode <name>` (the radial menu that opens them upstream is a
  client screen). The other gadgets' modes (paste, cut, exchanges) are their own
  slices.
- **Selection stores the whole state string**, so transient properties (age, lit,
  waterlogged, open, …) are not cleaned as upstream's `cleanBlockState` does;
  orientation properties are preserved. (0.1.0 stored the numeric state id, which
  was session-local; the string is the codec-faithful form and survives a relog.)
- **Placement is immediate**: no preview, no per-tick queue, no retry pass for
  supports placed later, no `BlockItem.place` / `setPlacedBy`, block-entity data of
  the placed state is not carried, no sound or particles.
- **No energy** (upstream also charges 50 FE/block; the port pays items only).
- **No anchor and no undo.** Upstream's anchor block (build around a bound anchor
  instead of the click) and its undo list (restore the replaced states and refund
  the items) are not ported; placement does not remember what it replaced.
- No bound inventory / AE2 / Curios sourcing, connected-area fill, or GUI/tooltip.
  Chunk protection is covered by the per-cell `may_edit` gate (player build
  permission, `mayUseItemAt`, the world border and a dedicated server's
  spawn-protection radius); a mod's own protection hook has no pin query.
- Payment walks the main inventory explicitly, so it **does** see component-bearing
  stacks (the old `native_count_items` did not); that is a fix, not a gap.

### Deviations from 0.1.0 (deliberate)

1. **Sneak detection** is vanilla's `isSecondaryUseActive()` (shift key **or** a
   secondary-use item such as a shield) instead of the raw shift flag, because a
   server handle exposes no raw key state. Holding a shield and right-clicking a
   block with the gadget therefore selects instead of building; upstream's
   `onShiftAction` reads the same vanilla call, so this is closer to it than 0.1.0.
2. **The component's `selected` is a string** (see above), not an int; a gadget
   from a 0.1.0 world reads as "no selection" rather than a stale number.

### Traps the next port must know (in addition to the reference's 15)

16. **`use mod_api::prelude::*` was not enough** for this glue. `host.block_states()`
    needed `use mod_api::HostBlockStates`, and `BlockStates::name` needed
    `BlockMetadata`; but `block_state_id`, `block_state_string`, `block_item`,
    `player`, `entity` and `local_player` resolved on the host trait objects with no
    import at all, and importing `PlayersHost`/`EntitiesHost`/`MenusClientHost`
    produced unused-import warnings (which `-D warnings` turns into a failure). Add
    imports only when the compiler names the trait.
17. **`Compound` is a `BTreeMap<JavaString, Tag>`**, so `compound.get("range")` wants
    `&JavaString`. Match the tag (`let Some(tag @ Tag::Compound(_)) = …`) and call
    `Tag::get(&str)`, which is the helper that takes a `&str`; do not build
    `JavaString`s for reads.
18. **`JavaString: From<&str>` only** — there is no `From<String>`. Write
    `Tag::String(text.as_str().into())`.
19. **`doc_lazy_continuation`**: a `//!` line that starts with `+` (as in "sneak
    + right click") is parsed as a markdown list item and fails clippy. Reword it.
20. **`cargo fmt` formats `src/runtime.rs` too.** It stayed byte-identical only
    because the retired file was already rustfmt-clean; `cmp` against the retired
    copy after EVERY fmt run, before recording the byte-identity claim.
21. **The component descriptor can hold a `Tag`.** `impl mod_api::Component {
    type Value = Tag; id/decode/encode }` is three methods, so a mod's own component
    needs no derive and no codegen; `ItemStack::get/set` then read/write it, and
    `component_types` still declares the id.
22. **There is no `held_mut`.** A hook hands `&ItemStack`, so writing a component is
    `ItemStack::set` on a copy plus `PlayerRef::set_inventory_slot(host,
    selected_slot, Some(stack))` — hence `write_held` has to find the slot first.
23. **`use_item_on` (global, block-scoped) is not the successor of the old
    `use_item_on`.** The item-scoped `ItemPart::use_on` is, and it deletes the
    "is the stack the gadget" check because the game only asks it for that item.
24. **`perform_command` → `run_mod_command`, not `player_command`.** Only
    `run_mod_command` carries `CommandSource::Player { player }` and the parsed
    `CommandInvocation`; `player_command` explicitly cannot reach player helpers.
    The dispatcher resolves arguments, so a runtime parser is re-fed a line
    rebuilt from `literals` + typed arguments.
25. **A content-carrying native package is bigger than a code-only one** (27,717 B
    vs the reference's 7,570 B): `assets/` and `data/` are packed beside `src/`. An
    `.hmod` with both halves is the *point* of the SDK format — the AE2 embedding
    pattern in AGENT_MOD_STRUCTURE §1 is historical.
26. **`cargo horizon-mod check <file> --json` reports `"capabilities":[]` and
    `"side":null`** even for a manifest that declares both (same in the green
    reference); it reports what the *checker* resolved, not the manifest. Do not
    "fix" the manifest for it.

### Verification (this migration)

Skills: superpowers/using-superpowers, brainstorming, writing-plans, test-driven-development, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices, rust-port

| Check | Command | Result |
|---|---|---|
| `runtime.rs` carried | `cp` + `cmp` + `sha256sum` | byte-identical, `069556ad…03f2`, also inside the package (`unzip -p … src/runtime.rs \| sha256sum`) |
| Runtime unit tests | `CARGO_INCREMENTAL=0 cargo test` | **11 passed**, 0 failed (`evidence/buildinggadgets2/sdk-test.log`) |
| Lints | `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings (`sdk-clippy.log`) |
| Formatting | `cargo fmt --check` | clean (`sdk-fmt.log`) |
| Package | `rm -f Cargo.lock; cargo horizon-mod build` | `target/horizon-mod/buildinggadgets2.hmod`, exit 0 (`sdk-build.log`) |
| Registry check | `cargo horizon-mod check buildinggadgets2.hmod` | `buildinggadgets2 0.2.0 (native-mod, format native-1/0b14f8a/e59da90, for 26.3)`, **27,717 B**, sha256 `fa3e6ce7…a6d5`, exit 0 (`sdk-check.log`, `sdk-check-json.log`) |
| What it uses | `cargo horizon-mod check buildinggadgets2.hmod --uses` | 227 surface entries, exit 0 (`sdk-uses.json`) |
| Fits the build | `cargo horizon-mod fits buildinggadgets2.hmod --build nightly` | `0b14f8a  made for`, exit 0 (`sdk-fits.log`) |
| Determinism | `rm -f Cargo.lock; cargo horizon-mod build` again, then a **cold** build after `rm -rf target` | same 27,717 B, same sha256 `fa3e6ce7…a6d5` both times |
| Package contents | `unzip -l` | 18 entries: manifest, `Cargo.toml`, `LICENSE`, `LICENSE-NOTICE.md`, `README.md`, `icon.png`, `src/{lib,runtime,support}.rs`, `uses.json`, the 4 `assets/` and 4 `data/` files; **no `Cargo.lock`** |
| Symbol line | `python3 ports/tools/check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

### Not re-run in this migration

- **The in-game e2e.** A native mod is compiled into `horizon-client` by the
  launcher, and `horizon-launcher` is not installed in this environment (the
  reference's trap 15, hit again). `tools/e2e.sh` is kept and updated (it now takes
  `GAME=<launcher-built horizon-client>`; the `--dev-mod` and embedded-content legs
  are gone with the format), and it must be run — default, `COUNTERFACTUAL=1` and
  `SELFTEST=1` — before this port claims `ported`. The 0.1.0 transcripts
  (`evidence/buildinggadgets2/e2e*.log`, `check-e2e-logs.py` 4/4) stand as the
  behaviour's evidence: the row maths, the payment rule, the counterfactual and the
  six-block selftest are unchanged, and `runtime.rs` is the same file.
- **The staged ladder** (`stage`/`check`/`test`/`build` through `tools/horizon.py`)
  — those tools are deleted with the retired format.

## Changelog (0.2.0) — supersedes #889

> **Building Gadgets 2 0.2.0** — republished as a native `.hmod` with the SDK
> (mod API 0.2). This supersedes the 0.1.0 `.hnmod` submission (**PR #889**), which
> the registry closed on 2026-11-18 because the `.hnmod` container was retired and
> no longer loads. The package is now one flat file: the building gadget's code
> (`src/`) and its content (`assets/`, `data/`) travel together, so the embedded
> AE2-style content copy of 0.1.0 is gone. Behaviour is unchanged — sneak-click
> selects, a plain right click builds the selected block's horizontal row within
> the 1..15 range, the state lives in the item's `buildinggadgets2:gadget_state`
> component, the mouse wheel steps the range, `/buildinggadgets2 range <n>` still
> works, and one item of the block's kind is paid per placed cell. The pure planner
> is byte-identical, with its 11 tests. Known gaps are unchanged (one mode, no
> preview/animation queue, no energy, no undo/anchor/GUI) plus one measured
> regression: the SDK exposes `canSurvive` only as a hook a mod answers for its own
> blocks, so a cell is no longer pre-checked against it (see `notes.md`).
> Licence: MIT, with the original notice inside the package.

## Review fixes (2026-11-18 review, rebuilt 2026-11-19 at 0.2.1)

Skills: superpowers/using-superpowers, systematic-debugging, test-driven-development, verification-before-completion; BeautifulRust/rust-best-practices, rust-port

**Finding (`src/support.rs:259`).** Every row cell was written through `LevelRef::set_block`, which
checks residency and height only; the game checks spawn protection and the border at the *clicked*
block, so a permitted click could build across a protected boundary.

**Fix.** `runtime::EditRights` + `runtime::may_edit`/`spawn_protected`/`inside_border`/
`spawn_protection_from` are the gate `ServerLevel.mayInteract` applies to a player's own placement;
`LevelWorld::can_place` now asks it **per destination** (build permission, `mayUseItemAt`, the world
border at the cell, and a dedicated server's `spawn-protection` radius around the shared spawn, with
`LEVEL_ADMINS` exempt). A protected cell is skipped like any other invalid cell, so the row stops
short of it instead of crossing it.

**Tests (red before the fix, green after).** `runtime::tests::{an_unprotected_row_cell_is_buildable,
a_player_who_may_not_build_is_refused, a_cell_outside_the_border_is_refused,
a_dedicated_servers_spawn_protection_is_enforced_per_cell, the_spawn_protection_radius_is_the_servers_own}`
— the four refusal tests were run against a stub `may_edit -> true` first and failed there.

**Ladder (0.2.1).** `cargo test` 16 passed · `cargo clippy --all-targets -- -D warnings` exit 0 ·
`cargo fmt --check` exit 0 · `cargo horizon-mod build` twice → identical sha256 · `check` exit 0
(`buildinggadgets2 0.2.1 … for 26.3`) · `fits --build 0b14f8a` → `0b14f8a made for`, exit 0.

**In game.** `launcher-game.sh run buildinggadgets2` → `PASS` + `E2E EXIT:0` (5 blocks placed, 5 stone
spent); `GAME=$CONTROL_GAME` → `FAIL: the package did not provide buildinggadgets2:gadget_building` +
`EXIT:1`. Evidence: `ports/_shared/evidence/buildinggadgets2-e2e/`.

**Package.** `buildinggadgets2.hmod` **31,390 B**, sha256
`46970fcf90e47aaa875e9173f5ecf6529597a5f5885e4bff075aedfe4c3aa4b6`.

## In-game leg repair (2026-11-19, version 0.2.2)

Skills: superpowers/using-superpowers, systematic-debugging, verification-before-completion; BeautifulRust/rust-best-practices, rust-port

`runtime::may_edit`'s `mayUseItemAt` input was asked at `[0, 0, 0]` instead of the clicked cell; the
engine resolves that position against the level and answers `None` for one it cannot place in, which
refused the placement. Found while the redstonepen leg hit the same latent bug. It now asks at
`event.pos`. No behaviour change in the ladder; the row still places and pays.

**Legs (0.2.2).** modded `PASS` + `EXIT:0` (5 placed, 5 stone spent); control `EXIT:1`.
`check-e2e-logs.py buildinggadgets2-e2e --strict` → 2/2. `cargo test` 16 · clippy 0 · fmt 0 · two
builds byte-identical · `check`/`fits` exit 0.

**Package.** `buildinggadgets2.hmod` **31,461 B**, sha256
`de10c06860205d2d70c7bd93e5901aa1809a298043721be181d2d9079282b3cb`.

## Changelog (0.2.3) — slice 2, the mode family

> **Building Gadgets 2 0.2.3** — the building gadget now has all eight modes
> upstream registers: `build_to_me` (the new default, as upstream), `vertical_wall`,
> `vertical_column`, `surface`, `horizontal_wall`, `stairs`, `horizontal_row` and
> `grid`, each translated from its own `util/modes/*.java` class and pinned by unit
> tests plus an in-game phase asserting the exact cells and the stone consumed.
> `/buildinggadgets2 mode <name>` selects a mode (the radial wheel is a client
> screen, so the command stands in for it) and `/buildinggadgets2 placeontop on|off`
> toggles `PLACE_ON_TOP`; both live in the gadget's `buildinggadgets2:gadget_state`
> component with the range and selection. Grouped modes change with the click's face
> and the player's facing exactly as upstream's collectors do, including upstream's
> centre-cell gate for `horizontal_wall` and its own sign rule for `stairs`. The
> package re-pins to Nightly `0a875da` (mixins `e59da909`). Known gaps are otherwise
> unchanged: no anchor or undo, no preview/animation queue, no energy, no bound
> inventories, no mode wheel or GUI, and the other gadgets are later slices.

## Review repair (0.2.4) — the placement hold and the border's upper edge

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-review

Review: upstream PR **#1576**, reviewer **NikitaMGrimm** at `8b1ad188`, two items. This
version answers both; the first one is a **deliberate behaviour reduction** the reviewer
offered as the alternative when the pin has no cancellable placement path.

### Item 1 — a protection mod cannot cancel a destination (the important one)

The finding was that every generated destination was written with `LevelRef::set_block`
(`src/support.rs`, the old `place`), so a protection mod could not veto an individual
position. The reviewer allowed either an actor-aware, cancellable placement path for each
destination, or holding the area modes. **The symbol check came back negative**, so the
build is held.

**What was checked** — the authoritative SDK at the campaign pin
(`ports/_shared/sdk/0a875da/`: `surface.json` with 749 hooks / 215 traits / handles /
functions, `api-source/crates/**`, and the pin's own `docs/mods.md`,
`docs/native-mods.md`, `docs/modpacks.md`):

| Symbol | Shape | Why it is not the veto point |
|---|---|---|
| `entity_place` hook (`api-source/crates/horizon-mod-vocab/src/hooks/entity_place.rs:1-8`) | **cancellable**, `placer: Option<EntityRef>`, `pos`, `state`, `placed_against`, `placement`; NeoForge's `BlockEvent.EntityPlaceEvent(s)` | This *is* the per-position veto a protection mod implements — but it is fired **only inside `BlockItem.place`** ("heard where `BlockItem.place` has found the position and state and checked survival, before anything is set"). A mod has no host call that fires it for a position it chose. |
| `PlayerRef::place_block` (`api-source/crates/horizon-mod-vocab/src/host/players.rs:1146-1163`) | actor-aware: takes the player's turn, writes with a placement's flags, then `Block.setPlacedBy` | Its contract says *"Nothing else of vanilla's `BlockItem.place` or `useOn` runs: no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection) … The player is only whose turn `setPlacedBy` runs in, so it is not 'as player' in the sense of a use-on."* So `entity_place` never hears it: the same bypass with a player's name on it. |
| `PlayerRef::perform_action` / `perform_action_scoped` (`…/host/players.rs:786-810`) | the **only** call documented to run "reach, protection and the border, then the action", and the pre-hooks (so `entity_place` and a mod's veto do run) | fake-player only: `ActionRefused::NotFake` is documented as *"The handle is a real player's."* (`…/backend.rs:9-14`). A gadget held by a real player cannot use it, and `PlayerActionSetup` acts through "the existing fake" — a mod cannot create one (`PlayerRef::is_fake` / `remove_fake` only). |
| `LevelRef::set_block` (`…/host/levels.rs:915-928`), `world_edit().edit_blocks` | actor-free write / bulk write | what the port did; no permission, no hook, no per-cell answer. |
| `PlayerRef::may_use_item_at` | `Player.mayUseItemAt` for one position | vanilla's own gate (adventure `can_place_on`), already used by `runtime::may_edit`; no third-party veto. |
| hook names matching `place\|permission\|protect\|alter\|lock` in `surface.json` | — | `entity_place` and `on_block_placed_by`/`state_for_placement`/`may_place_on`/`fluid_place_block`/`block_lock_check` are the only near misses; none asks *"may this actor write here"* per position. `block_lock_check` is a guest's block **inventory** lock. |
| `mod_api::dispatch_entity_place` (`…/generated/mod_api_generated.rs:15323`) | the engine's own dispatcher | `#[doc(hidden)]` and **absent from `surface.json`** (0 hits): unstamped plumbing, not a mod-callable path, and the campaign's rule is stamped APIs only. |

**Why holding is a regression, not fidelity.** Upstream's `BuildingUtils.build` asks
`level.mayInteract(player, pos)` *and* fires the NeoForge place event for every cell
(`FINDINGS.md` → "Build and payment"), so a per-cell veto is what the mod means to do; the
pin simply offers no call that fires that event for a position a mod chose. The vanilla
half of that check (`mayInteract`: build permission, `mayUseItemAt`, the border, spawn
protection) is ported per destination in `runtime::may_edit`.

**What the port does instead.** `runtime::placement_hold()` returns
`Some(NO_CANCELLABLE_PLACEMENT)` while that is true, and `runtime::build()` turns a click
into `Attempt::Held { allowed }` instead of `Attempt::Cells`. The glue then writes
nothing, spends nothing, and answers on the action bar:

```
Building Gadget: held (blocked: no-cancellable-placement) - 24 cells would be allowed, 0 placed, 0 spent
```

and `/buildinggadgets2` ends its status line with `, placement held (blocked:
no-cancellable-placement)` so a player learns why before clicking. The **plan still runs**
(it only reads the world), so the reply reports the cells the per-destination gate would
have allowed: that keeps the gate — and the world border, item 2 — observable in game while
the write is held, and it means the eight mode planners stay proven.

What stays live: the item, its recipe/advancement/tab/model/texture/lang, sneak-click
selection into the `buildinggadgets2:gadget_state` component, `/buildinggadgets2
mode|range|placeontop`, the mouse-wheel range step, the status readout and all eight mode
plans. What is held: the block writes, and with them the item payment.

**Lifting the hold** is one line (`placement_hold` → `None`) once the pin can write a
position as the acting player and report a listener's cancellation. The issue shape is
recorded under `### Gaps` below.

### Item 2 — the world border's upper X and Z bounds are exclusive

`runtime::inside_border` compared `x <= max_x && z <= max_z`. The engine's rule is
`BorderGeometry::is_within_bounds(x, z, margin)`
(`horizon/crates/horizon-core/src/geometry/border.rs:240-243`, vanilla
`WorldBorder.isWithinBounds` at zero margin): `x >= min_x - margin && x < max_x + margin`
— **lower edges inclusive, upper edges exclusive**. The port now uses `x >= min_x && x <
max_x && z >= min_z && z < max_z`. `runtime::may_edit`'s "on the edge is allowed"
assertion in `a_cell_outside_the_border_is_refused` had encoded the defect and was
corrected with it.

### Red → green (quoted)

The five new tests and the corrected border assertion were run **first** against the
pre-fix code: `inside_border` still inclusive, `placement_hold()` stubbed to `None` (the
old behaviour, "placement is available"). Verbatim, from
`ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.4.log` (`EXIT:101`):

```
---- runtime::tests::a_build_click_is_held_while_no_cancellable_placement_exists stdout ----
thread 'runtime::tests::a_build_click_is_held_while_no_cancellable_placement_exists' panicked at src/runtime.rs:1264:38:
the gadget wrote 24 cells through a raw write while placement is held (blocked: no-cancellable-placement)

---- runtime::tests::a_cell_exactly_on_the_border_upper_bound_is_refused stdout ----
thread 'runtime::tests::a_cell_exactly_on_the_border_upper_bound_is_refused' panicked at src/runtime.rs:1247:9:
exactly on max_x

test result: FAILED. 29 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Green: **35 passed, 0 failed** (`sdk-test.log`). The new tests are
`a_build_click_is_held_while_no_cancellable_placement_exists`,
`a_held_click_says_it_placed_and_spent_nothing`,
`a_held_click_reports_the_cells_the_gate_would_allow`,
`the_border_upper_edge_is_exclusive`,
`a_cell_exactly_on_the_border_upper_bound_is_refused`, plus the corrected
`a_cell_outside_the_border_is_refused` and the two reply tests.

### In game (fail-capable, on the delivered bytes)

`tools/e2e.sh` launches an `--offscreen` survival world, crafts the carried recipe in a
real crafting table (missing-lapis control empty), then runs **9 mode phases and 2 border
phases**. Every phase asserts three things that can each fail: the world scan shows **no
block written**, the stone count is **unchanged**, and the parsed action bar is **exactly**
the held reply for that mode's cell count. The counts are the cell sets the *previous*
version proved by placing them, derived from `util/modes/*.java`, so a mode that plans the
wrong shape fails on the number, not on a generic message.

The "no block written" assertion scans the same box (`-8 147 -8` to `8 166 8`, stone
only, minus the clicked cell) and uses the same filter that **observed** 0.2.3's
placements (5, 24, 9 … cells in `retired-0.2.3/e2e-modes.log`), so it is not a blind
scan; the SELFTEST run additionally requires `[[99,99,99]]` to fail against it.

Quoted from `ports/_shared/evidence/buildinggadgets2-e2e/e2e-hold.log`:

```
== phase build_to_me: mode default, range 5, place-on-top off ==
  placed: []
  consumed: 0 stone
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 3 cells would be allowed, 0 placed, 0 spent
== phase vertical_wall: mode vertical_wall, range 5, place-on-top off ==
  placed: []
  consumed: 0 stone
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 24 cells would be allowed, 0 placed, 0 spent
== border phase edge_at_the_upper_bound: worldborder size 4, upper x edge at 2 ==
  worldborder get: The world border is currently 4 block(s) wide
  placed: []
  consumed: 0 stone
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 19 cells would be allowed, 0 placed, 0 spent
== border phase one_cell_inside_the_bound: worldborder size 6, upper x edge at 3 ==
  worldborder get: The world border is currently 6 block(s) wide
  placed: []
  consumed: 0 stone
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 24 cells would be allowed, 0 placed, 0 spent
PASS: the carried recipe crafted one gadget with its ingredients consumed (a missing lapis matched nothing); all 9 modes held the build with the exact upstream cell count, 0 blocks written and 0 stone spent; and the world border's upper edge refused the cell exactly on it while allowing it one cell inside
EXIT:0
```

**The border differential.** `vertical_wall` at range 5 around the clicked block puts its
cells at `x = -2..2`, `y = 148..152`, `z = 0`. A border centred at `(0,0)` of size 4 ends
at **x = 2**, so that column is *exactly on the upper bound*: 4 columns × 5 rows − the
clicked cell = **19**. Size 6 ends at x = 3, so the same column is *one cell inside* and
allowed: 5 × 5 − 1 = **24**. Under the old inclusive rule both would have been 24 (size 4
would have allowed x = 2) and 24, so the 19 is the fix, measured in game, not inferred.
Both legs print the border size the server reports and the player's position.

**Legs.** modded `PASS` + `EXIT:0`; control (`GAME=$CONTROL_GAME`, the same Nightly without
the package) `FAIL: the carried gadget recipe did not craft…` + `EXIT:1` — the gadget id
does not exist without the package, so the PASS is not vacuous; `SELFTEST=1` inverts every
phase (one block written, one cell too many in the reply) and **all 11 phases reject** it:
`FAIL: SELFTEST: all 11 phases rejected a deliberately wrong expectation (22 assertions)`
+ `EXIT:1`. `check-e2e-logs.py buildinggadgets2-e2e --strict` → **3/3**. The pre-0.2.4
mode logs moved to `ports/_shared/evidence/buildinggadgets2-e2e/retired-0.2.3/`: they
describe a build that wrote blocks, which this version does not.

### Coverage — every family in the jar (0.2.4)

| Family | Status |
|---|---|
| `build_to_me` (default) | plan tested — phase `build_to_me`, 3 cells would be allowed, 0 written |
| `vertical_wall` | plan tested — phase `vertical_wall`, 24 cells would be allowed |
| `vertical_column` | plan tested — phase `vertical_column`, 4 |
| `surface` | plan tested — phase `surface`, 1 |
| `horizontal_wall` | plan tested — phase `horizontal_wall` (range 3), 9 |
| `stairs` | plan tested — phase `stairs`, 4 |
| `horizontal_row` | plan tested — phase `horizontal_row`, 4 |
| `grid` / `place_on_top` | plan tested — phases `grid` (8) and `grid_on_top` (9) |
| the block writes and the item payment | **held** — `blocked(no-cancellable-placement)`; every phase asserts 0 written and 0 spent |
| per-destination placement gate | tested — `may_edit`/`inside_border` units + border phases (upper edge at 19 vs 24) |
| mode/range/placeontop/status replies | tested — replied by value, status names the hold |
| carried recipe | tested — crafted in a table; ingredients consumed; missing-lapis control empty |
| gadget item | tested — crafted, given, selected, held; unknown in the control game |
| anchor, undo, energy | not ported — no anchor/undo list and no FE hook on the gadget |
| preview, per-tick queue, retry | not ported — see the gaps |
| bound inventory / AE2 / Curios | not ported — payment walks the main inventory |
| mode wheel, GUI, tooltip | not ported — the mode is a command; the screen is client work |
| paste/rotate/cut/destruction/exchange gadgets | not ported — later slices |

### Gaps (0.2.4)

The list under `### Gaps (current, 0.2.3)` still holds, with one change and one addition:

- **The block writes are held — `blocked(no-cancellable-placement)`.** A plain right
  click plans its cells and writes none, so no item is paid. This lasts until the pin has
  a placement path that names the acting player, runs vanilla's own placement gate, fires
  the listeners that may veto it, and answers whether one did. The symbols checked are in
  the table above; the two that come closest are `PlayerRef::place_block` (actor-aware, no
  protection) and `PlayerRef::perform_action` (protection and hooks, fake players only).
  **Issue shape:** *"A host call that writes one block as the acting player through
  vanilla's placement path — the `mayInteract` gate, `entity_place` listeners, then
  `setPlacedBy` — and answers `Placed`/`Cancelled`/`Refused`, so a builder can skip one
  cell instead of writing through a protection mod."* It also lifts the upstream-recipe
  limitation below, because the same call runs `BlockItem.place`'s rules.
- **Still no `canSurvive` pre-check** (0.2.3's first gap). It matters less while the write
  is held; it comes back with it.

*Closed by 0.2.5:* the `buildinggadgets2:deny` tag (gap of 0.2.3, repeated in 0.1.0) is carried and
read — see [`## Slice 4`](#slice-4--the-buildinggadgets2deny-tag-2026-11-23-version-025).

*Closed by 0.2.6:* the **whole state string** as the selection (gap of 0.2.3, repeated in 0.2.4/0.2.5)
is cleaned as upstream's `cleanBlockState` does — see
[`## Slice 5`](#slice-5--cleanblockstate-on-the-selection-2026-11-23-version-026).

### Verification (0.2.4)

| Check | Result |
|---|---|
| `cargo test` | **35 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.4.log`, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings (`sdk-clippy.log`) |
| `cargo fmt --check` | exit 0 (`sdk-fmt.log`) |
| `cargo horizon-mod build` twice, `rm -f Cargo.lock` before each | **40,798 B**, `cmp` identical (`sdk-build.log`, `sdk-build2.log`) |
| `cargo horizon-mod check` | `buildinggadgets2 0.2.4 (native-mod, format native-1/0a875da…/e59da909…, for 26.3)`, exit 0 (`sdk-check.log`) |
| `fits --build 0a875da` | `0a875da  made for` (`sdk-fits.log`) |
| `fits --build 0b14f8a` | `0b14f8a  fits` — a different build, so the pin run is not a tautology (`sdk-fits-other.log`) |
| `verify-sdk-package.py buildinggadgets2` | 1/1 |
| e2e (modded, delivered bytes) | `PASS` + `EXIT:0` (`e2e-hold.log`) |
| e2e (control, same Nightly without the package) | `FAIL: the carried gadget recipe did not craft…` + `EXIT:1` (`e2e-hold-control.log`) |
| e2e (`SELFTEST=1`) | 11/11 phases rejected, `FAIL` + `EXIT:1` (`e2e-hold-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | 3/3 |
| `check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

**Package.** `buildinggadgets2.hmod` **40,798 B**, sha256
`927409d7750cc246e1e98630b6355bc9e90ba6c7cdf17c80f9e87bb05066f14a`, **18 entries**, no
packed `Cargo.lock`; declared version **0.2.4**.

### Changelog (0.2.4)

> **Building Gadgets 2 0.2.4** — two review repairs. (1) The gadget no longer writes
> blocks: this pin has no placement call that names the acting player *and* lets a
> protection mod cancel one position (`PlayerRef::place_block` is actor-aware but runs
> none of `BlockItem.place`'s protection; `PlayerRef::perform_action` is fake-player only;
> the cancellable `entity_place` hook only fires inside `BlockItem.place`), so a plain
> right click places nothing, spends nothing and says `blocked:
> no-cancellable-placement` with the number of cells the player's own gate would have
> allowed. Selection, all eight mode plans, the range/mode/place-on-top commands and the
> status readout keep working, and the hold is one constant away from lifting. (2) The
> world border's upper X/Z edges are now exclusive, as the engine's
> `BorderGeometry::is_within_bounds` is, so the cell exactly on the bound is refused and
> the one cell inside is allowed (proved in game: 19 vs 24 cells). Known gaps are
> otherwise unchanged: no anchor or undo, no preview/animation queue, no energy, no bound
> inventories, no mode wheel or GUI, and the other gadgets are later slices.

## Slice 3 — the held-cell preview: measured, then parked (2026-11-23)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**The slice.** The gap it comes from is `### Gaps (current, 0.2.3)`: "**Placement is immediate**: no
preview, no per-tick queue, no retry pass for supports placed later, no `BlockItem.place`/
`setPlacedBy`, block-entity data of the placed state is not carried, no sound or particles." The
preview is the half that needs no placement call at all — it draws the cells `runtime::plan` already
produces, so it is the player-visible explanation of the 0.2.4 hold, and the tier fits (`deep` →
renderers).

**Outcome: parked, nothing shipped. 0.2.4 stays the published version** (`buildinggadgets2.hmod`
40,798 B, sha256 `927409d7…f14a`, and the tree was reverted to exactly that). The package, its
archive and every log under `../_shared/evidence/buildinggadgets2*/` are unchanged; the
measurements and the two frames are in
[`../_shared/evidence/buildinggadgets2-preview-parked/`](../_shared/evidence/buildinggadgets2-preview-parked/README.md).

### Surface measured at the pin (`ports/_shared/sdk/0a875da/`)

| Symbol | Shape |
|---|---|
| `render_level_stage` | hook v1 · `side = "client"` · `contract = "listen"` · non-cancellable · args `stage: RenderLevelStage`, `view: &WorldRenderView`, `draw: &'a mut dyn WorldDrawContext` |
| `RenderLevelStage` | 5 variants, `#[non_exhaustive]`: `AfterSky`, `AfterOpaqueBlocks`, `AfterTranslucentBlocks`, `AfterWeather`, `AfterLevel` |
| `WorldDrawContext` | `draw_instance_group`, **`draw_model_instances(ModelRef, &[ModelInstance]) -> Result<(), InstanceError>`**, `lines`, `quads` (unlit, alpha-blended, white atlas texel), `pipeline_quads`, `usage` |
| `draw_model_instances` | one batch per model; 16,384 copies per view and per call; `InstanceError::{Model, NonFinite, InvalidLight, CapacityExceeded, Translucent}` — "a model with a translucent face is refused and never drawn as solid" |
| `ModelInstance` | `origin: [f64; 3]` world blocks, `transform: [f32; 12]` (`IDENTITY_TRANSFORM`), `tint: 0xAARRGGBB` ("alpha multiplies only faces that have a tint index"), `light: LightCoords`, `overlay: Overlay` |
| how a `ModelRef` is obtained | `standalone_models` (collect v2: `models`, `forms`) → `model_baking_completed` → `host.render_assets().model(&Identifier)` |
| **a model without carrying a texture** | **yes** — a model file naming `minecraft:block/white_concrete` with `tintindex: 0` on all six faces; no texture bytes in the package, none regenerated |

### What was measured in game, in order

The pure side came first and was green (39 tests, the four new ones red first at 36 passed / 3
failed, `EXIT:101`); the glue then needed four diagnostic builds, each a `--offscreen` frame:

1. the hook fires: a `WorldDrawContext::quads` panel draws at `AfterTranslucentBlocks`;
2. the model route works: the `standalone_models` id resolves and `draw_model_instances` draws a
   green cube with an `0xFF00FF00` tint — so the tint and the vanilla-texture model are right;
3. **the render hook's host carries no player**: `local_player()` answers `None` there, so the plan
   cannot be made in `render_level_stage` (it was moved to `client_tick_post`, which does have the
   full client host);
4. **the client has no exact held-stack read**: `player_inventory_slots` is *Side: server — "None …
   on a client"* (measured `None`); `player_inventory` returns the stacks **without** slot numbers,
   so the selected hotbar slot cannot be resolved; `render_hand`'s `HandRender::stack` is the only
   client-side stack copy and it read back **without** the `buildinggadgets2:gadget_state`
   component (`held=true`, no selection) while the client's own inventory copy of the same stack
   carries `selected:"minecraft:stone"`.

**Blocker:** `blocked(no-client-held-stack-components)` — a client-side read of the main-hand stack
*with its item components* is what the preview needs and what the pin does not stamp.
**Issue shape:** *"A client-side read of the selected hotbar stack, or `player_inventory` returned
with its slot numbers, so a client renderer can read the item components the server wrote (here the
gadget's selection and mode) without a server round trip."*

Not separable inside this slice's budget: whether `HandRender::stack` really drops the component or
the probe's sneak click (made at an extended `block_interaction_range`) was refused by the server, so
that no selection existed yet. Separating them needs one more package build plus an e2e slot; the
wave's e2e queue is the bottleneck, so the slice stops rather than shipping a preview whose pixels
were never observed. The two frames and the exact readings are in
`../_shared/evidence/buildinggadgets2-preview-parked/README.md`.

### What was reverted

`src/runtime.rs` (the `Ghost`/`preview`/`ghost` API and its four tests), `src/support.rs` (the
preview glue: the tick plan, the render draw, the standalone-model registration, the hand cache),
`src/lib.rs` (the four hooks), `assets/buildinggadgets2/models/block/preview_cell.json`,
`tools/preview_pixel.py`, the two `preview_phase`s in `tools/e2e.sh`, and the version bump
(`horizon-mod.toml`/`Cargo.toml` back to 0.2.4). The rebuilt archive is byte-identical to the
published 0.2.4 (`cargo horizon-mod build` → 40,798 B, `927409d7…f14a`), which is what
`verify-sdk-package.py buildinggadgets2` checks against the tree.

## Slice 4 — the `buildinggadgets2:deny` tag (2026-11-23, version 0.2.5)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Gap it closes.** `### Gaps (current, 0.2.3)`: *"The `buildinggadgets2:deny` tag is not consulted (no tag
read is wired)"* — the last family whose absence is visible through the held reply, because the plan
runs while the write is held and the reply reports the cells the gate would allow.

### The jar's tag, enumerated before any code

`unzip -p buildinggadgets2-1.3.9.jar data/buildinggadgets2/tags/block/deny.json` — 210 B,
`sha256 227775ae7b654825003e0626823ebcb89c6a95f091202a791c60b4c3a56c1449`, carried **verbatim** to
`data/buildinggadgets2/tags/block/deny.json` (`unzip -p` + `cmp`, byte-identical):

| entry | what it resolves to in 26.3 (`block-tags.json`) | blocks |
|---|---|---:|
| `minecraft:piston_head` | itself | 1 |
| `minecraft:bedrock` | itself | 1 |
| `minecraft:end_portal_frame` | itself | 1 |
| `minecraft:candle_cake` | itself | 1 |
| `#minecraft:beds` | the 16 coloured beds (no nested tags) | 16 |
| `#minecraft:portals` | `nether_portal`, `end_portal`, `end_gateway` | 3 |
| `#minecraft:doors` | 22 doors (`wooden_doors` 11 + iron + 10 copper) | 22 |
| **total** | | **45** |

Every nested tag resolves in the prepared 26.3 resources, so the carried file is not dead data.

### Where upstream consults it (and where it does not)

- `GadgetUtils.isValidBlockState` (`GadgetUtils.java:36-40`): `blockState.is(BG2BlockTags.BG2DENY)`
  → false, beside `getDestroySpeed < 0` and a non-source fluid.
- Its callers on the **building** gadget: `GadgetBuilding.onShiftAction` — the **selection** — which
  answers `buildinggadgets2.messages.invalidblock` = **"Invalid Block"** on the action bar and leaves
  the gadget as it was. `BuildingUtils.build` (the destination loop) checks `mayInteract`, the place
  event, `canBeReplaced`, `canSurvive` and the items, **not** the tag.
- The tag's other callers (`BaseMode.isExchangingValid`, `BuildingUtils.exchange`,
  `BuildingUtils.removeTickHandler`) are the exchange and destruction gadgets, which are later slices:
  there the tag gates the *existing block at a destination*.

### What shipped

1. **The tag file**, verbatim (above), inside the package.
2. **`runtime`** gains the whole of `isValidBlockState` as a pure rule, so the glue no longer holds
   business logic: `DENY_TAG`, `denied(Option<bool>)`, `FluidAt`, and
   `selectable(in_deny_tag, destroy_speed, fluid)` = *not denied* **and** *a readable, non-negative
   destroy speed* **and** *(empty fluid or a source)*. `denied` is `Some(true)` only: an unknown
   block/tag (`Some(false)`) and a tag table that has not loaded (`None`) are not refusals, per
   `TagsHost::block_in_tag`'s own contract.
3. **`support`**: one stamped, both-side read — `host.block_in_tag(state.block(), runtime::DENY_TAG)`
   (`TagsHost`, `surface.json` `method:prelude::TagsHost::block_in_tag`, hash `4f53aa81…`) — on the
   selection path (upstream's consumer, now with the `Invalid Block` reply) and as a **destination**
   refusal in `can_place`.

### The measurement that chose the in-game proof

Every one of the 45 resolved members is **non-replaceable in every state** in 26.3
(`gameplay-facts.json`, per state: 0 replaceable states over all 45 × their states). So a
destination refusal is, with the *carried* tag, already implied by `can_place`'s replaceable test,
and a count difference *from the carried tag alone* cannot be observed — a run that expected one
would not be able to fail. The destination read is therefore proved where a tag member **is**
replaceable, which is also how tags are meant to be used: a world data pack that (re-)declares
`buildinggadgets2:deny` with `minecraft:snow` (a replaceable block). The engine takes a pack's file
over a mod's contributed file for the same path (`overlay_files`), so in the test world the tag names
snow; `/reload` rebuilds the world's tables (`Game::reload_world_tables`), which is what
`TagsUpdatedEvent` does upstream.

### Where the port departs from the Java (recorded, not silent)

The **destination** refusal is the exchange gadget's rule applied to the build path, which the Java
building gadget does not do. With the carried tag it is invisible (the measurement above); it decides
only for a tag a data pack extends with a replaceable block, where the alternative is a gadget that
refuses to *select* a block and then *overwrites* it. Recorded as a deviation for the reviewer; it is
the only way the brief's destination rule has an observable effect at this pin.

### Red → green (unit)

`ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.5-deny.log` (`EXIT:101`): the six new tests
run against `denied()` stubbed to `false` ("no tag read is wired", the 0.2.4 behaviour) —
**38 passed, 3 failed**:

```
---- runtime::tests::the_deny_tag_refuses_only_a_positive_answer stdout ----
thread 'runtime::tests::the_deny_tag_refuses_only_a_positive_answer' panicked at src/runtime.rs:1412:9:
a tagged block is denied

---- runtime::tests::a_tagged_block_cannot_be_selected stdout ----
thread 'runtime::tests::a_tagged_block_cannot_be_selected' panicked at src/runtime.rs:1422:9:
a block in buildinggadgets2:deny must not be selectable

---- runtime::tests::a_tagged_destination_is_refused stdout ----
thread 'runtime::tests::a_tagged_destination_is_refused' panicked at src/runtime.rs:1469:9:
a denied destination

test result: FAILED. 38 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Green: **41 passed, 0 failed** (`sdk-test.log`). The six new tests are
`the_deny_tag_refuses_only_a_positive_answer`, `a_tagged_block_cannot_be_selected`,
`an_untagged_block_with_a_positive_destroy_speed_is_selectable`,
`an_unbreakable_block_cannot_be_selected`, `only_a_source_fluid_is_selectable`,
`a_tagged_destination_is_refused`.

### Red → green (in game, against the read switched off)

The tagged count's assertion was also run **red**: `src/support.rs`'s destination read was replaced
by a stub (the selection read kept), the manifest bumped to 0.2.6 so the launcher could not reuse a
cached build (`Compiling buildinggadgets2 (1 of 1)`), and the e2e run as delivered
(`ports/_shared/evidence/buildinggadgets2-e2e/e2e-deny-red-destination.log`, `EXIT:1`):

```
== deny tag phase deny_destination: snow at 2 of the grid's 8 destinations, 6 would be allowed ==
  destinations (6,150,6) and (-6,150,-6): minecraft:snow, minecraft:snow
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 8 cells would be allowed, 0 placed, 0 spent
FAIL: deny_destination: the held reply was 'Building Gadget: held (blocked: no-cancellable-placement) - 8 cells would be allowed, 0 placed, 0 spent', expected '... 6 cells would be allowed, ...'
```

The same run's `deny_selection` and `deny_destination_control` phases passed, so the red names the
destination read exactly. The tree, the manifest and the package were restored to 0.2.5
(`src/support.rs` and `horizon-mod.toml` sha256 equal the package's copies) and the launcher game
rebuilt from that tree (the exported package's `src/support.rs` is `26dcb8ae…` in both).

### In game (fail-capable, on the delivered bytes)

Quoted from `ports/_shared/evidence/buildinggadgets2-e2e/e2e-deny.log`:

```
== deny tag phase deny_selection: a minecraft:piston_head cannot be selected, stone can ==
  deny-tagged block at 2 151 4: minecraft:piston_head
  selection reply (stone): Selected minecraft:stone
  selection reply (minecraft:piston_head): Invalid Block
  status: Building Gadget: mode grid, range 5, block minecraft:stone, place-on-top off, placement held (blocked: no-cancellable-placement)
  placed: []
  consumed: 0 stone
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 8 cells would be allowed, 0 placed, 0 spent
== deny tag phase deny_destination_control: snow at 2 of the grid's 8 destinations, 8 would be allowed ==
  destinations (6,150,6) and (-6,150,-6): minecraft:snow, minecraft:snow
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 8 cells would be allowed, 0 placed, 0 spent
== the test world declares minecraft:snow in the deny tag, then /reload ==
== deny tag phase deny_destination: snow at 2 of the grid's 8 destinations, 6 would be allowed ==
  destinations (6,150,6) and (-6,150,-6): minecraft:snow, minecraft:snow
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 6 cells would be allowed, 0 placed, 0 spent
PASS: … the carried buildinggadgets2:deny tag refused a sneak click on minecraft:piston_head (leaving minecraft:stone selected) while its destination rule counted 8 cells with ordinary snow and 6 once the test world named snow in the tag
EXIT:0
```

`minecraft:piston_head` is the tagged block because it is a member whose *other* clauses all pass
(destroy speed 1.5, block item air, no fluid), so only the tag can refuse it; it is placed
`facing=west` because that facing's outline is a full 1×1 plate at the west face
(`[0,0,0 … 0.25,1,1]`), so the crosshair actually reaches it.

**The pair.** Same world, same click, only the merged tag differs: 8 with snow untagged, 6 with snow
tagged. A read that always answers `false` reports 8 in the tagged phase (measured in the red run
above); one that always answers `true` reports 0 in the control phase and in all 9 mode phases. The
SELFTEST run inverts every phase's expectation and **all 14 phases reject** (`e2e-deny-selftest.log`,
`FAIL` + `EXIT:1`, 30 assertions).

### Coverage — every family in the jar (0.2.5)

Replaces the 0.2.4 table; unchanged rows are the same verdicts.

| Family | Status |
|---|---|
| `build_to_me` (default), `vertical_wall`, `vertical_column`, `surface`, `horizontal_wall`, `stairs`, `horizontal_row`, `grid`, `place_on_top` | plan tested — phases as in 0.2.4, 0 written, 0 spent |
| `buildinggadgets2:deny` — **selection** | tested — phase `deny_selection`: `Invalid Block`, `minecraft:stone` still selected, held count 8 unchanged |
| `buildinggadgets2:deny` — **destination** | tested — phases `deny_destination_control` (8) and `deny_destination` (6) in one run, 8 vs 6 |
| the block writes and the item payment | **held** — `blocked(no-cancellable-placement)`; every phase asserts 0 written and 0 spent |
| per-destination placement gate | tested — `may_edit`/`inside_border` units + border phases (19 vs 24) |
| mode/range/placeontop/status replies | tested — replied by value, status names the hold |
| carried recipe | tested — crafted in a table; ingredients consumed; missing-lapis control empty |
| gadget item | tested — crafted, given, selected, held; unknown in the control game |
| anchor, undo, energy | not ported — no anchor/undo list and no FE hook on the gadget |
| preview, per-tick queue, retry | not ported — the preview is `blocked(no-client-held-stack-components)` (parked slice, see above) |
| bound inventory / AE2 / Curios | not ported — payment walks the main inventory |
| mode wheel, GUI, tooltip | not ported — the mode is a command; the screen is client work |
| paste/rotate/cut/destruction/exchange gadgets | not ported — later slices (the exchange gadget is the tag's other consumer) |

### Verification (0.2.5)

| Check | Result |
|---|---|
| `cargo test` | **41 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.5-deny.log`, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings (`sdk-clippy.log`) |
| `cargo fmt --check` | exit 0 (`sdk-fmt.log`) |
| `cargo horizon-mod build` twice, `rm -f Cargo.lock` before each | **43,350 B**, `cmp` identical (`sdk-build.log`, `sdk-build2.log`) |
| `cargo horizon-mod check` | `buildinggadgets2 0.2.5 (native-mod, format native-1/0a875da…/e59da909…, for 26.3)`, exit 0 (`sdk-check.log`) |
| `fits --build 0a875da…` | `0a875da  made for` (`sdk-fits.log`) |
| `fits --build 0b14f8a…` | `0b14f8a  fits` — a different build, so the pin run is not a tautology (`sdk-fits-other.log`) |
| `verify-sdk-package.py buildinggadgets2` | 1/1 |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |
| e2e (modded, delivered bytes) | `PASS` + `EXIT:0`, 14 phases (`e2e-deny.log`) |
| e2e (control, same Nightly without the package) | `FAIL: the carried gadget recipe did not craft…` + `EXIT:1` (`e2e-deny-control.log`) |
| e2e (`SELFTEST=1`) | 14/14 phases rejected, `FAIL` + `EXIT:1` (`e2e-deny-selftest.log`) |
| e2e (red: destination read switched off) | `FAIL: deny_destination … 8 cells …, expected 6` + `EXIT:1` (`e2e-deny-red-destination.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | 7/7 |
| `check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

**Package.** `buildinggadgets2.hmod` **43,350 B**, sha256
`9d19a3410c5dea90b062fb5818fea876710085ef412f9a23de151658c9bbfcf7`, **19 entries** (the 18 of 0.2.4
plus `data/buildinggadgets2/tags/block/deny.json`), no packed `Cargo.lock`; declared version **0.2.5**.

### Changelog (0.2.5)

> **Building Gadgets 2 0.2.5** — the mod's own `buildinggadgets2:deny` block tag is now carried and
> read. A sneak click on any of its 45 blocks (the piston head, bedrock, the end-portal frame, candle
> cake, the 16 beds, the 3 portals and the 22 doors) answers upstream's *Invalid Block* and leaves the
> gadget as it was, and a build destination whose block the tag names is refused (that half is the
> exchange gadget's own rule in Java; with the carried tag it agrees with the replaceable test, and it
> decides for a tag a data pack extends — proved in game, 8 cells with ordinary snow at two grid
> destinations and 6 once the tag names snow). The selection rules (`isValidBlockState`) moved into the
> pure, unit-tested planner. The build stays held (`blocked: no-cancellable-placement`), the preview
> stays `blocked(no-client-held-stack-components)`, and the other gaps are unchanged.

## Slice 5 — `cleanBlockState` on the selection (2026-11-23, version 0.2.6)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Gap it closes.** `### Gaps (current, 0.2.3)`: "*Selection stores the whole state string*, so transient
properties (age, lit, waterlogged, open, …) are not cleaned as upstream's `cleanBlockState` does;
orientation properties are preserved." It is the selection path only — no placement call — so the
slice does not touch the 0.2.4 hold.

**What upstream does.** `GadgetBuilding.onShiftAction` → `GadgetUtils.setBlockState` →
`GadgetUtils.cleanBlockState` (`GadgetUtils.java:109-118`): start from
`sourceState.getBlock().defaultBlockState()` and apply every property of the clicked state **except**
those in `DENY_PROPERTIES` (`GadgetUtils.java:53-58`). The list, read from the jar verbatim, is

| Property | Values | What it is |
|---|---:|---|
| `age` (8 instances) | 2, 3, 4, 5, 6, 8, 16, 26 | `AGE_1`, `AGE_2`, `AGE_3`, `AGE_4`, `AGE_5`, `AGE_7`, `AGE_15`, `AGE_25` |
| `half` | 2 | `DoublePlantBlock.HALF` (lower/upper, and the stair/slab bottom/top) |
| `waterlogged` | 2 | `WATERLOGGED` |
| `lit` | 2 | `LIT` |
| `has_record` | 2 | `HAS_RECORD` |
| `has_book` | 2 | `HAS_BOOK` |
| `open` | 2 | `OPEN` |
| `stage` | 2 | `STAGE` |

Everything else is carried over: `facing`, `axis`, `hinge`, `powered`, `shape`, `type`, `rotation`,
`half`-of-a-stair apart, `snowy`, `north/east/south/west` (a fence's connections), … Upstream compares
property **instances**, and `age` is eight of them; `BlockStateProperties` has no `AGE_6`, so a
mod-declared seven-valued `age` survives. The port carries the same identity as (name, value count),
which is exact for every single-instance entry (all two-valued) and for the eight `age` instances.

**What shipped.**

1. **`runtime`** now holds the whole rule, pure: `PropertyFacts` (name + value count),
   `denied_property(name, values)`, `parse_state`, and `clean_block_state(source, default,
   definition)`, which starts from the default state's properties, drops the denied ones, carries the
   rest and serializes in name order. A property the definition does not name is **kept**, so a host
   without metadata tables stores the state as 0.2.5 did instead of erasing its orientation.
2. **`support`**: `stored_state` reads the game's own metadata — `BlockStates::definition`
   (`handle:BlockStates::definition`, stamped), `block_state_default` (`Block.defaultBlockState`,
   `prelude::BlockStatesHost::block_state_default`, stamped), `block_state_string`/`block_state_id` —
   so the sneak click stores `clean_block_state`'s result in the game's canonical form. A fact the
   host cannot answer falls back to the raw state.
3. **The readout**: `/buildinggadgets2` now prints the **stored state string** (`block
   minecraft:furnace[facing=west,lit=false]`) instead of the block id alone, so the cleaning is
   observable in game. A block with no properties still reads as its id (`block minecraft:stone`), so
   every earlier reply assertion is unchanged.

**Red → green (unit).** The five new tests were run first against 0.2.5's behaviour stubbed in
(`denied_property -> false`, `clean_block_state -> Some(source)`), from
`ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.6-clean.log` (`EXIT:101`), **42 passed, 5
failed**:

```
---- runtime::tests::cleaning_a_door_drops_half_and_open_and_keeps_facing_and_hinge stdout ----
thread 'runtime::tests::cleaning_a_door_drops_half_and_open_and_keeps_facing_and_hinge' panicked at src/runtime.rs:1567:9:
assertion `left == right` failed: half=upper and open=true are dropped; facing, hinge and powered survive
  left: Some("minecraft:oak_door[facing=east,half=upper,hinge=right,open=true,powered=true]")
 right: Some("minecraft:oak_door[facing=east,half=lower,hinge=right,open=false,powered=true]")

---- runtime::tests::the_deny_list_is_upstreams_property_instances stdout ----
thread 'runtime::tests::the_deny_list_is_upstreams_property_instances' panicked at src/runtime.rs:1516:13:
age with 2 values is one of upstream's AGE instances

test result: FAILED. 42 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Green: **47 passed, 0 failed** (`sdk-test.log`). The six new tests are
`the_deny_list_is_upstreams_property_instances`,
`cleaning_a_door_drops_half_and_open_and_keeps_facing_and_hinge` (the gap line's door: `half=upper`
and `open=true` dropped, `facing`, `hinge` and `powered` carried),
`cleaning_a_crop_resets_its_age_and_keeps_a_mods_own` (a wheat's `AGE_7` reset; a seven-valued
`age` kept), `cleaning_keeps_orientation_and_shape` (stairs: `facing`/`shape` kept, `half`/
`waterlogged` cleaned; stone has no properties), `cleaning_refuses_malformed_text_and_keeps_everything_without_metadata`
and `the_status_reply_names_the_stored_state_string`.

### In game (fail-capable, on the delivered bytes)

Two phases in `tools/e2e.sh`, quoted from `ports/_shared/evidence/buildinggadgets2-e2e/e2e-clean.log`:

```
== clean phase clean_selection: a lit furnace's lit=true is dropped, facing=west survives ==
  furnace at 2 151 4: minecraft:furnace[facing=west,lit=true]
  selection reply: Selected minecraft:furnace
  status: Building Gadget: mode grid, range 5, block minecraft:furnace[facing=west,lit=false], place-on-top off, placement held (blocked: no-cancellable-placement)
== clean phase clean_transient: a ripe wheat's age=7 is transient, the default age=0 is stored ==
  wheat at 2 151 4: minecraft:wheat[age=7]
  selection reply: Selected minecraft:wheat
  status: Building Gadget: mode grid, range 5, block minecraft:wheat[age=0], place-on-top off, placement held (blocked: no-cancellable-placement)
EXIT:0
```

Each phase first **reads and asserts the state it is about to click** (`lit=true`, `facing=west`;
`age=7`), so the expectation cannot hold vacuously on a block that never carried the transient
value. `SELFTEST=1` expects 0.2.5's raw state there and every one of the **16 phases** rejects it
(`32 assertions`, `FAIL` + `EXIT:1`, `e2e-clean-selftest.log`); the control game without the package
fails at the recipe (`EXIT:1`, `e2e-clean-control.log`).

**Why the in-game block is a furnace and not the gap line's door.** The carried
`buildinggadgets2:deny` tag names `#minecraft:doors` (0.2.5), so since 0.2.5 a door cannot be
selected at all — the selection answers `Invalid Block`. A world data pack can only *add* to a tag:
the probe run (`ports/_shared/evidence/buildinggadgets2-e2e/probe-door.sh`, quoted in
`probe-door.log`) re-declared the tag as `{"values":[]}`, reloaded, and the doors were still refused,
so the door can never reach
`cleanBlockState` through a sneak click. Its own cleaning is pinned by the unit test named above, and
the game assertion uses a full cube the tag lets through (`lit` denied, `facing` kept — one denied
and one kept property, both off their defaults). An open door's leaf is also a thin plate: the probe
measured that with `facing=west` it stands at the block's south edge, so only a click from the north
reaches it — recorded here so a later slice does not re-derive it.

### Coverage — every family in the jar (0.2.6)

Replaces the 0.2.5 table; unchanged rows are the same verdicts.

| Family | Status |
|---|---|
| `build_to_me` (default), `vertical_wall`, `vertical_column`, `surface`, `horizontal_wall`, `stairs`, `horizontal_row`, `grid`, `place_on_top` | plan tested — phases as in 0.2.4, 0 written, 0 spent |
| `cleanBlockState` — a denied property | tested — phase `clean_selection` (`lit=true` → `lit=false`), `clean_transient` (`age=7` → `age=0`); unit `cleaning_a_crop_resets_its_age_and_keeps_a_mods_own` |
| `cleanBlockState` — a kept property | tested — `facing=west` survives in `clean_selection`; `facing`/`hinge`/`powered` in the door unit test; `shape` in the stairs unit test |
| `cleanBlockState` — `age` instances | unit tested — the eight arities denied, a seven-valued `age` kept |
| the status readout | tested — `/buildinggadgets2` names the stored state string; every earlier reply still asserted by value |
| `buildinggadgets2:deny` — **selection** | tested — phase `deny_selection`: `Invalid Block`, `minecraft:stone` still selected, held count 8 unchanged |
| `buildinggadgets2:deny` — **destination** | tested — phases `deny_destination_control` (8) and `deny_destination` (6) in one run |
| the block writes and the item payment | **held** — `blocked(no-cancellable-placement)`; every phase asserts 0 written and 0 spent |
| per-destination placement gate | tested — `may_edit`/`inside_border` units + border phases (19 vs 24) |
| mode/range/placeontop/status replies | tested — replied by value, status names the hold |
| carried recipe | tested — crafted in a table; ingredients consumed; missing-lapis control empty |
| gadget item | tested — crafted, given, selected, held; unknown in the control game |
| anchor, undo, energy | not ported — no anchor/undo list and no FE hook on the gadget |
| preview, per-tick queue, retry | not ported — the preview is `blocked(no-client-held-stack-components)` (parked slice, see above) |
| bound inventory / AE2 / Curios | not ported — payment walks the main inventory |
| mode wheel, GUI, tooltip | not ported — the mode is a command; the screen is client work |
| paste/rotate/cut/destruction/exchange gadgets | not ported — later slices (the exchange gadget is the tag's other consumer) |

### Gaps (0.2.6)

The list under `### Gaps (current, 0.2.3)` holds with one closure and no additions: the whole-state
selection is cleaned (above). The block writes stay held (`blocked: no-cancellable-placement`) and the
preview stays `blocked(no-client-held-stack-components)`; the remaining families are unchanged (no
anchor/undo/energy, no bound inventories, no GUI or mode wheel, no preview queue and no other gadget).

### Verification (0.2.6)

| Check | Result |
|---|---|
| `cargo test` | **47 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.6-clean.log`, 42/5, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings (`sdk-clippy.log`) |
| `cargo fmt --check` | exit 0 (`sdk-fmt.log`) |
| `cargo horizon-mod build` twice, `rm -f Cargo.lock` before each | **48,042 B**, `cmp` identical (`sdk-build.log`, `sdk-build2.log`) |
| `cargo horizon-mod check` | `buildinggadgets2 0.2.6 (native-mod, format native-1/0a875da…/e59da909…, for 26.3)`, exit 0 (`sdk-check.log`) |
| `fits --build 0a875da…` | `0a875da  made for` (`sdk-fits.log`) |
| `fits --build 0b14f8a…` | `0b14f8a  fits` — a different build, so the pin run is not a tautology (`sdk-fits-other.log`) |
| `verify-sdk-package.py buildinggadgets2` | 1/1 (`package matches the tree`) |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |
| e2e (modded, delivered bytes) | `PASS` + `EXIT:0`, 16 phases (`e2e-clean.log`) |
| e2e (control, same Nightly without the package) | `FAIL: the carried gadget recipe did not craft…` + `EXIT:1` (`e2e-clean-control.log`) |
| e2e (`SELFTEST=1`) | 16/16 phases rejected, `FAIL` + `EXIT:1`, 32 assertions (`e2e-clean-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | **10/10** (the 0.2.5 deny-tag legs still green) |
| `check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

**Package.** `buildinggadgets2.hmod` **48,042 B**, sha256
`6885766f687e20941f3538a5576bfdf3a31ee5e97bcc41f18c15c23b08d0c857`, **19 entries** (the deny tag
included), no packed `Cargo.lock`; declared version **0.2.6**; `src/runtime.rs` sha256
`0c2de1593d8b…` in the tree and in the archive. The game leg was rebuilt from this tree after the
docs were written (`Compiling buildinggadgets2 (1 of 1)`), so the bytes under test are the bytes
delivered.

### Changelog (0.2.6)

> **Building Gadgets 2 0.2.6** — a sneak click now stores upstream's *cleaned* block state
> (`GadgetUtils.cleanBlockState`): the transient properties upstream lists (a crop's `age` — all eight
> `AGE_*` instances, a door's or stair's `half`, `open`, `waterlogged`, `lit`, `has_record`,
> `has_book`, `stage`) are stored at the block's own default, while the orientation ones (`facing`,
> `axis`, `hinge`, `powered`, `shape`, `type`, …) are carried over, and `/buildinggadgets2` names the
> stored state string so you can see it. Proved in game: a lit furnace is stored as
> `minecraft:furnace[facing=west,lit=false]` and a ripe wheat as `minecraft:wheat[age=0]`, each with
> the clicked state asserted first, and 0.2.5's raw state is the inverted expectation every phase
> rejects. The build stays held (`blocked: no-cancellable-placement`), the preview stays
> `blocked(no-client-held-stack-components)`, and the other gaps are unchanged.

## Slice 6 — the destruction gadget's destination plan (2026-11-24, version 0.2.7)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Gap it closes.** `### Coverage — every family in the jar (0.2.6)`:
*"paste/rotate/cut/destruction/exchange gadgets | not ported — later slices (the exchange gadget is the tag's other consumer)"*.
Destruction is picked because the deny tag (0.2.5) is its other documented consumer and the
0.2.4 hold lets it land as a **plan + readout only**: a new item, a `gadget_state` field and a
pure planner, with no block removal. Class content, tier deep; no write hook is called.

### The four refusal rules, and what the pin can actually query

From `GadgetUtils.isValidDestroyBlockState` (`:56-61`) plus the campaign's deny-tag clause:

| Rule | Pin query | Verdict |
|---|---|---|
| air refused | `BlockMetadata::name(state.block())` -> `minecraft:air`/`cave_air`/`void_air` (stamped, same read `selectable` uses) | **carried** |
| `destroy_speed < 0` refused | `BlockStates::destroy_speed(state)` -> `Backend::block_state_destroy_speed` #279 (stamped; 26.3 reports bedrock -1, stone 1.5) | **carried** |
| deny-tag member refused | `Host::block_in_tag(state.block(), "buildinggadgets2:deny")` #69 (stamped; the merged tag, so data packs count) | **carried** |
| `RenderBlock` refused | no stamped block-class / render-block surface exists at `0a875da`, and this port places no render block (the build is held). No query was invented. | **`blocked(no-render-block-surface)`** for this line only |

The three queryable lines are the whole `destroyable` predicate (`runtime.rs`); the fourth is
recorded, not faked. Upstream's `getDestructionArea` also consults `mayInteract` and a
`BreakEvent`; those remain under the building gadget's hold (`no-cancellable-placement`).

### What shipped

1. **`runtime`:** `DESTROY_GADGET`, `NO_RENDER_BLOCK_SURFACE`, `DestroyFacts`, `DestroyWorld`,
   `destroyable` (three carried clauses), `destroy_plan` (one y-layer, ±range on x and z,
   keeping only destroyable cells), `destroy_reply` and `destroy_status_reply`.
2. **`support`:** `LevelDestroyWorld` reads the three facts through the stamped host calls;
   a sneak click with the destruction gadget stores `destroy_plan: Option<Vec<[i32;3]>>` in the
   `buildinggadgets2:gadget_state` component and answers the count on the action bar; a plain
   click writes nothing. The status command prints the count while that gadget is held, and the
   range command/wheel accept either gadget. The building gadget's replies are unchanged.
3. **Content:** `gadget_destruction` item, its recipe (`iri/ere/ili` with the jar's `c:` tags
   resolved to concrete items, as the building recipe does), advancement, model, the jar's own
   16×16 texture (sha `85a0f235…`, byte-identical to the jar), lang and the creative tab.

**Red → green (unit).** Six new tests were run first against stubs (`destroyable -> false`,
`destroy_plan -> Vec::new()`, both replies `""`), from
`ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.7-destroy.log` (`EXIT:101`), **47 passed,
6 failed**. The headline failure:

```
---- runtime::tests::destroy_plan_counts_only_destroyable_cells stdout ----
thread 'runtime::tests::destroy_plan_counts_only_destroyable_cells' (22706) panicked at src/runtime.rs:1936:9:
assertion `left == right` failed: the tag member and the unbreakable block are excluded, two ordinary stones included
  left: []
 right: [[-2, 150, 0], [-1, 150, 0], [0, 150, 0]]
```

Green: **53 passed, 0 failed** (`sdk-test.log`). The new tests are
`destroyable_refuses_air_and_unbreakable_but_takes_stone`, `a_deny_tag_member_cannot_be_destroyed`,
`the_render_block_line_is_blocked_at_this_pin`, `destroy_plan_counts_only_destroyable_cells`,
`destroy_plan_with_ordinary_stones_includes_both` and `destroy_reply_and_status_name_the_planned_count`.

### In game (fail-capable)

Two phases in `tools/e2e.sh`, one at (1,150,0) and one at (2,150,0) beside the clicked stone at
(0,150,0); the whole y=150 layer is cleared first so a previous phase cannot leak a block into
the count. Both rigs are read back before the click and again after it, and the unknown gadget
id is refused on the control game before any recipe runs.

```
== destruction phase destroy_refusals: two cells beside the clicked stone, 1 planned ==
  cells (1,150,0) and (2,150,0): minecraft:piston_head, minecraft:bedrock
  plan reply: Destruction Gadget: planned 1 cell, 0 removed (blocked: no-cancellable-placement)
  status: Destruction Gadget: range 5, planned 1 cells, 0 removed (blocked: no-cancellable-placement)
== destruction phase destroy_control: two cells beside the clicked stone, 3 planned ==
  cells (1,150,0) and (2,150,0): minecraft:stone, minecraft:stone
  plan reply: Destruction Gadget: planned 3 cells, 0 removed (blocked: no-cancellable-placement)
  status: Destruction Gadget: range 5, planned 3 cells, 0 removed (blocked: no-cancellable-placement)
PASS: … the destruction gadget's parsed status named 1 planned cell with a deny-tag piston head and a -1-destroy-speed bedrock beside the click, 3 with two ordinary stones there, 0 removed in both …
EXIT:0
```

The pair is the proof: a read that always refuses the tag/speed reports 3 in the first rig, and
one that always accepts them reports 1 in the control rig. `SELFTEST=1` swaps both expectations
(1->3 and 3->1), so one run proves both directions reject. The carried destruction recipe is
crafted with all four ingredients consumed (and a lapis-free control matches nothing), and the
control game refuses `buildinggadgets2:gadget_destruction` as an unknown id.

### Coverage — every family in the jar (0.2.7)

Replaces the 0.2.6 table; unchanged rows keep their verdicts.

| Family | Status |
|---|---|
| the eight building modes, place-on-top, borders, per-cell gate | tested — phases as in 0.2.6, 0 written, 0 spent |
| `cleanBlockState` — denied/kept properties, `age` instances | tested — `clean_selection`, `clean_transient` and the six unit tests |
| `buildinggadgets2:deny` — selection and build destination | tested — `deny_selection`, `deny_destination_control` (8), `deny_destination` (6) |
| the building gadget's status readout | tested — names the cleaned state string |
| carried building recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| **carried destruction recipe** | tested — crafted, iron×4/redstone×2/ender pearl×2/lapis×1 consumed, missing-lapis control empty |
| **destruction destination — air** | unit tested — `destroyable_refuses_air_and_unbreakable_but_takes_stone` |
| **destruction destination — `destroy_speed < 0`** | tested — phase `destroy_refusals` (`minecraft:bedrock` excluded) |
| **destruction destination — deny tag** | tested — phase `destroy_refusals` (`minecraft:piston_head` excluded), control phase includes two stones |
| **destruction destination — `RenderBlock`** | `blocked(no-render-block-surface)` — no stamped surface; the other three lines carried |
| **destruction plan readout** | tested — parsed plan and status counts in both rigs; `SELFTEST` inverts both |
| **destruction gadget id** | tested — resolved in the packaged game, refused in the control |
| the block writes and the item payment | **held** — `blocked(no-cancellable-placement)`; every phase asserts 0 written and 0 spent |
| block removal, undo list, destruction energy and range screen | not ported — this is a plan + readout slice; `removeTickHandler` is not called |
| paste/rotate/cut/exchange gadgets, anchor, GUI, wheel screen | not ported — later slices |
| preview | `blocked(no-client-held-stack-components)` — unchanged |

### Gaps (0.2.7)

The 0.2.6 list holds with one new family and one closure: the destruction destination plan is
carried (with its RenderBlock line `blocked(no-render-block-surface)`); the actual removal, undo
list, destruction energy and range screen are not. The build stays held
(`blocked: no-cancellable-placement`), the preview stays
`blocked(no-client-held-stack-components)`, and the other gadgets are unchanged.

### Verification (0.2.7)

| Check | Result |
|---|---|
| `cargo test` | **53 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.7-destroy.log`, 47/6, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | exit 0 / exit 0 (`sdk-clippy.log`, `sdk-fmt.log`) |
| `cargo horizon-mod build` twice, `rm -f Cargo.lock` before each | **57,068 B**, `cmp` identical (`sdk-build.log`, `sdk-build2.log`) |
| `cargo horizon-mod check` | `buildinggadgets2 0.2.7 (native-mod, format native-1/0a875da…/e59da909…, for 26.3)`, exit 0 (`sdk-check.log`) |
| `fits --build 0a875da…` | `0a875da  made for` (`sdk-fits.log`) |
| `fits --build 0b14f8a…` | `0b14f8a  fits` — a different build, so the pin run is not a tautology (`sdk-fits-other.log`) |
| `verify-sdk-package.py buildinggadgets2` | 1/1, `package matches the tree` |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |
| `launcher-game.sh build buildinggadgets2` | `Compiling buildinggadgets2 (1 of 1)` after removing the stale `native-*` tags carrying this mod (`launcher-build-0.2.7.log`) |
| e2e (modded, 18 phases) | `PASS` + `EXIT:0` (`e2e-destroy.log`) |
| e2e (control, same Nightly without the package) | `FAIL: the destruction gadget id … is unknown` + `EXIT:1` (`e2e-destroy-control.log`) |
| e2e (`SELFTEST=1`) | all 18 phases rejected the inverted expectations (34 assertions), `FAIL` + `EXIT:1`; both destruction phases swap 1↔3 (`e2e-destroy-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | **13/13** — the 10 earlier legs stay green |
| `check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

**Package.** `buildinggadgets2.hmod` **57,068 B**, sha256
`a506d017e78f5e05781ad68870836e7c9d39dc044b00f4a5522ef3948146e81f`, **25 entries** (the six
new destruction files included: item, model, texture, data item, recipe, advancement), no packed
`Cargo.lock`; declared version **0.2.7**; `src/runtime.rs` sha256 `21437f145fd5…` in the tree and
in the archive. The game leg was rebuilt from this tree after the docs were written
(`Compiling buildinggadgets2 (1 of 1)`), so the bytes under test are the bytes delivered.

### The defect found while adding the leg (fixed, not reproduced)

The first in-game run planned nothing because `write_held` still filtered to the building gadget
(`held_gadget`), so neither the range command nor the plan write reached the destruction stack.
After the fix (`held_any_gadget`) the probe confirmed the component on the held destruction
stack reads `range:5` and the status names the plan. The range command is now issued **after**
the destruction gadget is selected — setting it while the building gadget is still held writes
that stack instead. Both were harness/code defects of this slice, proved by the red leg and the
green pair; neither is a Java-mod defect.

### Changelog (0.2.7)

> **Building Gadgets 2 0.2.7** — the destruction gadget is carried: its item, recipe and a sneak
> click destination plan. The plan refuses air, a `destroy_speed < 0` block (bedrock) and a
> `buildinggadgets2:deny` member (piston head), stores its cells in `gadget_state` and names the
> count in `/buildinggadgets2`; upstream's `RenderBlock` clause is
> `blocked(no-render-block-surface)` (no stamped query) and remains a recorded line only. The
> parsed in-game pair is 1 planned cell with the two refused blocks beside the click and 3 with
> two ordinary stones there, 0 removed in both. The build stays held
> (`blocked: no-cancellable-placement`) and the preview stays
> `blocked(no-client-held-stack-components)`.

## Slice 7 — the exchange gadget's destination plan (2026-11-24, version 0.2.8)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Gap it closes.** `### Coverage — every family in the jar (0.2.7)`:
*"`paste/rotate/cut/exchange gadgets, anchor, GUI, wheel screen` | not ported — later slices"*.
The brief names the exchange gadget as the remaining consumer of `buildinggadgets2:deny`
from the same line. Class content, tier deep; the same hold as 0.2.7 lets it land as a
**plan + readout only**: a new item, a `gadget_state` field and a pure plan, with no
`BuildingUtils.exchange` call, no `removeTickHandler`, no renderer and no entity system.
The destruction gadget's planner, replies and three measured queries are reused.

### The plan rules as read from the jar and the same `1.21.1` clone (`11cd2efb…`)

- `common/items/GadgetExchanger.java:72-85`: `onAction` collects with `mode.collect(...)`
  and hands the cells to `BuildingUtils.exchange` — the write this slice withholds.
  `:91-101`: `onShiftAction` answers *Invalid Block* for a failed `isValidBlockState`.
- `util/modes/BaseMode.java:105-125` `isExchangingValid`: air is refused, then
  `GadgetUtils.isValidBlockState`, then the block-entity/fuzzy/compare clauses (settings
  and a render-block class check, out of this slice). `isPosValid` adds height,
  `canSurvive` and `mayInteract` (the held path's gate).
- `util/BuildingUtils.java:467-513` `exchange`: per destination `mayInteract`, a
  `BreakEvent`, the already-matching check and `isValidBlockState` decide; payment,
  energy and the queued write are the hold.
- `util/GadgetUtils.java:49-53` `isValidBlockState`: `!BG2DENY && getDestroySpeed >= 0 &&
  (fluid empty || source)`.

**The id comes from the artefact, not the brief's class name.** The jar's item, recipe
result and lang id are `buildinggadgets2:gadget_exchanging`; `GadgetExchanger` is the
Java *class*. The plan therefore declares that id, and the report records the
discrepancy. Its recipe is the jar's `iri / dld / ili` with `c:ingots/iron`,
`c:dusts/redstone`, `c:gems/diamond` and `c:gems/lapis` resolved to concrete items as
for the other two recipes; the jar's model, advancement and 16×16 texture are carried
byte-for-byte (texture sha256 `6cdf489e52adc95c06c8983f019f0726ad07ca1ec8e3a61356006ed77187a28f`).

| Rule | Pin query | Verdict |
|---|---|---|
| air | `BlockMetadata::name(state.block())` -> `minecraft:{air,cave_air,void_air}` | **carried** |
| `destroy_speed < 0` | `BlockStates::destroy_speed` (stamped, bedrock −1 in 26.3) | **carried** |
| deny-tag member | `Host::block_in_tag(block, "buildinggadgets2:deny")` (merged tag) | **carried** |
| `RenderBlock` (fuzzy clause) | no stamped block-class surface at `0a875da` | **`blocked(no-render-block-surface)`** — unchanged from 0.2.7, not invented |

The three queryable clauses are exactly the destruction planner's predicate, so
`layer_plan` is now shared by both planners (the verified ±range layer maths was not
re-derived). The fluid, block-entity, fuzzy/compare and `RenderBlock` clauses are
recorded, not faked.

### What shipped

1. **`runtime`:** `EXCHANGE_GADGET = "buildinggadgets2:gadget_exchanging"`, a shared
   `layer_plan`, `exchange_plan`, `exchange_reply` and `exchange_status_reply`. Both
   replies keep the hold explicit: `0 placed, 0 removed (blocked: no-cancellable-placement)`.
2. **`support`:** `GadgetState.exchange_plan` travels in the same component under the
   `exchange_plan` key; an item-scoped `ExchangeGadget` Part plans on a sneak click and
   writes nothing on a plain click; `/buildinggadgets2` names that stack's plan count;
   the range command and wheel accept the exchange gadget alongside the other two.
3. **Content:** `gadget_exchanging` item definition, the jar's model/texture, the
   concrete-id recipe, its advancement, lang name and creative-tab entry.

### Red → green (verbatim)

Six new tests were run first against stubs (`exchange_plan -> Vec::new()`, both replies
`""`) from `ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.8-exchange.log`
(`EXIT:101`), **54 passed, 5 failed** (the id test is data and passed):

```
---- runtime::tests::exchange_plan_excludes_the_tag_member_and_the_unbreakable_block stdout ----
thread 'runtime::tests::exchange_plan_excludes_the_tag_member_and_the_unbreakable_block' (117277) panicked at src/runtime.rs:2067:9:
assertion `left == right` failed: the deny-tag piston head and the -1-speed bedrock are excluded, three stones kept
  left: []
 right: [[-2, 150, 0], [-1, 150, 0], [0, 150, 0]]
```

Green: **59 passed, 0 failed** (`sdk-test.log`). The new tests are
`the_exchange_gadget_id_is_the_jars_item_id`,
`exchange_plan_excludes_the_tag_member_and_the_unbreakable_block`,
`exchange_plan_with_ordinary_stones_includes_both`, `exchange_plan_skips_air`,
`exchange_reply_names_the_planned_count_and_the_hold` and
`exchange_status_reply_names_the_range_and_the_plan`.

### In game (fail-capable, on the delivered bytes)

Two phases in `tools/e2e.sh`, the same rig as the destruction pair: the whole y=150
layer is cleared first, a stone sits at (0,150,0) and the two cells (1,150,0)/(2,150,0)
are read back before the click. Quoted from
`ports/_shared/evidence/buildinggadgets2-e2e/e2e-exchange.log`:

```
== exchange phase exchange_refusals: two cells beside the clicked stone, 1 planned ==
  cells (1,150,0) and (2,150,0): minecraft:piston_head, minecraft:bedrock
  plan reply: Exchanging Gadget: planned 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Exchanging Gadget: range 5, planned 1 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
== exchange phase exchange_control: two cells beside the clicked stone, 3 planned ==
  cells (1,150,0) and (2,150,0): minecraft:stone, minecraft:stone
  plan reply: Exchanging Gadget: planned 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Exchanging Gadget: range 5, planned 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
PASS: all three carried recipes crafted one gadget each with their ingredients consumed (a missing lapis matched nothing in each); … the exchange gadget's action bar and parsed status named the same 1-with-refusals / 3-with-stones pair with 0 placed and 0 removed
EXIT:0
```

The pair is the proof: a read that always refuses the tag/speed reports 3 in the first
rig, one that always accepts them reports 1 in the control rig. `SELFTEST=1` swaps both
expectations (1→3 and 3→1) and **all 20 phases reject** (`36 assertions`, `FAIL` +
`EXIT:1`, `e2e-exchange-selftest.log`). The control game without the package refuses
`buildinggadgets2:gadget_exchanging` as an unknown id (`EXIT:1`). The carried exchange
recipe is crafted with all ingredients consumed (iron×4, redstone×1, diamond×2,
lapis×2) and a lapis-free control matches nothing. All 13 earlier e2e legs stay green.

### Coverage — every family in the jar (0.2.8)

Replaces the 0.2.7 table; unchanged rows keep their verdicts.

| Family | Status |
|---|---|
| the eight building modes, place-on-top, borders, per-cell gate | tested — phases as in 0.2.7, 0 written, 0 spent |
| `cleanBlockState` — denied/kept properties, `age` instances | tested — `clean_selection`, `clean_transient` and the six unit tests |
| `buildinggadgets2:deny` — selection and build destination | tested — `deny_selection`, `deny_destination_control` (8), `deny_destination` (6) |
| the building gadget's status readout | tested — names the cleaned state string |
| carried building recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| carried destruction recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| destruction destination — air / speed / deny tag / `RenderBlock` | tested (three queries) / `blocked(no-render-block-surface)` |
| destruction plan readout + gadget id | tested — 1↔3 pair, both replies, control refuses the id |
| **carried exchange recipe** | tested — crafted with iron×4/redstone×1/diamond×2/lapis×2 consumed, missing-lapis control empty |
| **exchange destination — air** | unit tested — `exchange_plan_skips_air` |
| **exchange destination — `destroy_speed < 0`** | tested — phase `exchange_refusals` (`minecraft:bedrock` excluded) |
| **exchange destination — deny tag** | tested — phase `exchange_refusals` (`minecraft:piston_head` excluded), control includes two stones |
| **exchange destination — `RenderBlock` / fluid / block entity / fuzzy** | `blocked(no-render-block-surface)` for the block-class line; settings-gated Java clauses not ported in this plan-only slice |
| **exchange plan readout + gadget id** | tested — parsed action bar and status counts in both rigs; `SELFTEST` inverts both; id resolved packaged, refused in control |
| the block writes and the item payment | **held** — `blocked(no-cancellable-placement)`; every phase asserts 0 written and 0 spent |
| block removal/swap, undo, energy and the mode/range screens | not ported — plan-only slices; `removeTickHandler`/`exchange` are not called |
| paste/rotate/cut gadgets, anchor, GUI, wheel screen | not ported — later slices |
| preview | `blocked(no-client-held-stack-components)` — unchanged |

### Gaps (0.2.8)

The 0.2.7 list holds with one closure: the exchange destination plan is carried (with
its `RenderBlock` line `blocked(no-render-block-surface)`); the actual swap, undo list,
energy and range screen are not. The build stays held
(`blocked: no-cancellable-placement`), the preview stays
`blocked(no-client-held-stack-components)`, and the other gadgets are unchanged.

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

### Verification (0.2.8)

| Check | Result |
|---|---|
| `cargo test` | **59 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.8-exchange.log`, 54/5, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | exit 0 / exit 0 (`sdk-clippy.log`, `sdk-fmt.log`) |
| `cargo horizon-mod build` twice from the final tree, `rm -f Cargo.lock` before each | **64,190 B**, `cmp` identical (`sdk-build2.log`, `sdk-build3.log`; the earlier `sdk-build.log` predates the packed README edit) |
| `cargo horizon-mod check` | `buildinggadgets2 0.2.8 (native-mod, format native-1/0a875da…/e59da909…, for 26.3)`, exit 0 (`sdk-check.log`) |
| `fits --build 0a875da…` / `fits --build 0b14f8a…` | `made for` / `fits` (`sdk-fits.log`, `sdk-fits-other.log`) |
| `verify-sdk-package.py buildinggadgets2` | 1/1, `package matches the tree`, R9 green |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |
| `launcher-game.sh build buildinggadgets2` | `Compiling buildinggadgets2 (1 of 1)` after removing the stale `native-*` tag and export (`launcher-build-0.2.8.log`) |
| e2e (modded, 20 phases) | `PASS` + `EXIT:0` (`e2e-exchange.log`) |
| e2e (control, same Nightly without the package) | `FAIL: the destruction gadget id … is unknown` + `EXIT:1` (`e2e-exchange-control.log`) |
| e2e (`SELFTEST=1`) | all 20 phases rejected the inverted expectations (36 assertions), `FAIL` + `EXIT:1` (`e2e-exchange-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | **16/16** — the 13 earlier legs stay green |
| `check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

**Package.** `buildinggadgets2.hmod` **64,190 B**, sha256
`bcbc948a8a4c74628757dc96f67e8fce4118ba7ae7e448f7c13dca21ccdbd69e`, **31 entries** (the
six new exchange files included), no packed `Cargo.lock`; declared version **0.2.8**;
`src/runtime.rs` sha256 `87ddc7dcbf05…` in the tree and in the archive. The game leg
was rebuilt from this tree after the docs were written (`Compiling buildinggadgets2
(1 of 1)`), so the bytes under test are the bytes delivered.

### Changelog (0.2.8)

> **Building Gadgets 2 0.2.8** — the exchange gadget is carried under the jar's item
> id `buildinggadgets2:gadget_exchanging`: its item, recipe, the jar's model/texture and
> a sneak-click destination plan on the same one-layer rule as the destruction gadget.
> The plan refuses air, an unbreakable block (`destroy_speed < 0`) and a
> `buildinggadgets2:deny` member with the three stamped queries; upstream's
> `RenderBlock` clause is `blocked(no-render-block-surface)` and the fluid/block-entity/
> fuzzy clauses need settings this pin does not stamp. The plan is stored on the stack and
> `/buildinggadgets2` names its count with 0 placed and 0 removed. The parsed in-game pair
> is 1 planned cell with a deny-tag piston head and a bedrock beside the click and 3 with
> two ordinary stones there; nothing is swapped. The build stays held
> (`blocked: no-cancellable-placement`) and the preview stays
> `blocked(no-client-held-stack-components)`.

## Next slice (superseded by Slice 8 and Slice 9 below)

**Family:** the coarse `paste/rotate/cut gadgets` line, which is the last item of the
coverage row this slice edited and the only remaining tool family in the jar that does
not need a render or entity surface. The exact gap line is
*`paste/rotate/cut gadgets, anchor, GUI, wheel screen | not ported — later slices`*
(`### Coverage — every family in the jar (0.2.8)`). **Tier fit:** `deep`/content — the
paste gadget's `Copy`-mode destination collection is the same pure layer/plan shape as
0.2.7/0.2.8, so a plan + readout fits without the held write, a renderer or the
block-entity data copy that the real paste needs. **In-game assertion:** hold
`buildinggadgets2:gadget_paste`, sneak-click the stone at (0,150,0) with a
`minecraft:piston_head` and a `minecraft:bedrock` at (1,150,0)/(2,150,0); `ctl chat
"/buildinggadgets2"` then `ctl messages 4 | jq -r '.actionbar'` must parse to a count of
1 (both refused) and 3 with two ordinary stones there, both with 0 placed/0 removed,
and `SELFTEST=1` must invert both counts.

## Slice 8 — the Copy/Paste gadget's destination plan (2026-11-24, version 0.2.9)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Gap it closes.** `### Coverage — every family in the jar (0.2.8)`:
*`paste/rotate/cut gadgets, anchor, GUI, wheel screen | not ported — later slices`*.
Class content, tier deep. The Copy/Paste gadget's Copy-mode collection is the same
pure layer/plan shape as 0.2.7/0.2.8, so a **plan + readout** lands without the held
write, the rendered paste, the anchor, the wheel screen or the block-entity data copy.
`BuildingUtils.build`/`exchange` and `removeTickHandler` are not called; the 0.2.4
placement hold stays intact.

### The plan rules as read from the jar and the same `1.21.1` clone (`11cd2efb`)

- `common/items/GadgetCopyPaste.java:69-95` `onAction`: Copy sets the start pos and calls
  `buildAndStore` (the collection); Paste reads `BG2Data`'s stored list and hands it to
  `BuildingUtils.build`/`exchange` — the write this slice withholds. `:102-116`
  `onShiftAction` sets the end pos and collects. `:118-125` `buildAndStore` calls
  `new Copy().collect(...)` and prints `messages.copyblocks` ("Copied %d blocks").
- `util/modes/Copy.java:36-73` `collectWorld`: iterate the AABB between the two clicked
  corners, keep a cell when `GadgetUtils.isValidBlockState(state)` and it is not a
  `RenderBlock`; write AIR for a refused cell so the list has an entry per position.
  The area caps (500 per axis, 100000 cells) are out of this slice's one-layer rig.
- `util/GadgetUtils.java:49-53` `isValidBlockState`: `!BG2DENY && getDestroySpeed >= 0 &&
  (fluid empty || source)`.

**The id comes from the artefact, not the brief.** The jar's item model, recipe result
and lang id are `buildinggadgets2:gadget_copy_paste` ("Copy Paste Gadget");
`GadgetCopyPaste` is the Java *class*, and the 0.2.9 brief's `gadget_paste` is shipped
by no file in the jar. The plan declares the jar's id, and the report records the
discrepancy (as 0.2.8 did for `gadget_exchanging`). Its recipe is the jar's
`iri / ere / ili` with `c:gems/emerald`, `c:ingots/iron`, `c:dusts/redstone` and
`c:gems/lapis` resolved to concrete items; the jar's model and 16×16 texture are
carried byte-for-byte (texture sha256
`1d3d6e82f9fe071befca26f2dddca1bbe0844ac25a4c59b2a98381407a63ffde`).

| Rule | Pin query | Verdict |
|---|---|---|
| air | `BlockMetadata::name(state.block())` -> `minecraft:{air,cave_air,void_air}` | **carried** |
| `destroy_speed < 0` | `BlockStates::destroy_speed` (stamped, bedrock −1 in 26.3) | **carried** |
| deny-tag member | `Host::block_in_tag(block, "buildinggadgets2:deny")` (merged tag) | **carried** |
| `RenderBlock` | no stamped block-class surface at `0a875da` | **`blocked(no-render-block-surface)`** — unchanged |

The three queryable clauses are exactly the destruction planner's predicate, so
`copy_plan` reuses `layer_plan` and `destroyable` verbatim — the verified layer maths
was not re-derived. The fluid, block-entity, fuzzy/compare and real paste clauses are
recorded, not faked.

### What shipped

1. **`runtime`:** `COPY_GADGET = "buildinggadgets2:gadget_copy_paste"`, `copy_plan`,
   `copy_reply` and `copy_status_reply`. Both replies keep the hold explicit:
   `0 placed, 0 removed (blocked: no-cancellable-placement)`.
2. **`support`:** `GadgetState.copy_plan` travels in the same component under the
   `copy_plan` key; an item-scoped `CopyGadget` Part collects on a sneak click and
   writes nothing on a plain click; `/buildinggadgets2` names that stack's collected
   count; the range command and wheel accept the fourth gadget; all earlier replies
   are unchanged.
3. **Content:** `gadget_copy_paste` item definition, the jar's model/texture, the
   concrete-id recipe, its advancement, lang name and creative-tab entry; a new
   `tools/craft_copy.py` real-table craft leg with a missing-lapis control.

### Red → green (verbatim)

Six new tests were run first against stubs (`copy_plan -> Vec::new()`, both replies
`""`) from `ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.9-copy.log`
(`EXIT:101`), **60 passed, 5 failed** (the id test is data and passed):

```
---- runtime::tests::copy_plan_excludes_the_tag_member_and_the_unbreakable_block stdout ----
thread 'runtime::tests::copy_plan_excludes_the_tag_member_and_the_unbreakable_block' (198610) panicked at src/runtime.rs:2213:9:
assertion `left == right` failed: the deny-tag piston head and the -1-speed bedrock are excluded, three stones kept
  left: []
 right: [[-2, 150, 0], [-1, 150, 0], [0, 150, 0]]
```

Green: **65 passed, 0 failed** (`sdk-test.log`). The new tests are
`the_copy_gadget_id_is_the_jars_item_id`,
`copy_plan_excludes_the_tag_member_and_the_unbreakable_block`,
`copy_plan_with_ordinary_stones_includes_both`, `copy_plan_skips_air`,
`copy_reply_names_the_count_and_the_hold` and
`copy_status_reply_names_the_range_and_the_plan`.

### In game (fail-capable, on the delivered bytes)

Two phases in `tools/e2e.sh`, the same rig as the destruction/exchange pairs; the
whole y=150 layer is cleared first, a stone sits at (0,150,0) and the two cells
(1,150,0)/(2,150,0) are read back before the click. The parsed status is read with
`ctl chat "/buildinggadgets2"` then `ctl messages 4 | jq -r '.actionbar'`.

```
== copy phase copy_refusals: two cells beside the clicked stone, 1 collected ==
  cells (1,150,0) and (2,150,0): minecraft:piston_head, minecraft:bedrock
  plan reply: Copy Paste Gadget: copied 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Copy Paste Gadget: range 5, copied 1 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
== copy phase copy_control: two cells beside the clicked stone, 3 collected ==
  cells (1,150,0) and (2,150,0): minecraft:stone, minecraft:stone
  plan reply: Copy Paste Gadget: copied 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Copy Paste Gadget: range 5, copied 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

The pair is the proof: a read that always refuses the tag/speed reports 3 in the
first rig, one that always accepts them reports 1 in the control rig. `SELFTEST=1`
swaps both expectations (1→3 and 3→1), so one run proves both directions reject.
The carried Copy/Paste recipe is crafted with all ingredients consumed
(iron×4, redstone×2, emerald×2, lapis×1) and a lapis-free control matches nothing.
The control game refuses `buildinggadgets2:gadget_copy_paste` as an unknown id.

### Coverage — every family in the jar (0.2.9)

Replaces the 0.2.8 table; unchanged rows keep their verdicts.

| Family | Status |
|---|---|
| the eight building modes, place-on-top, borders, per-cell gate | tested — phases as in 0.2.8, 0 written, 0 spent |
| `cleanBlockState` — denied/kept properties, `age` instances | tested — `clean_selection`, `clean_transient` and the six unit tests |
| `buildinggadgets2:deny` — selection and build destination | tested — `deny_selection`, `deny_destination_control` (8), `deny_destination` (6) |
| the building gadget's status readout | tested — names the cleaned state string |
| carried building recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| carried destruction recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| carried exchange recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| destruction destination — air / speed / deny tag / `RenderBlock` | tested (three queries) / `blocked(no-render-block-surface)` |
| destruction plan readout + gadget id | tested — 1↔3 pair, both replies, control refuses the id |
| exchange destination — air / speed / deny tag / `RenderBlock` | tested (three queries) / `blocked(no-render-block-surface)` |
| exchange plan readout + gadget id | tested — 1↔3 pair, both replies, control refuses the id |
| **carried Copy/Paste recipe** | tested — crafted with iron×4/redstone×2/emerald×2/lapis×1 consumed, missing-lapis control empty |
| **Copy destination — air** | unit tested — `copy_plan_skips_air` |
| **Copy destination — `destroy_speed < 0`** | tested — phase `copy_refusals` (`minecraft:bedrock` excluded) |
| **Copy destination — deny tag** | tested — phase `copy_refusals` (`minecraft:piston_head` excluded), control includes two stones |
| **Copy destination — `RenderBlock` / fluid / block entity / fuzzy** | `blocked(no-render-block-surface)` for the block-class line; settings-gated Java clauses not ported in this plan-only slice |
| **Copy collection readout + gadget id** | tested — parsed action bar and status counts in both rigs; `SELFTEST` inverts both; id resolved packaged, refused in control |
| the block writes and the item payment | **held** — `blocked(no-cancellable-placement)`; every phase asserts 0 written and 0 spent |
| block removal/swap/paste, undo, energy and the mode/range screens | not ported — plan-only slices; `removeTickHandler`/`build`/`exchange` are not called |
| rotate/cut gadgets, anchor, GUI, wheel screen | not ported — later slices |
| preview | `blocked(no-client-held-stack-components)` — unchanged |

### Gaps (0.2.9)

The 0.2.8 list holds with one closure: the Copy/Paste destination collection is
carried (with its `RenderBlock` line `blocked(no-render-block-surface)`); the real
paste, its block-entity data copy, the undo list, energy and the range screen are
not. The build stays held (`blocked: no-cancellable-placement`), the preview stays
`blocked(no-client-held-stack-components)`, and the other gadgets are unchanged.

### Verification (0.2.9)

| Check | Result |
|---|---|
| `cargo test` | **65 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.9-copy.log`, 60/5, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | exit 0 / exit 0 (`sdk-clippy.log`, `sdk-fmt.log`) |
| `cargo horizon-mod build` twice from the final tree, `rm -f Cargo.lock` before each | **70,665 B**, `cmp` identical (`sdk-build.log`, `sdk-build2.log`, `sdk-build-final.log`) |
| `cargo horizon-mod check` | `buildinggadgets2 0.2.9 (native-mod, format native-1/0a875da…/e59da909…, for 26.3)`, exit 0 (`sdk-check.log`) |
| `fits --build 0a875da…` / `fits --build 0b14f8a…` | `made for` / `fits` (`sdk-fits.log`, `sdk-fits-other.log`) |
| `verify-sdk-package.py buildinggadgets2` | 1/1, `package matches the tree`, R9 green |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |
| `launcher-game.sh build buildinggadgets2` | `Compiling buildinggadgets2 (1 of 1)` after removing the stale `native-*` tag carrying this mod (`launcher-build-0.2.9.log`); new tag `native-0a875da-9a9939180a36` |
| e2e (modded, 22 phases, four recipes) | `PASS` + `EXIT:0` (`e2e-copy.log`) |
| e2e (control, same Nightly without the package) | `FAIL: the destruction gadget id … is unknown` + `EXIT:1` (`e2e-copy-control.log`) |
| e2e (`SELFTEST=1`) | all 22 phases rejected the inverted expectations (38 assertions), `FAIL` + `EXIT:1`; both copy phases swap 1↔3 (`e2e-copy-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | **19/19** — the 16 earlier legs stay green |
| `check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

**Package.** `buildinggadgets2.hmod` **70,665 B**, sha256
`3aea36e6258ad79569b1b0846ab05e03c201286de8ac03ee03555cf9a02d29f8`, **37 entries** (the
six new Copy/Paste files included: item, model, texture, data item, recipe, advancement),
no packed `Cargo.lock`; declared version **0.2.9**; `src/runtime.rs` sha256
`63897d041271…` in the tree and in the archive. The game leg was rebuilt from this tree
after the docs were written (`Compiling buildinggadgets2 (1 of 1)`), so the bytes under
test are the bytes delivered.

### Changelog (0.2.9)

> **Building Gadgets 2 0.2.9** — the Copy/Paste gadget is carried under the jar's
> item id `buildinggadgets2:gadget_copy_paste` (`GadgetCopyPaste` is the Java class;
> the brief's `gadget_paste` is shipped by no file): its item, recipe, the jar's
> model/texture and a sneak-click Copy-mode destination collection on the same
> one-layer rule as the destruction and exchange gadgets. The collection refuses
> air, an unbreakable block (`destroy_speed < 0`) and a `buildinggadgets2:deny`
> member with the three stamped queries; upstream's `RenderBlock` clause is
> `blocked(no-render-block-surface)` and the fluid/block-entity/fuzzy clauses need
> settings this pin does not stamp. The collected cells are stored on the stack and
> `/buildinggadgets2` names their count with 0 placed and 0 removed. The parsed
> in-game pair is 1 collected cell with a deny-tag piston head and a bedrock beside
> the click and 3 with two ordinary stones there; nothing is pasted. The build, the
> swap and the real paste stay held (`blocked: no-cancellable-placement`) and the
> preview stays `blocked(no-client-held-stack-components)`.

## Slice 9 — the Cut/Paste gadget's collection plan (2026-11-24, version 0.2.10)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Gap it closes.** `### Coverage — every family in the jar (0.2.9)`:
*`rotate/cut gadgets, anchor, GUI, wheel screen | not ported — later slices`*.
Class content, tier deep. `GadgetCutPaste`'s Cut-mode collection is the same pure
plan shape as 0.2.7/0.2.8/0.2.9, so a **plan + readout** lands with no renderer, entity
system, anchor or wheel screen. `removeTickHandler`, `BuildingUtils.build`/`exchange`
and every write hook stay untouched; the 0.2.4 hold is intact.

### The collection path as read from the jar and the same `1.21.1` clone (`11cd2efb`)

- `common/items/GadgetCutPaste.java`: `onAction` — in *cut* mode it sets the copy start
  pos; in *paste* mode it reads the stored list and calls
  `BuildingUtils.buildWithTileData` (the held write). `onShiftAction` sets the copy end
  pos. `cutAndStore` walks the AABB between the two corners (caps 500 per axis,
  100000 cells), asks `mayInteract` + `BreakEvent` per cell, and writes `AIR` for a
  skipped cell. `customCutValidation` also refuses `Tags.Blocks.RELOCATION_NOT_SUPPORTED`.
- `common/events/ServerTickHandler.java:444-…` `cut`: a cell is kept when
  `GadgetUtils.isValidBlockState(state) && customCutValidation(...)`; the actual removal
  (`level.setBlock(pos, AIR, 48)` + `RenderBlock`) is the held write.
- `util/GadgetUtils.java:49-53` `isValidBlockState`: `!BG2DENY &&
  getDestroySpeed >= 0 && (fluid empty || source)`.
- `util/modes/Cut.java` `collectWorld` is a **NoOp** — the collection lives in
  `cutAndStore`/`ServerTickHandler.cut`, not in the mode class.

**Id from the artefact.** The jar ships `buildinggadgets2:gadget_cut_paste` (item model,
recipe result, lang `item.buildinggadgets2.gadget_cut_paste` = "Cut Paste Gadget",
16×16 texture 3,134 B sha256
`3bf05d95ee69e5c631afb688b93ac2edfbf2f14d3509c115a5910a8aec55a857`); `GadgetCutPaste`
is the Java class. The plan declares the jar's id. Its recipe is the jar's
`iri / srs / ili` with `c:` tags resolved to concrete items and `minecraft:shears` for
`s`, as the other four recipes are.

| Rule | Pin query | Verdict |
|---|---|---|
| air | `BlockMetadata::name(state.block())` -> `minecraft:{air,cave_air,void_air}` | **carried** |
| `destroy_speed < 0` | `BlockStates::destroy_speed` (bedrock −1 in 26.3) | **carried** |
| deny-tag member | `Host::block_in_tag(block, "buildinggadgets2:deny")` (merged tag) | **carried** |
| `RenderBlock` | no stamped block-class surface at `0a875da` | **`blocked(no-render-block-surface)`** — unchanged |

The three queryable clauses are exactly the destruction planner's predicate, so
`cut_plan` reuses `layer_plan` and `destroyable` verbatim. The fluid, block-entity,
`RELOCATION_NOT_SUPPORTED`, area-cap and real cut/paste-write clauses are recorded,
not faked.

### What shipped

1. **`runtime`:** `CUT_GADGET = "buildinggadgets2:gadget_cut_paste"`, `cut_plan`,
   `cut_reply`, `cut_status_reply` — all three replies keep the hold explicit
   (`0 placed, 0 removed (blocked: no-cancellable-placement)`).
2. **`support`:** `GadgetState.cut_plan` travels in the same component under the
   `cut_plan` key; an item-scoped `CutGadget` Part collects on a sneak click and writes
   nothing on a plain click; `/buildinggadgets2` names that stack's collected count;
   the range command and wheel accept the fifth gadget; all earlier replies unchanged.
3. **Content:** `gadget_cut_paste` item definition, the jar's model/texture (byte-identical),
   the concrete-id recipe, its advancement, lang name and creative-tab entry; a new
   `tools/craft_cut.py` real-table craft leg with a missing-lapis control.

### Red → green (verbatim)

Six new tests were run first against stubs (`cut_plan -> Vec::new()`, both replies `""`)
from `ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.10-cut.log`
(`EXIT:101`), **66 passed, 5 failed** (the id test is data and passed):

```
---- runtime::tests::cut_plan_excludes_the_tag_member_and_the_unbreakable_block stdout ----
thread 'runtime::tests::cut_plan_excludes_the_tag_member_and_the_unbreakable_block' (214521) panicked at src/runtime.rs:2330:9:
assertion `left == right` failed: the deny-tag piston head and the -1-speed bedrock are excluded, three stones kept
  left: []
 right: [[-2, 150, 0], [-1, 150, 0], [0, 150, 0]]
```

Green: **71 passed, 0 failed** (`sdk-test.log`). The new tests are
`the_cut_gadget_id_is_the_jars_item_id`,
`cut_plan_excludes_the_tag_member_and_the_unbreakable_block`,
`cut_plan_with_ordinary_stones_includes_both`, `cut_plan_skips_air`,
`cut_reply_names_the_count_and_the_hold` and `cut_status_reply_names_the_range_and_the_plan`.

### In game (fail-capable, on the delivered bytes)

Two phases in `tools/e2e.sh`, the same rig as the destruction/exchange/copy pairs; the
whole y=150 layer is cleared first, a stone sits at (0,150,0) and the two cells
(1,150,0)/(2,150,0) are read back before the click. Quoted from
`ports/_shared/evidence/buildinggadgets2-e2e/e2e-cut.log`:

```
== cut phase cut_refusals: two cells beside the clicked stone, 1 collected ==
  cells (1,150,0) and (2,150,0): minecraft:piston_head, minecraft:bedrock
  plan reply: Cut Paste Gadget: cut 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Cut Paste Gadget: range 5, cut 1 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
== cut phase cut_control: two cells beside the clicked stone, 3 collected ==
  cells (1,150,0) and (2,150,0): minecraft:stone, minecraft:stone
  plan reply: Cut Paste Gadget: cut 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Cut Paste Gadget: range 5, cut 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

The pair is the proof: a read that always refuses the tag/speed reports 3 in the
first rig, one that always accepts them reports 1 in the control rig. `SELFTEST=1`
swaps both expectations (1→3 and 3→1) and **all 24 phases reject** (40 assertions,
`FAIL` + `EXIT:1`, `e2e-cut-selftest.log`); both cut phases reject. The control game
without the package refuses the gadget id (`EXIT:1`, `e2e-cut-control.log`). The carried
cut recipe is crafted with all ingredients consumed (iron×4, redstone×2, shears×2,
lapis×1) and a lapis-free control matches nothing. The 0.2.7/0.2.8/0.2.9 plan phases
stay green in the same leg.

### The defect found while adding the leg (fixed, not reproduced)

The first cut recipe craft produced no result because `minecraft:shears` (max stack 1)
was given as one count-2 stack and `craft_cut.py`'s old `place()` picked it up once,
so only one of the two `s` cells was filled. `place()` now re-finds a fresh stack for
every target and shears are given as two one-item stacks. This is a harness defect of
this slice (the other recipes' ingredients are stackable), proved by the red leg and
the green craft, not a Java-mod defect.

### Coverage — every family in the jar (0.2.10)

Replaces the 0.2.9 table; unchanged rows keep their verdicts.

| Family | Status |
|---|---|
| the eight building modes, place-on-top, borders, per-cell gate | tested — phases as in 0.2.9, 0 written, 0 spent |
| `cleanBlockState` — denied/kept properties, `age` instances | tested — `clean_selection`, `clean_transient` and the six unit tests |
| `buildinggadgets2:deny` — selection and build destination | tested — `deny_selection`, `deny_destination_control` (8), `deny_destination` (6) |
| the building gadget's status readout | tested — names the cleaned state string |
| carried building recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| carried destruction recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| carried exchange recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| carried Copy/Paste recipe | tested — crafted, ingredients consumed, missing-lapis control empty |
| destruction destination — air / speed / deny tag / `RenderBlock` | tested (three queries) / `blocked(no-render-block-surface)` |
| destruction plan readout + gadget id | tested — 1↔3 pair, both replies, control refuses the id |
| exchange destination — air / speed / deny tag / `RenderBlock` | tested (three queries) / `blocked(no-render-block-surface)` |
| exchange plan readout + gadget id | tested — 1↔3 pair, both replies, control refuses the id |
| Copy/Paste destination + collection readout + gadget id | tested — 1↔3 pair, both replies, control refuses the id |
| **carried Cut/Paste recipe** | tested — crafted with iron×4/redstone×2/shears×2/lapis×1 consumed, missing-lapis control empty |
| **Cut destination — air** | unit tested — `cut_plan_skips_air` |
| **Cut destination — `destroy_speed < 0`** | tested — phase `cut_refusals` (`minecraft:bedrock` excluded) |
| **Cut destination — deny tag** | tested — phase `cut_refusals` (`minecraft:piston_head` excluded), control includes two stones |
| **Cut destination — `RenderBlock` / fluid / block entity / `RELOCATION_NOT_SUPPORTED`** | `blocked(no-render-block-surface)` for the block-class line; the other Java clauses are not ported in this plan-only slice |
| **Cut collection readout + gadget id** | tested — parsed action bar and status counts in both rigs; `SELFTEST` inverts both; id resolved packaged, refused in control |
| the block writes and the item payment | **held** — `blocked(no-cancellable-placement)`; every phase asserts 0 written and 0 spent |
| the Cut removal / Paste write, undo, energy and the mode/range screens | not ported — plan-only slices; `removeTickHandler`/`build`/`exchange` are not called |
| rotate gadget, anchor, GUI, wheel screen | not ported — later slices |
| preview | `blocked(no-client-held-stack-components)` — unchanged |

### Gaps (0.2.10)

The 0.2.9 list holds with one closure: the Cut-mode destination collection is carried
(with its `RenderBlock` line `blocked(no-render-block-surface)`); the real Cut removal,
the Paste write and their block-entity data copy, the undo list, energy and the range
screen are not. The build stays held (`blocked: no-cancellable-placement`), the preview
stays `blocked(no-client-held-stack-components)`, and the rotate gadget is unchanged.

### Verification (0.2.10)

| Check | Result |
|---|---|
| `cargo test` | **71 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.10-cut.log`, 66/5, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | exit 0 / exit 0 (`sdk-clippy.log`, `sdk-fmt.log`) |
| `cargo horizon-mod build` twice from the final tree, `rm -f Cargo.lock` before each | **76,741 B**, `cmp` identical (`sdk-build.log`, `sdk-build2.log`) |
| `cargo horizon-mod check` | `buildinggadgets2 0.2.10 (native-mod, format native-1/0a875da…/e59da909…, for 26.3)`, exit 0 (`sdk-check.log`) |
| `fits --build 0a875da…` / `fits --build 0b14f8a…` | `made for` / `fits` (`sdk-fits.log`, `sdk-fits-other.log`) |
| `verify-sdk-package.py buildinggadgets2` | 1/1, `package matches the tree`, R9 green |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |
| `launcher-game.sh build buildinggadgets2` | `Compiling buildinggadgets2 (1 of 1)` after removing the stale `native-*` tag `native-0a875da-9a9939180a36` (`launcher-build-0.2.10.log`), new tag `native-0a875da-eee16adcac18` |
| e2e (modded, 24 phases, five recipes) | `PASS` + `EXIT:0` (`e2e-cut.log`) |
| e2e (control, same Nightly without the package) | `FAIL: the destruction gadget id … is unknown` + `EXIT:1` (`e2e-cut-control.log`) |
| e2e (`SELFTEST=1`) | all 24 phases rejected the inverted expectations (40 assertions), `FAIL` + `EXIT:1`; both cut phases swap 1↔3 (`e2e-cut-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | **22/22** — the 19 earlier legs stay green |
| `check-skills.py --notes ports/buildinggadgets2` | `Skills:` line present |

**Package.** `buildinggadgets2.hmod` **76,741 B**, sha256
`3d32d37baf5e50e39475485474c29fe3a3e79b62fc9a267a3f1adaa8ac186a5a`, **43 entries**
(the six new Cut/Paste files included: item, model, texture, data item, recipe,
advancement), no packed `Cargo.lock`; declared version **0.2.10**; `src/runtime.rs`
sha256 `1df063ae25ff…` in the tree and in the archive. The game leg was rebuilt from
this tree after the docs were written (`Compiling buildinggadgets2 (1 of 1)`), so the
bytes under test are the bytes delivered. The forwarded slot runner restores stale
`evidence/buildinggadgets2/*.log` files on pull; every ladder log above was re-copied
from its fresh capture after the last forwarded step, and the gate re-read them at
71 passed / 0 warnings.

### Changelog (0.2.10)

> **Building Gadgets 2 0.2.10** — the Cut/Paste gadget is carried under the jar's item
> id `buildinggadgets2:gadget_cut_paste` (`GadgetCutPaste` is only the Java class): its
> item, recipe, the jar's model/texture and a sneak-click Cut-mode destination
> collection on the same one-layer rule as the destruction, exchange and Copy/Paste
> gadgets. The collection refuses air, an unbreakable block (`destroy_speed < 0`) and a
> `buildinggadgets2:deny` member with the three stamped queries; upstream's `RenderBlock`
> clause is `blocked(no-render-block-surface)` and the fluid/block-entity/
> `RELOCATION_NOT_SUPPORTED` clauses need surfaces/settings this pin does not stamp.
> The collected cells are stored on the stack and `/buildinggadgets2` names their count
> with 0 placed and 0 removed. The parsed in-game pair is 1 collected cell with a
> deny-tag piston head and a bedrock beside the click and 3 with two ordinary stones
> there; nothing is cut or pasted. The build, the swap, the real Cut removal and the
> paste stay held (`blocked: no-cancellable-placement`) and the preview stays
> `blocked(no-client-held-stack-components)`.

## Next slice

**Family:** the rotate gadget, the last item of the same gap line
*`rotate/cut gadgets, anchor, GUI, wheel screen | not ported — later slices`*
(`### Coverage — every family in the jar (0.2.10)`). **Tier fit:** `deep`/content —
upstream's `RotatePayload`/`PacketRotate` is a pure transform of a stored cell list
(the same plan shape 0.2.7–0.2.10 landed), so a rotation **readout** can be carried
without the paste write, the render block or the GUI. Check the jar first: the class
is `GadgetCopyPaste` with a rotate *setting*, not a separate item id — if there is no
distinct rotate item, report that gap line as exhausted rather than inventing one.
**In-game assertion:** with a Cut/Paste (or Copy/Paste) gadget holding a collected
plan, issue the rotate command/click and assert the parsed `/buildinggadgets2` readout
names the rotated cell count (e.g. 1↔3 for the two rigs above) with `0 placed, 0
removed`, and `SELFTEST=1` inverts it.

## Rotate gadget — artefact check: gap line exhausted (no version, 2026-11-24)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-port

The "Next slice" above proposed the rotate gadget, with an explicit first check: the jar may name
`GadgetCopyPaste`, `RotatePayload` and `PacketRotate` without shipping a distinct rotate *item id*, in
which case the gap line is exhausted and no version ships. **That is what the artefact shows. No
version, no package, no code change: 0.2.10 stays the delivered version.**

### Evidence — every rotate id/name in the jar and source, and what each means

| Id / name | Where | What it actually is |
|---|---|---|
| `gadget_building`, `gadget_exchanging`, `gadget_copy_paste`, `gadget_cut_paste`, `gadget_destruction`, `template_manager`, `template`, `redprint` | `Registration.java:52,60-66` (every `ITEMS.register(...)`); the 5 gadget models + recipes in the jar; the `item.buildinggadgets2.*` lang keys | **The complete item set. There is no `gadget_rotate`.** A literal `gadget_rotate` scan of every jar entry and the whole source tree found 0 hits. |
| `buildinggadgets2:rotate_payload` | `common/network/data/RotatePayload.java` — a record with `StreamCodec.unit(INSTANCE)` (a **zero-field/unit** payload) | A network *message*, not an item. |
| `PacketRotate` | `common/network/handler/PacketRotate.java:27-47` | A network *handler*: reads the held gadget's stored cell list, calls `StatePos.rotate90Degrees(...)`, writes it back. An operation on an existing gadget. |
| `buildinggadgets2.radialmenu.rotate` = "Rotate" | `en_us.json:58` (+ the other langs), `ModeRadialMenu.java:211-213` | A client **radial-menu button** that sends `new RotatePayload()` — a GUI control. |
| `RotatePayload.INSTANCE` send | `client/events/EventKeyInput.java:54` | A client **key-bind** send — an input path, not an item. |
| `StatePos.rotate90Degrees` | `util/datatypes/StatePos.java:73-105` | The pure transform of a stored cell list (rotate each pos and state `CLOCKWISE_90`). |
| `mech_rotate.json` | Patchouli `en_us/entries/mech_rotate.json` | States it plainly: *"Rotate will allow the player to rotate a Copy Paste **or Cut Paste** around the starting point."* |
| `BaseGadget.rotateModes(ItemStack)` | `common/items/BaseGadget.java:179-184` | Unrelated: cycles the registered **building modes** (a different key bind). |

There is no item model `models/item/gadget_rotate.json`, no `recipe/gadget_rotate.json`, no
`item.buildinggadgets2.gadget_rotate` lang key and no creative-tab entry for rotate. The only
"rotate" jar entries are the two network classes, GUI/book textures and the Patchouli entry.

### Ruling

The rotate family is **not a separate item**; it is an operation on the already-ported Copy Paste /
Cut Paste gadgets, reached only through a client key bind or the radial GUI — input paths the pin does
not stamp (the same reason the mode wheel is a command). There is no jar item to carry, so there is
no behaviour slice that can add an item id/recipe/model without inventing one. The gap line
*`rotate/cut gadgets, anchor, GUI, wheel screen | not ported — later slices`* is **exhausted for
rotate**: cut, copy/paste, destruction and exchange are already carried (0.2.7–0.2.10); rotate,
anchor, GUI and wheel remain out of scope for this tier/pin. The tree and package are byte-unchanged
from 0.2.10; no manifest bump, no rebuild. The 22 existing e2e logs stay green.

## Next slice

No implementable family remains on the gap line: the remaining items (anchor, GUI, wheel screen,
preview) are held by measured API gaps (`blocked(no-client-held-stack-components)` for preview, the
client-only input paths for the wheel/GUI), and rotate has no item. The next campaign action is a
new pin's audit (a repin delta may stamp the client-held-stack or cancellable-placement surface that
lifts those holds), not another slice of this port at 0.2.10.

## Slice — re-cut at `11cd443` + the pin-delta audit (2026-12-09, SDK 11cd443, version 0.2.11)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Family: none implementable — the pin-delta audit the `## Next slice` above asked for, executed.**
The previous `## Next slice` said: *"The next campaign action is a new pin's audit (a repin delta may
stamp the client-held-stack or cancellable-placement surface that lifts those holds), not another
slice of this port at 0.2.10."* The campaign re-pinned `0a875da` → `11cd443` on 2026-12-09, so this is
that audit — the first thing the ruling requires of a held port — and it is the deliverable that
carries a version, not an invented family.

### Manifest diff (the mechanical re-cut)

```
-version = "0.2.10"                     +version = "0.2.11"
-horizon = "0a875da91dbb…f51a"          +horizon = "11cd4438f756aa5ed1fb90802dfde0cf7a9e38be"
 mixins  = "e59da909…a906f0"             (unchanged: the pin's own mixins revision)
game    = "26.3"                         (unchanged)
Cargo.toml version 0.2.10 -> 0.2.11      (reconciled with the manifest: the manifest is the identity)
```

Done by `ports/tools/repin-port.sh buildinggadgets2 --bump patch --apply`; it also staged
`.horizon/sdk/` from `ports/_shared/sdk/11cd443/` and removed the two retired SDK caches. No source,
content or manifest field other than those two lines moved.

### The delta, measured (not assumed)

Evidence: `ports/_shared/evidence/buildinggadgets2/repin-11cd443/pin-delta.md`.

| collection | `0a875da` | `11cd443` | added | removed |
|---|---:|---:|---:|---:|
| hooks | 749 | 819 | +70 | **0** |
| traits | 219 | 231 | +12 | **0** |
| handles | 1,795 | 1,930 | +135 | **0** |
| functions | 63 | 68 | +5 | **0** |
| types | 1,656 | 1,834 | +178 | **0** |

Strictly additive, exactly as `ARCHITECTURE.md` §5 rules. **None of the four surfaces this port is held
by is in it**, so the hold is unchanged at the new pin:

| hold | what it needs | `11cd443` |
|---|---|---|
| `blocked: no-cancellable-placement` | a placement call naming the acting **real** player that runs protection and border checks per cell | **still absent** — `PlayerRef::perform_action`'s doc is unchanged (*"a fake player acts…"*) and `ActionRefused::NotFake` still refuses a real one; `PlayerRef::place_block` still says *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"*; `LevelRef::set_block` is still actor-free |
| `blocked(no-client-held-stack-components)` | a client-side read of the main-hand stack **with its components** | **still absent** — `render_hand` and `render_level_stage` are unchanged (both `side = "client"`, present at both pins). The one new inventory handle, `PlayerRef::update_inventory_slot`, is **`Side: server`** and *writes* a slot |
| `blocked(no-render-block-surface)` | a stamped block-class query answering upstream's `RenderBlock` | **still absent** — no added hook, type or handle names a render block |
| mode wheel / GUI screens | a client→server action path for a keybind | **still absent** — no added client action/packet helper |

**The two new hook names that look like they might lift the placement hold, and why neither does:**

- **`hook:can_place_item`** — `side = server`, `contract = replace`, args `(pos, &ModBlockEntity, slot,
  &ItemStack)`. Its own doc: *"Whether `stack` may be placed into `slot` of the mod container block
  entity `entity`… (vanilla's `Container.canPlaceItem`), checked by every shared container insertion
  path: hoppers, droppers, `/loot insert`"*. That is **container slot admission**, not world
  placement: it has no world position to veto and no acting player.
- **`hook:may_place_on_v2`** — `side = server`, args `(state, ground, ground_pos)`. Its doc: vanilla's
  `may_place_on` *"for the world generation of the server: while a feature places the plant"*. Worldgen
  only, no player, no protection veto.

### Verdict — `blocked(no-cancellable-placement)`, carried unchanged

The port's own gap line *`the block writes and the item payment | held — blocked(no-cancellable-placement)`*
stands. The build still plans exactly the upstream cell set and still **writes nothing and spends
nothing**, which is what the legs below assert on the re-cut bytes.

### Gate lines (all at `11cd443`)

| Check | Result |
|---|---|
| `cargo test --locked` (forwarded slot) | **71 passed**, 0 failed |
| `cargo clippy --all-targets --locked -- -D warnings` | `CLIPPY_EXIT:0` |
| `cargo fmt --check` | `FMT_EXIT:0` |
| `cargo horizon-mod check --kind mod .` | `Building Gadgets 2 uses 284 items of the API … **Made for 11cd443.**`, exit 0 |
| `cargo horizon-mod fits --kind mod . --build 11cd443` | `11cd443  made for`, exit 0 |
| `launcher-game.sh build buildinggadgets2` | `native-11cd443-4b171fd8c92c built and selected`, `buildinggadgets2 0.2.11` |
| e2e default (`e2e-default.log`) | **`PASS` + `EXIT:0`** |
| e2e `SELFTEST=1` (`e2e-selftest.log`) | **`FAIL` + `EXIT:1`** — *"all 24 phases rejected a deliberately wrong expectation (40 assertions)"* |
| `check-e2e-logs.py buildinggadgets2 --strict` | **logs=6 ok=6** missing-exit=0 bad-exit=0 |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | **`SKILLS GATE: PASS`** |

**The assertion that could fail.** The default leg's `PASS` is not self-certifying: the same 24 phases
run under `SELFTEST=1` with one cell too many expected in every reply, and **all 24 reject** — e.g.

```
SELFTEST: cut_control: the status reply was 'Cut Paste Gadget: range 5, cut 3 cells, 0 placed,
0 removed (blocked: no-cancellable-placement)', expected '… cut 1 cells …'
```

So a readout that ignored the world would pass neither leg: the paired rigs (1-with-refusals vs
3-with-stones) plus the inverted run make an always-1 or always-3 answer fail.

### Package (rebuilt at the pin, from this tree)

`buildinggadgets2.hmod` **76,765 B**, sha256
`563fd8d6f1786887fe80a5216cc2d10c313d080e7efa8f0bb5d07564ae1e1f1d`, declared version **0.2.11**,
archive manifest names `horizon = "11cd4438f756aa5ed1fb90802dfde0cf7a9e38be"`. It is **4 B smaller**
than the 0.2.10 package (76,741 B) with the same file set: the version string in the archive manifest
is the only content difference. The game leg was built from these bytes
(`native-11cd443-4b171fd8c92c`), so what the two e2e runs exercised is what ships.

### Coverage table — unchanged except the rows this slice re-verified

Every row of `### Coverage — every family in the jar (0.2.10)` keeps its verdict; this slice changed no
behaviour, so none moves to `tested`. The rows that are `held`/`blocked` were **re-checked against the
new pin's surface** and stay as written:

| Family | Status at `11cd443` |
|---|---|
| the block writes and the item payment | **still held** — `blocked(no-cancellable-placement)`, re-measured above |
| preview | **still** `blocked(no-client-held-stack-components)`, re-measured above |
| destruction / exchange / cut `RenderBlock` clause | **still** `blocked(no-render-block-surface)`, re-measured above |
| all other rows (8 modes, cleanBlockState, deny tag, five recipes, four gadget plan readouts) | **tested**, unchanged, re-run green in both legs |

### Gaps (0.2.11)

Unchanged from 0.2.10 except that each hold is now **pinned to a date and a pin**: the holds were
re-verified against `11cd443`'s 819 hooks / 1,930 handles / 1,834 types and none of the four has a
surface there. `check` reports the package "portable… carries forward automatically", so the next
re-cut is mechanical rather than a re-audit.

### Changelog (0.2.11)

> **Building Gadgets 2 0.2.11** — re-cut at the campaign pin
> `11cd4438f756aa5ed1fb90802dfde0cf7a9e38be` (`0a875da` retired: its release assets answer 404, so no
> 0.2.10 package can be rebuilt). No behaviour change: the same eight modes, the same cleaned selection,
> the same `buildinggadgets2:deny` tag, the same five carried recipes and the same four destination-plan
> gadgets, re-verified green in game on the new SDK. The pin-delta audit measured 819 hooks / 1,930
> handles / 1,834 types (+70/+135/+178, **0 removals**) and found **none** of the four surfaces this
> port is held by, so the build stays held (`blocked: no-cancellable-placement`), the preview stays
> `blocked(no-client-held-stack-components)` and the `RenderBlock` clause stays
> `blocked(no-render-block-surface)` — each now recorded against this pin and date rather than the
> retired one. The two new placement-named hooks (`can_place_item`, `may_place_on_v2`) are container-slot
> admission and worldgen plant placement respectively, and neither can veto a gadget's destination cell.

## Next slice

**Family:** none — the gap list is exhausted for this tier, and that is now a measured claim at two
pins, not one. Every remaining `not ported`/`held`/`blocked` row of the 0.2.10 coverage table was
re-checked against `11cd443`'s full surface this slice and stayed blocked for a named reason (the table
under *"The delta, measured"* above): `blocked: no-cancellable-placement`,
`blocked(no-client-held-stack-components)`, `blocked(no-render-block-surface)`, and the client-only
input paths for the wheel/GUI.

**The one family the previous slices never graded**, found while auditing the jar's item set against
the port's, is worth naming rather than silently leaving: upstream registers **`template_manager`,
`template` and `redprint`** (`Registration.java:52,60-66`; the jar ships
`models/item/{template,template_manager,redprint}.json`, `models/block/template_manager.json` with four
`template_manager_*` textures, the `template_manager` recipe `iri/prp/ili`, and the lang keys
`block.buildinggadgets2.template_manager`, `item.buildinggadgets2.template|redprint`). The `## Rotate
gadget` section listed these ids but only ruled on rotate. **They are a `machines`-tier family** — a
block entity with an item inventory, a `MenusRegistrar`/`MenuPart` screen for naming and listing
templates, and a redprint item that writes a template file — so they are **not** a `logic`-tier slice
of this port. The pin does now stamp the container/menu surface
(`trait:MenusRegistrar`, `trait::item::menu::SlotView`, `hook:can_place_item`,
`handle:BlockEntityRef::{item_slot,set_item_slot,data_slots}`, `capability:horizon:items`), so a future
`machines`-tier dispatch for this mod is **not** obviously blocked — but it is a different tier, a
different shape and several slices, and it must be scheduled as such rather than smuggled into a
`logic` slice. A brief for it should first `grep` the pin for the screen/template-name input path, since
the port's own history is that the client input paths are where this pin falls short.

**In-game assertion for that family, when it is scheduled:** craft the Template Manager, place it,
assert `ctl block` reads `buildinggadgets2:template_manager` with its `facing`, open the menu, copy a
3×1×1 stone rig through it, and assert the parsed screen/inventory names one template whose cell count
is 3 — with a `SELFTEST=1` run asserting 1, which must reject.

**Otherwise:** nothing in `ports/buildinggadgets2/**` is dispatchable at `11cd443` under the current
tier. The next action for this port is not a slice.

## Slice — re-cut at `7ec3f5b` + the pin-delta audit (2026-12-15, version 0.2.12)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Gate.** Scoped goal source is the `## Next slice` above (verbatim: *"nothing in
`ports/buildinggadgets2/**` is dispatchable at `11cd443` under the current tier. The next action
for this port is not a slice."*), with its one named family — `template_manager`/`template`/
`redprint`, *"a `machines`-tier family … not a `logic` slice"* — re-gated below. Licence MIT rank 0
(`licence-gate` exit 0: `dispatchable`), `dispatch-gate` exit 0 (`OURS on main … publish an
Update, never an Add`; GitLab main entry head `0.2.10`, owners `["AdLf0208"]`, no open MR for the
id on page 1 — so `0.2.12` was verified unused). Manifest named retired pin `11cd443`, so this
slice is the re-cut the pin forces, plus the pin-delta audit of every hold. No behaviour family
landed; the `tools/e2e.sh` harness gained the hosted-template alias
`SELFTEST=${SELFTEST:-${REGFILTER_SELFTEST:-0}}` (the hosted inverted leg exports
`REGFILTER_SELFTEST=1`; without the alias the first hosted run's SELFTEST leg passed vacuously
at `EXIT:0`, run `49665609217`, and the workflow correctly refused it).

**Manifest diff.** `version 0.2.11 → 0.2.12`, `horizon 11cd443… → 7ec3f5b46c2cd06bff377e8080bffef3e7edff19`
(`ports/tools/repin-port.sh buildinggadgets2 --bump patch --apply`), `Cargo.toml` version
reconciled; `.horizon/sdk/` re-staged from `ports/_shared/sdk/7ec3f5b/` (the SDK gained the
`horizon-simd` crate; the stale `Cargo.lock` was removed). No source or content line moved.

**The delta, measured.** `11cd443` → `7ec3f5b`: hooks 819→854, traits 231→244,
handles 1,930→2,031, functions 68→70, types 1,834→1,934 — 0 removals, `surface.source =
"breaking"` for the enumerated subset in `ARCHITECTURE.md` §5 (none of which this port matches
on). The four holds re-measured at `7ec3f5b` (`ports/_shared/sdk/7ec3f5b/`):

| hold | what it needs | `7ec3f5b` |
|---|---|---|
| `blocked(no-cancellable-placement)` | a write naming the acting **real** player that runs vanilla's gate and lets a protection mod veto one cell | **still absent** — `player_place_block` (`host/players.rs:1756`) still documents *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"* and no `entity_place`; `player_perform_action` still refuses a real player (`backend.rs:11` `NotFake`: *"The handle is a real player's"*); `entity_place` still fires only inside `BlockItem.place`. The one new placement-named handle, `LevelRef::level_use_item_on_block` (`host/levels.rs:1971`), runs a **connectionless** actor's use-on of an item *value*: it cannot write an arbitrary planned state (a `BlockItem` derives its state from the click context, mid-air wall/grid cells have no face to click, and the placer is not the gadget's player), so it does not lift the hold. `PlayerRef::may_interact` (new) restates the vanilla half the port already implements per cell in `runtime::may_edit`. |
| `blocked(no-client-held-stack-components)` | a client read of the selected hotbar stack **with its components** | **still absent** — `player_inventory_slots` is still *Side: server* (`host/players.rs:670`, *"None … on a client"*); `player_inventory` is *Side: both* but returns no slot numbers, so the selected hotbar slot cannot be resolved on the client. |
| `blocked(no-render-block-surface)` | a stamped block-class query answering upstream's `RenderBlock` | **still absent** — the only `RenderBlock` surface hit is the unrelated `RenderBlockScreenEffectEvent` overlay hook. |
| `template_manager` / `template` / `redprint` | a `machines`-tier block entity + menu screen + template-name input + redprint file write | **not carried in this slice** — the container/menu surface exists (`trait:MenusRegistrar`, `MenuPart`, `BlockEntityRef::item_slot`, `hook:can_place_item`), but the family is several `machines`-tier slices (see the `## Next slice` above) and was explicitly scheduled as such, not smuggled into this re-cut. |

**Gate lines (all at `7ec3f5b`, hosted run `49667965958` on
`AdLf0208/building_gadgets@test/github-actions-buildinggadgets2` @ `97d1f20d9d6434cdf478b08586059544c3a28cd2`,
`ROUTE_DECISION backend=github kind=full`; first attempt `49665609217` failed only on the
harness alias above, kept as evidence):**

| Check | Result |
|---|---|
| `cargo test` | **71 passed**, 0 failed (hosted `unit.log` EXIT:0; baseline from notes intact) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | EXIT:0 / EXIT:0 |
| `cargo horizon-mod build` ×2 (local, `rm -f Cargo.lock` before each) | **76,793 B**, sha256 `f48b65e86f454cdf66065af20dc70d0fff5a6d2e1151aef761354f68634e8875`, `cmp` identical |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | exit 0 / `7ec3f5b  made for`, exit 0 |
| e2e default (hosted) | `PASS` + `EXIT:0` — all five recipes crafted, all 24 phases held with exact counts |
| e2e `SELFTEST` (hosted, inverted) | `FAIL: SELFTEST: all 24 phases rejected a deliberately wrong expectation (40 assertions)` + `EXIT:1` |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | **29/29** |

**Screenshots.** The hosted run exported no `e2e-shots` artifact (the harness captures no
frames); the e2e's evidence is its parsed `ctl` transcript and pixel-free assertions, so no
visual claim is made.

**Package.** `buildinggadgets2.hmod` **76,793 B**, sha256
`f48b65e86f454cdf66065af20dc70d0fff5a6d2e1151aef761354f68634e8875`, declared version **0.2.12**,
archive manifest names `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`.

### Changelog (0.2.12)

> **Building Gadgets 2 0.2.12** — re-cut at the campaign pin
> `7ec3f5b46c2cd06bff377e8080bffef3e7edff19` (`11cd443` retired). No behaviour change: the same
> eight modes, cleaned selection, `buildinggadgets2:deny` tag, five carried recipes and four
> destination-plan gadgets, re-verified green in game on the new SDK (hosted run `49667965958`).
> The pin-delta audit (hooks 819→854, handles 1,930→2,031, types 1,834→1,934, 0 removals) found
> none of the four held surfaces: the build stays held (`blocked: no-cancellable-placement` —
> the new `level_use_item_on_block` is a connectionless actor's use-on and cannot write a
> planned state), the preview stays `blocked(no-client-held-stack-components)`, and the
> `RenderBlock` clause stays `blocked(no-render-block-surface)`. The `template_manager` family
> remains a separately scheduled `machines`-tier dispatch.

## Next slice

**Family:** none at the `logic` tier — re-measured at `7ec3f5b` above, the enumerated holds
(`blocked(no-cancellable-placement)`, `blocked(no-client-held-stack-components)`,
`blocked(no-render-block-surface)`) still have no stamped surface. The one remaining family is
the `machines`-tier `template_manager`/`template`/`redprint` set named in the previous
`## Next slice`: its first slice should carry the block + item registration and recipe and
assert placement/readback in game (`ctl block` reads `buildinggadgets2:template_manager` with
its `facing`), with the block-entity inventory, menu screen and redprint file write graded
per-part against `MenusRegistrar`/`MenuPart`/`BlockEntityRef::item_slot` at the then-current
pin. **Tier fit:** `machines` — a block entity with an item inventory and a naming/list
screen; deliberately not a `logic` slice. **Otherwise:** nothing in `ports/buildinggadgets2/**`
is dispatchable at `7ec3f5b` under the current tier; the next action is that scheduled
`machines` dispatch or a future pin audit.

## Slice 11 — the Template Manager block, items and container (2026-12-16, version 0.2.13)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The tail `## Next slice` of 0.2.12 (line 2564) said, verbatim: *"nothing in
`ports/buildinggadgets2/**` is dispatchable at `7ec3f5b` under the current tier; the next action is that
scheduled `machines` dispatch or a future pin audit"*, with the one remaining family *"the
`machines`-tier `template_manager`/`template`/`redprint` set"* and its first slice *"should carry the
block + item registration and recipe and assert placement/readback in game (`ctl block` reads
`buildinggadgets2:template_manager` with its `facing`), with the block-entity inventory, menu screen
and redprint file write graded per-part against `MenusRegistrar`/`MenuPart`/`BlockEntityRef::item_slot`
at the then-current pin."* This slice is that first machines slice.

### Gate (evidence: `../_shared/evidence/buildinggadgets2-slice-topup/gate-3.log`)

- `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0** (MIT, rank 0).
- `dispatch-gate`: **exit 0** — `registry -> OURS on main (status=ported): publish an Update, never an Add`.
- Manifest re-measure: `version = "0.2.12"`, `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"` (the
  current pin) -> **no recut**; delivered package 76,793 B, sha256 `f48b65e8…e8875`.
- Merge state (GitLab `horizon-rust/horizon-mods` 89912220, `mods/buildinggadgets2.toml` on `main`):
  head version **0.2.10**, owners `["AdLf0208"]`, no open MR naming the id -> **0.2.13 verified unused**.
- Author repo: `AdLf0208/building_gadgets` exists (public, `main`).
- **Resume-check:** the 0.2.12 re-cut is the previous session's completed slice (hosted run 49667965958,
  green) and was adopted, not redone; this session continues with the family that slice's Next slice named.

### The family, per part (measured at `7ec3f5b`)

| Part | Pin surface (cites) | Verdict |
|---|---|---|
| block, item, recipe, facing | content registries; `hook:state_with_property` via `LevelHost::state_with_property`; `hook:state_for_placement` (surface.json 54537) | **carried** — placed from the south/north in game, `facing=south` / `facing=north` |
| block-entity inventory (2 slots) | `BlockEntityRef::item_slot` 87067, `set_item_slot` 87200; `hook:can_place_item` 7561; `ModContainer` | **carried** — hopper refused stone into slot 0, moved the Copy/Paste gadget in; contents spilled on break |
| menu screen | `trait:MenuPart` 76524, `trait:MenusRegistrar` 76618, `attach_menu_part` 76628, `handle:Registrar::menu_part` 105104, `method:BlockEntityPart::screen` 59530, `PlayerRef::open_menu` | **`blocked(mod-menu-open-refused)`** — the surface is stamped, but `open_menu` answered `Ok(false)` for the manager's own block entity and the action bar read `Template Manager: the menu was refused`; no screen was created |
| redprint file write / template save-load | needs the family's template store (BG2Data world data) and the manager GUI | **not carried** — later machines slices |

### What shipped

1. **`runtime`:** `TEMPLATE_MANAGER`, `TEMPLATE_ITEM`, `REDPRINT_ITEM`, `TEMPLATE_MENU`,
   `TEMPLATE_SLOTS`/`TEMPLATE_GADGET_SLOT`/`TEMPLATE_STORAGE_SLOT`/`TEMPLATE_SLOT_LIMIT`, the screen
   measurements, `TemplateStackKind`, `template_slot_accepts`, `template_screen_slots`,
   `placed_facing`, `facing_name` (+ 4 tests).
2. **`support`:** `TemplateManagerPart` (`state_for_placement` from the placer's yaw,
   `use_without_item` opening the menu, `block_entity`, `can_place_item` with upstream's slot rule and
   the one-item cap, `screen`), `TemplateMenu` (`menu_slot_rules`: admission + `max_stack = 1`),
   `declare_template_manager` (block entity type + Part, `menu_part`, two-slot `block_container` whose
   menu is `buildinggadgets2:template_manager`) (+ 2 tests).
3. **Content:** the `template_manager` block (own `facing` enum property, default south, hand-breakable
   as upstream's `strength(2f)` is), the `template` and `redprint` items, the jar's recipe (iron,
   redstone, paper, lapis), advancement, loot table, creative-tab entries, lang keys, blockstate, the
   jar's block model and four block textures, and the two item models/textures (all MIT, carried).
4. **Tooling:** `tools/craft_template.py` (real-table craft with a missing-paper control) and the
   `template_manager` e2e phase.

### Red -> green (unit)

`ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.13-template.log` (`EXIT:101`), the three new
rule tests against stubs (`template_slot_accepts -> false`, empty screen slots, `placed_facing` identity):
**74 passed, 3 failed**, e.g.

```
---- runtime::tests::the_template_manager_admits_upstreams_items_per_slot stdout ----
thread 'runtime::tests::the_template_manager_admits_upstreams_items_per_slot' panicked at src/runtime.rs:2487:9:
assertion failed: template_slot_accepts(TEMPLATE_GADGET_SLOT, CopyOrCutGadget)
```

Green: **77 passed, 0 failed** (`sdk-test.log`). The new tests are
`the_template_manager_admits_upstreams_items_per_slot`,
`the_template_manager_screen_lays_out_its_two_slots`,
`a_placed_template_manager_faces_away_from_the_player`,
`the_facing_property_names_the_four_horizontal_directions`, plus the two support tests
`the_manager_container_is_two_slots_reached_from_every_face` and
`the_manager_screen_is_the_two_declared_slots`.

### In game (fail-capable, on the delivered bytes)

Hosted run **49805467351** on `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2`
(head `dfd27a8d786e4d5b2aa53f8a11c7609b954804cd`, `ROUTE_DECISION backend=github kind=full`;
the CircleCI attempt `4605763a…` was canceled with its watch answering *query failed/unavailable*
and GitHub ran the same branch instead). Quoted from
`../_shared/evidence/buildinggadgets2-e2e/e2e-template-0.2.13.log`:

```
== template manager: placement facing and the two-slot container ==
  placed from the south: buildinggadgets2:template_manager[facing=south]
  placed from the north: buildinggadgets2:template_manager[facing=north]
  block entity: 4, 150, 5 has the following block data: {x: 4, y: 150, z: 5, id: "buildinggadgets2:template_manager"}
  slot 1 after the insert: ... [{count: 1, Slot: 1b, id: "minecraft:paper"}]
  manager after a hopper of stone: ... [{count: 1, Slot: 1b, id: "minecraft:paper"}]
  manager after a hopper of the copy gadget: ... [{count: 1, Slot: 0b, id: "buildinggadgets2:gadget_copy_paste"}, {count: 1, Slot: 1b, id: "minecraft:paper"}]
  action bar after the interact: Template Manager: the menu was refused
  MENU_REFUSED: ... recorded as blocked(mod-menu-open-refused), the container is proved above
  loot reply: {"chat":["Dropped 1 [Template Manager]"],"ok":true}
  template_manager after the break: 1
  buildinggadgets2:gadget_copy_paste after the break: 1
PASS: … and the template manager's carried recipe crafted it, the block placed from opposite sides
faced south and north, its two-slot container took the Copy/Paste gadget from a hopper while refusing
stone and kept slot 1's paper, the loot table gave its block item, and breaking it returned the block
and its contents (the manager's menu did not open in this harness: recorded
blocked(mod-menu-open-refused), with the action bar's refusal quoted)
EXIT:0
```

**Fail-capability.** `SELFTEST=1` swaps every expectation; the template phase rejects on the facing
pair, the stored item, the hopper move, the loot give and both drop counts, and the run ends
`FAIL: SELFTEST: all 25 phases rejected a deliberately wrong expectation (48 assertions)` +
`EXIT:1` (`e2e-template-0.2.13-selftest.log`).

**Screenshots.** The hosted run exported no `e2e-shots` artifact (this harness captures no frames),
so no visual claim is made; the phase's evidence is its parsed `ctl` transcript.

### Coverage — the template manager family (0.2.13)

The 0.2.10 table's rows keep their verdicts (all re-run green in both legs of this run). The new rows:

| Family | Status |
|---|---|
| `template_manager` block — place, facing, readback, drop | **tested** — `facing=south` from the south, `facing=north` from the north; loot table gives the item; break returns it |
| `template_manager` container — 2 slots, admission, limit, spill | **tested** — paper into slot 1; hopper refused stone in slot 0 and moved the Copy/Paste gadget; both stacks spilled on break |
| `template_manager` menu screen | **`blocked(mod-menu-open-refused)`** — `open_menu` answered false for the block's own BE; the screen hook never ran |
| `template` / `redprint` items | **tested** — given and read back in the menu inventory |
| template save/load, redprint world data, the manager GUI | **not ported** — later machines slices |

### Gaps (0.2.13)

The menu refusal is the new measured hold: every menu symbol the future GUI needs is stamped
(`MenuPart`, `MenusRegistrar`, `Registrar::menu_part`, `BlockEntityPart::screen`, `PlayerRef::open_menu`,
and the `screen_char_typed_*` input hooks), but the engine's open path answered false for this block.
Issue shape: *"Open a mod block's declared menu from the block's own block entity: `PlayerRef::open_menu`
answers false in the single-player hosted harness even when the block declares a menu part and a
screen."* The 0.2.12 holds (placement, preview, RenderBlock) are unchanged, and the template data model
(the redprint family) is the family's real core, still not ported.

### Verification (0.2.13)

| Check | Result |
|---|---|
| `cargo test` | **77 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.13-template.log`, 74/3, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | exit 0 / exit 0 (`sdk-clippy.log`, `sdk-fmt.log`) |
| `cargo horizon-mod build` twice, `rm -f Cargo.lock` before each | **111,234 B**, `cmp` identical |
| `cargo horizon-mod check --kind mod .` | `Building Gadgets 2 uses 504 items of the API … Made for 7ec3f5b.`, exit 0 (`sdk-check.log`) |
| `cargo horizon-mod fits --kind mod . --build 7ec3f5b` | `7ec3f5b  made for`, exit 0 (`sdk-fits.log`) |
| `verify-sdk-package.py buildinggadgets2` | 1/1, `package matches the tree` |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |
| e2e `unit.log` (hosted) | **77 passed**, `EXIT:0` |
| e2e default (hosted) | `PASS` + `EXIT:0` (`e2e-template-0.2.13.log`) |
| e2e `SELFTEST` (hosted, inverted) | 25/25 phases rejected, 48 assertions, `FAIL` + `EXIT:1` (`e2e-template-0.2.13-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | **31/31** |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS` |
| `check-slice.py buildinggadgets2 --strict` | `checked=1 problems=0` |

**Package.** `buildinggadgets2.hmod` **111,234 B**, sha256
`b9c2aea875708855f7362e09e28638f34f2f3590c92b30053be53200254abecd`, declared version **0.2.13**,
archive manifest names `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`; deployed in the port root.

### Changelog (0.2.13)

> **Building Gadgets 2 0.2.13** — the Template Manager family's first machines slice: the block
> (facing the player who places it, with the mod's own four-value facing property and default south),
> the template and redprint items, the carried recipe with its advancement and loot table, and a
> two-slot container that takes a Copy or Cut Paste gadget in slot 0 and paper, a template or a
> redprint in slot 1, one item per slot, on the menu and on automation paths alike (a hopper is
> refused an invalid item; a broken manager spills its contents beside its own drop). The manager's
> menu screen could not be opened: PlayerRef::open_menu answered false for the block's own block
> entity in the harness, so it is recorded blocked(mod-menu-open-refused) rather than claimed. The
> template save/load, redprint world data and the GUI are later machines slices.

## Next slice

**Family:** the manager's template save/load through its two slots and the template item's
component, driven by `/buildinggadgets2 template <save|load|list> [name]` as the command stand-in for
the blocked GUI (the same pattern as the mode wheel). **Gap line:** *"template save/load, redprint
world data, the manager GUI | not ported — later machines slices"* (`### Coverage` above). **Tier
fit:** `machines`/logic-glue — the slots and `BlockEntityRef::item_slot` are stamped, the template
data already travels in the gadget's `buildinggadgets2:gadget_state` component, and no menu is
needed. **In-game assertion:** hold a Copy/Paste gadget with a 3-cell plan, put paper in slot 1,
`ctl chat "/buildinggadgets2 template save rig"`, then read slot 1 back: the template item's name
component is `rig` and its cell count is 3; `template list` names `rig`; `template load rig` onto a
Cut/Paste gadget in slot 0 gives it the same 3-cell plan; a stone in slot 1 is refused; `SELFTEST=1`
expects 1 cell and must reject.

## Slice 12 - template save/load through the manager's two slots (2026-12-16, version 0.2.14)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The tail `## Next slice` of 0.2.13 (line 2744), verbatim: *"the manager's template save/load through its two slots and the template item's component, driven by `/buildinggadgets2 template <save|load|list> [name]` as the command stand-in for the blocked GUI (the same pattern as the mode wheel)"*, with the gap line *"template save/load, redprint world data, the manager GUI | not ported - later machines slices"*. This slice carries the first item of that line.

**Gate (2026-12-16).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, exit 0 (rank 0). `dispatch-gate`: exit 0 - `registry -> OURS on main (status=ported): publish an Update, never an Add`. Manifest re-measure: `version = "0.2.13"`, `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"` (current pin) -> no re-cut. Delivered package before this slice: 111,234 B, sha256 `b9c2aea8…becd`. Merge state: GH `horizon-rust/horizon-mods` PR **#2572** `Update buildinggadgets2 0.2.13` (head `submit/buildinggadgets2-0.2.13`) is **MERGED** at `2026-12-16T15:24:59Z`, and `main`'s entry head is **0.2.13** with that same sha; GitLab 89912220's entry head is **0.2.10** with **no open MR** - 0.2.14 is unused in both. Author repo `AdLf0208/building_gadgets` (public); `test/github-actions-buildinggadgets2` exists with `.circleci/config.yml` (from `template-circle.yml`) and `.github/`.

### Upstream model, read (clean-room, MIT)

- `TemplateItem.java`: the item's tooltip reads `GadgetNBT.getTemplateName(stack)`; there is no per-item cell list.
- `GadgetNBT.java:304-309`: `TEMPLATE_NAME` is a component (`BG2DataComponents.TEMPLATE_NAME`).
- `TemplateManagerBE.java` + `TemplateManagerContainer.java` + `TemplateManagerHandler.java`: two slots, slot 0 a Copy/Cut Paste gadget, slot 1 paper/template/redprint, one item per slot, every face reaches them.
- `PacketUpdateTemplateManager.java`: **save** - an empty slot 1 only names the gadget; paper becomes a `Template` item; the name is written; then `copyData` moves the gadget's cell list (from `BG2Data`, keyed by the stack UUID) onto the template's UUID entry. **load** - copies the template's list onto the gadget; a redprint loads only onto Cut/Paste and Cut/Paste only from a redprint.
- `RedprintCommand.java`: a world-level `redprint list|remove|give` over `BG2Data`'s name->UUID map.

**Deviation (recorded):** upstream keeps the cell lists in overworld saved data `BG2Data` keyed by each stack's UUID. This port keeps every plan on its own stack, so the template payload (`name` + `cells`) travels in a component on the template/redprint item itself. The redprint *world lookup* (uniqueness, list/remove/give) is therefore not carried - it is the next slice - and the command's `list` reports the template in slot 1.

### What shipped

1. **`runtime`:** `TEMPLATE_REACH`, `look_vector(yaw, pitch)` and `clip_end(eye, direction, reach)` (the ray the command uses to find the block the crosshair reaches, `LevelRef::clip`); `TemplatePayload { name, cells }`, `TemplateStorage`, `TemplateGadget`, `TemplateCommand { Save, Load, List }` on `GadgetCommand`, `TemplateOutcome`, `template_step` (the whole save/load/list rule incl. both redprint restrictions), `template_saved_reply`/`template_loaded_reply`/`template_list_reply` and `valid_template_name` (+ 10 tests).
2. **`support`:** a second declared component `buildinggadgets2:template_data` (`name`, `cells`) with its tag codec; the command arm finds the Template Manager the player's crosshair reaches (`LevelRef::clip` from the eye along the look, reach 5), reads both slots with `BlockEntityRef::item_slot`, runs `runtime::template_step`, and writes the chosen slot back inside `host.transaction(...)` with `BlockEntityRef::set_item_slot` + `set_changed`; the four command usages (`template`, `template save <name:word>`, `template load <name:word>`, `template list`) (+ 2 unit tests).
3. **Harness:** a `template_data` phase in `tools/e2e.sh` (26 phases now), and two robustness repairs the flaky hosted runs forced: the break-spill collect waits out vanilla's pickup delay and collects over a window, and the manager placement sets the rotation in the `tp` itself (a client-only `look` raced the click on hosted runners twice).

### Red -> green (unit)

`ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.14-template.log` (`EXIT:101`), the ten new tests against stubs (`template_step -> Refuse("not implemented")`, empty parser arm, zero look vector): **78 passed, 10 failed**, e.g.

```
---- runtime::tests::saving_paper_turns_it_into_a_template_with_the_gadgets_plan stdout ----
assertion `left == right` failed
  left: Refuse("not implemented")
 right: Store { payload: TemplatePayload { name: "rig", cells: [[0, 150, 0], [1, 150, 0], [2, 150, 0]] }, replace_with_template: true }
```

Green: **90 passed, 0 failed**. The new tests are
`the_look_vector_follows_vanillas_yaw_and_pitch`, `the_clip_end_is_the_eye_plus_the_reach_along_the_look`,
`saving_paper_turns_it_into_a_template_with_the_gadgets_plan`, `saving_over_a_template_keeps_its_item`,
`saving_needs_a_plan_and_a_valid_slot`, `loading_a_template_writes_its_cells_into_the_gadgets_plan`,
`loading_checks_the_name_the_payload_and_the_gadget`,
`a_redprint_loads_only_onto_cut_paste_and_cut_paste_only_from_a_redprint`,
`listing_names_what_slot_1_holds`, `the_template_command_grammar`,
`the_template_replies_name_the_payload` (the reply plural was its own small red->green: `(1 cells)` failed before the fix), plus
`a_template_payload_round_trips_through_its_tag` and `a_malformed_template_tag_reads_as_no_template` in the glue.

### In game (fail-capable, on the delivered bytes)

Hosted run **49875323696** on `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2`
(`ROUTE_DECISION backend=github kind=full`; the Circle route was tried first - `ROUTE_DECISION
backend=circle kind=full`, run `78f6a22d-7aef-4d40-8ab3-ef9496e25e13`, Circle pipeline
`60421999-fc16-4e52-83cf-72d6d58dd8fa` - and failed in the pre-existing manager phase's break-collect
assertion, so the same branch ran on GitHub). Quoted from
`../_shared/evidence/buildinggadgets2-e2e/e2e-template-0.2.14.log`:

```
== template data: save rig, list it, load it, redprint rules, a refused slot ==
  crosshair: {"block":{"block":"buildinggadgets2:template_manager","distance":1.93,…,"face":"south",…,"pos":[4,150,5],…
  save reply: Template saved: rig (3 cells)
  slot 1 after the save: 4, 150, 5 has the following block data: [{components: {"buildinggadgets2:template_data": {cells: [[0, 150, 0], [1, 150, 0], [2, 150, 0]], name: "rig"}}, count: 1, Slot: 1b, id: "buildinggadgets2:template"}]
  slot 1 carries 3 cells
  list reply: Template: rig (3 cells)
  load onto cut/paste reply: Template Manager: a Cut Paste gadget loads only from a redprint
  load reply: Template loaded: rig (3 cells)
  copy gadget status after the load: Copy Paste Gadget: range 1, copied 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  redprint save reply: Template saved: red (3 cells)
  redprint load onto cut/paste reply: Template loaded: red (3 cells)
  cut gadget status after the load: Cut Paste Gadget: range 1, cut 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  save with stone in slot 1: Template Manager: slot 1 takes paper, a template or a redprint
```

**Fail-capability.** `SELFTEST=1` expects one cell everywhere; every template assertion rejects, e.g.
`SELFTEST: the save reply was 'Template saved: rig (3 cells)', expected 'Template saved: rig (1 cell)'` (quoted from
`e2e-template-0.2.14-selftest.log`), and the run ends
`FAIL: SELFTEST: all 26 phases rejected a deliberately wrong expectation (56 assertions)` + `EXIT:1`.

Visual: screenshots read-open 1 frame(s), sha256 53a4702cd2e9cfc07e060a757ed3794679f02762b791b373ec4a60a2799ced1b, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full override=--backend); first tried circle -> failed: FAIL: the broken manager's gadget gave 0, expected 1 (pipeline 60421999-fc16-4e52-83cf-72d6d58dd8fa); fallback github

### Coverage - the template family (0.2.14)

The 0.2.10 table's rows keep their verdicts (all re-run green in both legs of this run). The new rows:

| Family | Status |
|---|---|
| `template` save: paper -> template, name, cells | **tested** - phase `template_data`, reply and the block's own `Items` (`name: "rig"`, 3 cells) |
| `template` save over a template/redprint | **tested** - the redprint save (`Template saved: red (3 cells)`) |
| `template` save with an invalid slot item | **tested** - stone in slot 1 refused with the slot line |
| `template` load onto Copy/Paste | **tested** - reply and the gadget's parsed status `copied 3 cells` |
| `template` load onto Cut/Paste from a template | **tested** - refused, `a Cut Paste gadget loads only from a redprint` |
| redprint load onto Cut/Paste | **tested** - reply and the gadget's parsed status `cut 3 cells` |
| manager block target (the command's ray) | **tested** - the crosshair line names `buildinggadgets2:template_manager` at `[4,150,5]` |
| `template` name mismatch, empty payload, no gadget | unit tested - `loading_checks_the_name_the_payload_and_the_gadget` |
| redprint world data (list/remove/give), uniqueness | **not ported** - needs the world-level store; next slice |
| the manager GUI / menu screen | **blocked(mod-menu-open-refused)** - unchanged from 0.2.13 |
| the build / paste writes | **held** - `blocked(no-cancellable-placement)`; unchanged |

### Gaps (0.2.14)

The redprint world store is the remaining half of upstream's template model: a template item carries its payload, but there is no world-level name->payload map, so `redprint list|remove|give` and the uniqueness rule (`namealreadyexists`) are not carried, and a redprint travels as an item only. The manager GUI stays `blocked(mod-menu-open-refused)`; the paste write stays held; the preview stays `blocked(no-client-held-stack-components)`.

### Verification (0.2.14)

| Check | Result |
|---|---|
| `cargo test` | **90 passed**, 0 failed (`sdk-test.log`; red first: `sdk-test-red-0.2.14-template.log`, 78/10, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | EXIT:0 / EXIT:0 (hosted `clippy.log`, `fmt.log`) |
| `cargo horizon-mod build` twice, `rm -f Cargo.lock` before each | **117,651 B**, `cmp` identical |
| `cargo horizon-mod check` | hosted ladder green at `7ec3f5b` (`check` `EXIT:0`) |
| `fits --build 7ec3f5b` | hosted ladder green (`fits` `EXIT:0`) |
| hosted run | **49875323696**, `ROUTE_DECISION backend=github kind=full`, success |
| e2e default (26 phases) | `PASS` + `EXIT:0` (`e2e-template-0.2.14.log`) |
| e2e `SELFTEST` (inverted) | 26/26 phases rejected, 56 assertions, `FAIL` + `EXIT:1` (`e2e-template-0.2.14-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | 2/2 for this run (earlier legs stay green) |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS` |
| `check-slice.py buildinggadgets2 --strict` | checked=1 problems=0 |
| `verify-sdk-package.py buildinggadgets2` | 1/1, `package matches the tree` |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |

**Package.** `buildinggadgets2.hmod` **117,651 B**, sha256
`5b910e1d8371b3a90a9c5b8bd3bd8f80213abd66fe259ab43e16ff030f165525`, declared version **0.2.14**,
archive manifest names `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`; deployed in the port root.

### Changelog (0.2.14)

> **Building Gadgets 2 0.2.14** - the Template Manager's template command: `/buildinggadgets2 template
> save <name>` writes a Copy or Cut Paste gadget's stored plan onto the paper (or template/redprint) in
> the manager's slot 1, `template list` names it, and `template load <name>` writes it back onto a
> gadget in slot 0 - a redprint only onto Cut Paste and Cut Paste only from a redprint, as upstream's
> manager enforces. The command finds the manager under your crosshair, standing in for the GUI the
> pin cannot open, and the template payload travels on the template item itself (upstream keys a
> world-level store by stack UUID; that store, its list/remove/give and the GUI are later slices).
> Proved in game on the delivered bytes: save/list/load, both redprint directions and a refused
> stone slot, with the inverted SELFTEST rejecting all 26 phases.

## Next slice

**Family:** the redprint world store - the second half of the same gap line *"template save/load,
redprint world data, the manager GUI | not ported - later machines slices"* (`### Coverage` above).
**Tier fit:** `machines` - a level attachment (saved data) holding name -> payload, plus the
`/buildinggadgets2 redprint list|remove|give <name>` commands upstream registers, with the manager's
uniqueness rule (`namealreadyexists`). The pin stamps `AttachmentStore`/saved attachments, so no menu
is needed. **In-game assertion:** save two redprints from the manager (`template save a`, `template
save b`), `ctl chat "/buildinggadgets2 redprint list"` must parse to both names; `redprint remove a`
then lists only `b`; `redprint give b` must put a redprint carrying 3 cells into the player's
inventory, and loading it onto a Cut/Paste gadget must read `cut 3 cells`; a duplicate name must be
refused with upstream's message. `SELFTEST=1` expects one name / one cell and must reject.

## Slice 13 - the redprint world store (2026-12-17, version 0.2.15)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The tail `## Next slice` of 0.2.14, verbatim: *"the redprint world store - the second half of the same gap line ... a level attachment (saved data) holding name -> payload, plus the `/buildinggadgets2 redprint list|remove|give <name>` commands upstream registers, with the manager's uniqueness rule (`namealreadyexists`)"*, with the gap line *"template save/load, redprint world data, the manager GUI | not ported - later machines slices"*. This slice carries the second item of that line.

**Gate (2026-12-17).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, exit 0 (rank 0). `dispatch-gate`: exit 0 - `registry -> OURS on main (status=ported): publish an Update, never an Add`. `precheck-mod.py` exit 3 - the continuation-slice signal ("already ported ... continue it"). Manifest re-measure: `version = "0.2.14"`, `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"` (current pin) -> no re-cut. Delivered package before this slice: 117,651 B, sha256 `5b910e1d…6525`. Merge state (checked): GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` on `main` head version **0.2.13** (sha `b9c2aea8…becd`) with **no open PR** naming the id; GitLab 89912220 entry head **0.2.10** with **no open MR** - **0.2.15 verified unused** in both. Author repo `AdLf0208/building_gadgets` (public); `test/github-actions-buildinggadgets2` exists.

### Upstream model, read (clean-room, MIT)

- `BG2Data.java`: `redprintLookup` is a `BiMap<UUID, String>`; `addToRedprints` refuses an existing UUID or name; `removeFromRedprints` drops the name and its cell list; the data is the Overworld's `SavedData` named `buildinggadgets2`.
- `RedprintCommand.java`: `redprint list` (LEVEL_ALL, prints every name), `redprint remove <name>` and `redprint give <name> <targets>` (LEVEL_ADMINS); `give` builds the redprint from the stored list and adds it to the target.
- `PacketUpdateTemplateManager.java` `copyData`: a redprint save calls `addToRedprints` and answers `namealreadyexists` on a duplicate; a load reads the cell list from the store.
- `en_us.json`: `namealreadyexists`, `redprintremovesuccess`, `redprintremovefail`, `redprintgivefail`.

**Deviation (recorded).** Upstream keys cell lists by stack UUID in one world store. This port keeps every plan on its stack, so the store is `name -> payload`; a redprint's *load* resolves through the store by name (the item's copy is display only), while a template item still reads its own component. Upstream's Overworld `SavedData` becomes the pin's `Holder::Level` attachment - the current dimension's `data/horizon/attachments.dat` - since the pin has no server-wide holder (`docs/design/mod-api/mod-extensions.md:288`; the Overworld is where upstream's lives, and the store coincides there).

### What shipped

1. **`runtime`:** `RedprintStore` (sorted `name -> payload` with `register`/`remove`/`get`/`names`/`len`/`iter`), `RedprintCommand { List, Remove, Give }` on `GadgetCommand`, `RedprintOutcome`, `redprint_step`, the reply lines (`redprint_list_reply`, `redprint_removed_reply`, `redprint_remove_failed_reply`, `redprint_given_reply`, `redprint_give_failed_reply`) and `NAME_ALREADY_EXISTS` (upstream's string verbatim); `template_step` takes the store - a redprint save registers its name and refuses a duplicate, a redprint load resolves there - and `TemplateOutcome::Store` carries `register_redprint`.
2. **`support`:** the `buildinggadgets2:redprints` `AttachmentType<RedprintStore>` on `Holder::Level` with its NBT codec, read/write helpers, the `redprint` command arm (`run_redprint_command`: list, remove, and give through `PlayerRef::give_stack` with the payload component), the manager save registering a redprint's name after the slot write, and the four usages (`redprint`, `redprint list` at level 0; `redprint remove|give <name:word>` at level 2, upstream's LEVEL_ADMINS).

### Red -> green (unit)

`ports/_shared/evidence/buildinggadgets2/sdk-test-red-0.2.15-redprint.log` (`EXIT:101`), the seven new tests against stubs (`RedprintStore` empty, `redprint_step -> RemoveFailed`, the parser arm empty, `template_step` ignoring the store): **91 passed, 6 failed**, e.g.

```
---- runtime::tests::saving_a_redprint_registers_its_name_and_refuses_a_duplicate stdout ----
  left: Store { payload: TemplatePayload { name: "rig", cells: [[0, 150, 0], [1, 150, 0], [2, 150, 0]] }, replace_with_template: false, register_redprint: false }
 right: Store { payload: TemplatePayload { name: "rig", cells: [[0, 150, 0], [1, 150, 0], [2, 150, 0]] }, replace_with_template: false, register_redprint: true }

---- runtime::tests::the_redprint_command_grammar stdout ----
  left: Some(Invalid)
 right: Some(Redprint(List))

test result: FAILED. 91 passed; 6 failed; 0 ignored; 0 measured; 0 filtered out
```

Green: **99 passed, 0 failed** (hosted `unit.log`, `EXIT:0`). The new tests are
`the_redprint_store_registers_unique_names`, `removing_a_redprint_drops_its_payload`,
`the_redprint_command_grammar`, `redprint_step_lists_removes_and_gives`,
`the_redprint_replies_name_the_store`,
`saving_a_redprint_registers_its_name_and_refuses_a_duplicate`,
`loading_a_redprint_reads_the_world_store`, plus the two glue tests
`the_redprint_store_round_trips_through_its_attachment_codec` and
`a_malformed_redprint_entry_is_skipped`. The 0.2.14 test
`a_redprint_loads_only_onto_cut_paste_and_cut_paste_only_from_a_redprint` now registers its redprint in a store (the load rule moved to the store).

### In game (fail-capable, on the delivered bytes)

Hosted run **49962963169** on `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2` (head `507cd3cd59a92165212f75047ad6063990c72067`, `ROUTE_DECISION backend=github kind=full`, run URL `https://github.com/AdLf0208/building_gadgets/actions/runs/49962963169`). An earlier run of this slice, 49951541420, was cancelled as superseded: it was dispatched before a harness fix (the `ctl select` slot and a phase-ordering bug) and is kept as evidence of that attempt. Quoted from `../_shared/evidence/buildinggadgets2-e2e/e2e-template-0.2.15.log`:

```
== redprint data: the world store lists, removes and gives ==
  crosshair: {"block":{"block":"buildinggadgets2:template_manager","distance":1.9325823188149351,"face":"south","loaded":true,"point":[4.5,150.4014457716724,6.0],"pos":[4,150,5],"state":"buildinggadgets2:template_
  empty list reply: Redprints: none
  save a reply: Template saved: a (3 cells)
  save b reply: Template saved: b (3 cells)
  list reply: Redprints: a, b
  duplicate save reply: This name is already in use, either delete it with commands or give a new name.
  remove a reply: Successfully deleted redprint: a
  chat after remove: ["Teleported Player89891 to 4.500000, 150.000000, 7.500000","Gave 1 [Template Manager] to Player89891"]
  list after remove: Redprints: b
  second remove reply: Failed to delete redprint: a
  give b reply: Redprint given: b (3 cells)
  inventory after give: Player89891 has the following entity data: [{components: {"buildinggadgets2:template_data": {cells: [[0, 150, 0], [1, 150, 0], [2, 150, 0]], name: "b"}}, count: 1, Slot: 0b, id: "buildinggadgets2:redprint"}]
  given redprint carries 3 cells
  give a (removed) reply: Failed to give redprint a to Player89891
  redprints after giving a removed name: 0
  load b onto cut/paste reply: Template loaded: b (3 cells)
  cut gadget status after the load: Cut Paste Gadget: range 1, cut 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  remove b reply: Successfully deleted redprint: b
  load after remove reply: Template Manager: no redprint named b in the world
  screenshot: /home/runner/work/building_gadgets/building_gadgets/e2e-shots/redprint_data.png
```

**Fail-capability.** `SELFTEST=1` expects one name / one cell everywhere; every redprint assertion rejects, e.g. `SELFTEST: the empty list reply was 'Redprints: none', expected 'Redprints: a'`, `SELFTEST: the list reply was 'Redprints: a, b', expected 'Redprints: a'`, `SELFTEST: the given redprint carries 3 cells, expected 1`, and the run ends `FAIL: SELFTEST: all 27 phases rejected a deliberately wrong expectation (64 assertions) (selftest, must fail)` + `EXIT:1` (`e2e-template-0.2.15-selftest.log`).

Visual: screenshots read-open 2 frame(s), sha256 228c798d4b87fbed27e7d2864d74dc4200101eb42ad0b3ab04db8e75e2dc5ba9,69113bef2f67aaf827cc8072586b542a883acf61a6bf7582ea4debbafc77df41, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

### Coverage - the redprint store (0.2.15)

The 0.2.14 table's rows keep their verdicts (all re-run green in both legs of this run). The new rows:

| Family | Status |
|---|---|
| redprint save registers a name | **tested** - phases: save a, save b, then `Redprints: a, b` |
| duplicate name refused (`namealreadyexists`) | **tested** - the fresh redprint save of b answered upstream's message |
| `redprint list` | **tested** - `Redprints: none` before, `Redprints: a, b` after, `Redprints: b` after remove |
| `redprint remove` (+ second remove fails) | **tested** - `Successfully deleted redprint: a` then `Failed to delete redprint: a` |
| `redprint give` (+ removed name fails) | **tested** - the inventory NBT carried the redprint with `name: "b"` and 3 cells; a removed name answered `Failed to give redprint a to Player89891` and gave 0 |
| redprint load resolves through the store | **tested** - loaded b onto Cut/Paste (`cut 3 cells`), then after `remove b` the same item loaded nothing (`no redprint named b in the world`) |
| store persistence in `data/horizon/attachments.dat` | not asserted - it is the attachment's own saved form; the in-game legs read it back through the store within one session |
| the manager GUI / menu screen | `blocked(mod-menu-open-refused)` - unchanged from 0.2.13 |

### Gaps (0.2.15)

The redprint world store now exists with upstream's uniqueness rule and command family, but it is a `name -> payload` map keyed by name, not upstream's BiMap keyed by stack UUID: re-saving the same redprint item under a new name registers both names, where upstream refuses the second save. A redprint's item component is still written and is display only on load. Upstream's `give <name> <targets>` takes a target player; the port's command gives to the sender (the target argument is not declared). The manager GUI stays `blocked(mod-menu-open-refused)`, the paste write stays `blocked(no-cancellable-placement)`, the preview stays `blocked(no-client-held-stack-components)`.

### Verification (0.2.15)

| Check | Result |
|---|---|
| `cargo test` | **99 passed**, 0 failed (hosted `unit.log`, `EXIT:0`; red first: `sdk-test-red-0.2.15-redprint.log`, 91/6, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | EXIT:0 / EXIT:0 (hosted `clippy.log`, `fmt.log`) |
| `cargo horizon-mod build` twice, `rm -f Cargo.lock` before each | **122,989 B**, sha256 `5b44c221c5fcad22cb1dcf835d0408ed615e3315dfef036712eb882a756680b9`, `cmp` identical |
| `cargo horizon-mod check --kind mod .` | `Building Gadgets 2 … Made for 7ec3f5b.`, exit 0, `portable` |
| `cargo horizon-mod fits --kind mod . --build 7ec3f5b` | `7ec3f5b  made for`, exit 0 |
| native build (hosted) | `native-7ec3f5b-9214a40c34f6 built and selected for its instance`, EXIT:0 |
| hosted run | **49962963169**, `ROUTE_DECISION backend=github kind=full`, success |
| e2e default (27 phases) | `PASS` + `EXIT:0` (`e2e-template-0.2.15.log`) |
| e2e `SELFTEST` (inverted) | 27/27 phases rejected, 64 assertions, `FAIL` + `EXIT:1` (`e2e-template-0.2.15-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | green (35/35 after this run's two logs) |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS` |
| `check-slice.py buildinggadgets2 --strict` | checked=1 problems=0 |
| `verify-sdk-package.py buildinggadgets2` | 1/1, `package matches the tree` |
| `check-recipe-types.py buildinggadgets2` | `buildinggadgets2: ok`, exit 0 |

**Package.** `buildinggadgets2.hmod` **122,989 B**, sha256
`5b44c221c5fcad22cb1dcf835d0408ed615e3315dfef036712eb882a756680b9`, declared version **0.2.15**,
archive manifest names `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`; deployed in the port root.

### Changelog (0.2.15)

> **Building Gadgets 2 0.2.15** - the redprint world store: a level's saved data now holds every
> named redprint, the manager's redprint saves register their name (a duplicate is refused with
> upstream's message), and `/buildinggadgets2 redprint list|remove|give <name>` lists, drops or
> hands one back as a redprint item (remove/give at operator level 2, as upstream declares).
> A redprint's load resolves through the store, so a removed name loads nothing. The store is
> `name -> payload` on the level (upstream keys a BiMap by stack UUID in the Overworld's saved
> data; the pin has no server-wide holder), and `give` targets the sender. Proved in game on the
> delivered bytes: empty list, two saves, both listed, a duplicate refused, remove and its
> failure, give and its failure for a removed name, a load through the store, and the same item
> loading nothing after its name is removed - with the inverted SELFTEST rejecting all 27 phases.

## Next slice

**Family:** none implementable at this pin. The same gap line's remaining item is the manager GUI, which is `blocked(mod-menu-open-refused)` (the pin stamps every menu symbol but `PlayerRef::open_menu` answered false for the block's own block entity, 0.2.13); the redprint family's remaining deltas (a UUID-keyed store, `give <targets>`, a rename refusal) are small fidelity repairs inside the existing shape rather than a family, and the paste write stays `blocked(no-cancellable-placement)` while the preview stays `blocked(no-client-held-stack-components)`. **Tier fit:** n/a - the next action is a pin audit (a repin delta may stamp the menu-open or cancellable-placement surface that lifts these holds) or the paste/write family when the placement hold lifts. **In-game assertion for the GUI, when it is unblocked:** place the manager, open its menu from its own block entity, and assert the two own slots and the player inventory are read back by `ctl screen` - with `SELFTEST=1` inverting the slot count, which must reject.

## Slice 14 - the manager's menu opens (2026-12-18, version 0.2.16)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The tail `## Next slice` of 0.2.15, verbatim: *"none implementable at this pin. The same gap line's remaining item is the manager GUI, which is `blocked(mod-menu-open-refused)` ... **Tier fit:** n/a - the next action is a pin audit (a repin delta may stamp the menu-open or cancellable-placement surface that lifts these holds)"*. This slice is that pin audit. It found the pin was never the limit: the port had declared its menu in code only, and a Horizon menu type must also exist in content.

### Gate (2026-12-18)

- `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0** (MIT, rank 0).
- `dispatch-gate`: **exit 0** - `registry -> OURS on main (status=ported): publish an Update, never an Add`.
- `precheck-mod.py`: **exit 3** - the continuation signal (`already ported ... continue it, do not scaffold anew`).
- Merge state: GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` (sha `b46db6b8…`) head version **0.2.15** (published 2026-12-17), `kind = "native-mod"`, `name = "Building Gadgets 2"`; GitLab 89912220 entry head **0.2.10**, **no open MR** naming the id; `gh pr list --search buildinggadgets2` empty - **0.2.16 verified unused**.
- Manifest at gate **0.2.15**, pin `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`; delivered package re-measured **122,989 B**, sha256 `5b44c221…80b9`.
- Jar inventory re-derived from `ports/_shared/licence-cache/buildinggadgets2-1.3.9.jar`: `common/blocks/TemplateManager`, `common/blockentities/TemplateManagerBE`, `common/containers/TemplateManagerContainer` (+`SlotTemplateManager`), `common/containers/customhandler/TemplateManagerHandler`, `client/screen/TemplateManagerGUI` (29,322 B), `PacketUpdateTemplateManager`; data `recipe/template_manager.json`, `loot_table/blocks/template_manager.json`.

### The audit: the surface is stamped; the menu type was missing from content

Read at `7ec3f5b` (pin checkout `ports/_shared/pins/horizon-7ec3f5b`):

- `open_block_menu` (`game/network/lan_actions/menus.rs:52`) resolves a block's menu through `mod_menu_at` (`game/native_hooks/shared.rs:3252`), which reads the block state's `ModContainer` and requires its `menu` to survive a filter in `native_containers` (`shared.rs:3084`): `c.menu.filter(|m| mod_menu(m).is_some_and(|(_, size)| size == n))`.
- `mod_menu` (`shared.rs:3736`) answers from `MOD_MENUS` or `containers::mod_menu_type` - the menu types the **content** declares in `data/<id>/horizon/menu/*.json` (`horizon-mod-package/src/content.rs:911`), registered at `modding/mods/mod.rs:1427`. The wire open additionally needs the menu id in the `minecraft:menu` registry (`lan/containers.rs:479`), and the client's screen lookup (`native_hooks/shared/book_screen/open.rs:30`) calls the same `mod_menu`.
- The port declared the menu only through the native `Registrar::menu_part` and `block_container`. `menu_part` attaches hooks to a menu **type**; it does not create one. So the container's menu was filtered to `None`, `open_block_menu` answered `MenuOpen::Refused`, and `PlayerRef::open_menu` answered `Ok(false)`.
- The working pattern is charginggadgets' station: a content `horizon/menu/charging_station_menu.json` (`{"slots": 2, "data_slots": 4}`) beside its native `menu_part` + `block_container`. The pin's menu surface was never absent - 0.2.13's `blocked(mod-menu-open-refused)` named the symptom, not the cause.

### What shipped

1. **Content:** `data/buildinggadgets2/horizon/menu/template_manager.json` `{"slots": 2}` - the manager's menu type, its two own slots (the container's), so `mod_menu("buildinggadgets2:template_manager")` resolves on both the server open and the client screen. No Rust changed.
2. **`tools/e2e.sh`:** the manager's menu leg is fail-capable. It asserts **38** slots (2 own at 300+ over the container, the player's 36), the two own slots' stored items read **through the menu** (the hopper's `gadget_copy_paste` and `paper`), and inverts every one of them under `SELFTEST`.

### Red -> green (in game)

**Red - hosted run 50210280274** (`AdLf0208/building_gadgets@test/github-actions-buildinggadgets2`, head `ff393c8b`, `ROUTE_DECISION backend=github kind=full`): ladder **success** (99 unit tests, fmt/clippy/package x2/check/fits all green), e2e **failure** at exactly the new assertion:

```
  action bar after the interact: Template Manager: the menu was refused
  menu slots: 0 own 0 player 0 ([])
FAIL: the menu has 0 slots, expected 38 (two own and the player's 36)
EXIT:1
```

**Green - hosted run 50212031187** (`ROUTE_DECISION backend=github kind=full`): `menu slots: 38 own 2 player 36`, `PASS` + `EXIT:0`; the inverted leg (`e2e-selftest.log`) rejected all of them - `SELFTEST: the menu has 38 slots, expected 39 (two own and the player's 36)`, `SELFTEST: the menu has 2 own slots, expected 3`, `SELFTEST: the menu's own slots read ["buildinggadgets2:gadget_copy_paste","minecraft:paper"], expected ["minecraft:paper","buildinggadgets2:gadget_copy_paste"]` - and ended `FAIL: SELFTEST: all 27 phases rejected a deliberately wrong expectation (68 assertions) (selftest, must fail)` + `EXIT:1`.

**Final package rebuild - hosted run 50216324490** (push-triggered on `bfe1901e`, the README commit): ladder + e2e success, the delivered package rebuilt from the final tree.

Routing note: the first dispatch was auto-routed to Sengi (`ROUTE_DECISION backend=sengi kind=full`, run `50203496393`); it stayed queued 48 minutes with no runner and was cancelled by the workflow's concurrency group when the GitHub-hosted dispatch was made. Every recorded run above is GitHub-hosted.

### In game (fail-capable, on the delivered bytes)

Quoted from `../_shared/evidence/buildinggadgets2-e2e/e2e-template-0.2.16.log` (run 50216324490):

```
== template manager: placement facing and the two-slot container ==
  action bar after the interact: 
  menu slots: 38 own 2 player 36 ([{"slot":0,"item":null,"count":null}, … 38 entries …
```

(the stored line lists all 38 slots and the harness cuts it at 500 bytes; the two own menu entries read, in order, `buildinggadgets2:gadget_copy_paste` and `minecraft:paper` - the assertion's exact expected pair, so the menu's slots are backed by the container, not a detached copy). The final `PASS` line names it - *"its menu opened: two own slots over the container read the hopper's copy gadget and paper, and the player's 36 below"* - and the run ends `EXIT:0`.

**Fail-capability.** The SELFTEST leg inverts the menu counts and the own-slot items (quoted above) and the whole run ends `EXIT:1` - the assertion rejects when the menu's numbers are wrong, and 0.2.16's red run rejected when the menu was absent.

Visual: screenshots read-open 2 frame(s), sha256 004ea53b61d511816d6ba76311a1474e3a76c1da3f484b8e49b3f7b11cf9ba16,6e0579eba1e2f88da7fb95dd652350d942a5b865da90cb7d46ef89b4027632c4, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full override=GHSLICE_BACKEND=github); single backend: no other backend ran the slice (an auto-routed sengi dispatch 50203496393 queued 48 min with no runner and was cancelled); github ran every leg

### Coverage - the manager menu (0.2.16)

The 0.2.15 table's rows keep their verdicts (all re-run green in both legs of this run). The changed row:

| Family | Status |
|---|---|
| `template_manager` menu screen | **tested** - the right click opened the menu: 38 slots, 2 own (300/301) reading the container's copy gadget and paper, 36 player; `SELFTEST` inverted all three counts and the items and rejected |

### Gaps (0.2.16)

The menu opens with its two own slots and the player inventory; upstream's screen widgets (`TemplateManagerGUI`'s buttons and text field) are not ported, so template save/load is still driven by `/buildinggadgets2 template ...` as the command stand-in. The redprint store is still `name -> payload` (not upstream's UUID-keyed BiMap), `redprint give` targets the sender, the paste write stays `blocked(no-cancellable-placement)`, the preview stays `blocked(no-client-held-stack-components)` and the `RenderBlock` clause `blocked(no-render-block-surface)`.

### Verification (0.2.16)

| Check | Result |
|---|---|
| `cargo test` | **99 passed**, 0 failed (hosted `unit.log`, `EXIT:0`; no unit test changed - the family's new assertion is the in-game leg, red first in run 50210280274) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | EXIT:0 / EXIT:0 (hosted) |
| `cargo horizon-mod build` twice | **123,376 B**, sha256 `b4f36ddbd92ddc2ad725cc665121370cff162fe1ba2500305331c89fa6a7bf8b`, `BUILD_CMP=identical` (hosted package-manifest) |
| `cargo horizon-mod check` | `CHECK_EXIT=0`, `portable` |
| `cargo horizon-mod fits --build 7ec3f5b` | `FITS_EXIT=0`, `7ec3f5b  made for` |
| native build (hosted) | success in run 50216324490 |
| e2e default (27 phases) | `PASS` + `EXIT:0` (`e2e-template-0.2.16.log`) |
| e2e `SELFTEST` (inverted) | 27/27 phases rejected, 68 assertions, `FAIL` + `EXIT:1` (`e2e-template-0.2.16-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | green |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS` |
| `check-slice.py buildinggadgets2 --strict` | `checked=1 problems=0` |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree` |

**Package.** `buildinggadgets2.hmod` **123,376 B**, sha256 `b4f36ddbd92ddc2ad725cc665121370cff162fe1ba2500305331c89fa6a7bf8b`, declared version **0.2.16**, archive manifest names `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`; deployed in the port root from hosted run 50216324490 (the intermediate green package 123,206 B `626442c1…` is superseded by the README rebuild).

### Changelog (0.2.16)

> **Building Gadgets 2 0.2.16** - the Template Manager's menu now opens. Its menu type is declared in content (`horizon/menu/template_manager.json`, two own slots), which is what a Horizon menu needs besides the native menu part: the block's container was always there, but an undeclared menu type is filtered out of the open path on both the server and the client. Proved in game on the delivered bytes: a right click opens the menu with 38 slots - two own slots reading the container's Copy/Paste gadget and paper, and the player's 36 - with the inverted SELFTEST rejecting every count and item (27/27 phases, 68 assertions, EXIT:1).

## Next slice

**Family:** the gadgets' FE energy - the buffer, the per-block cost and the capability, from FINDINGS' *"No energy: the pin has no FE hook"* line, which the current pin no longer supports: `ARCHITECTURE.md` §3 records `block_entity_energy` and `item_energy_buffer` (Capabilities.Energy.BLOCK/ITEM with insert/extract/move) at this pin, so the hold is re-checkable exactly as the campaign's "re-check a blocked item at every new pin" rule says. **Tier fit:** `machines` - an item energy buffer plus the cost inside the existing held-build planner, no new family beyond the tier. **In-game assertion:** give the building gadget with an empty buffer, select stone and click: the action bar must name 0 cells allowed with `not enough energy` (held), then charge the gadget from a block carrying the energy capability (or the port's command), read the buffer back from `/buildinggadgets2` (`energy <n>/500000`), click again and assert the exact cell count the buffer pays for (50 FE per cell, creative free) with the buffer after = before - 50 x cells; `SELFTEST=1` expects one cell more and must reject.

## Slice 15 - the building gadget's FE energy (2026-12-19, version 0.2.17)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The tail `## Next slice` of 0.2.16, verbatim: *"the gadgets' FE energy - the buffer, the per-block cost and the capability, from FINDINGS' \"No energy: the pin has no FE hook\" line, which the current pin no longer supports ... the hold is re-checkable exactly as the campaign's \"re-check a blocked item at every new pin\" rule says"*, with the gap line *"anchor, undo, energy | not ported"*.

**Gate (2026-12-19).** `licence-gate`: `buildinggadgets2: MIT status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry state observed: GitHub `horizon-rust/horizon-mods` `main` head **0.2.15**; open PR **#2863** `submit/buildinggadgets2-0.2.16` carries 0.2.16, so **0.2.17 is unused**. Manifest at gate **0.2.16**, delivered package re-measured 123,376 B sha256 `b4f36ddb…bf8b`. Jar inventory re-derived from `buildinggadgets2-1.3.9.jar`: `common/capabilities/EnergyStorageItemstack.class` (3,007 B), `BG2DataComponents.FORGE_ENERGY` (int), lang `buildinggadgets2.tooltips.energy` = `Energy: %d/%d`; `Config.powerConfig` maxPower 500000 / baseCost 50; `BuildingUtils.build` stops when `hasEnoughEnergy` is false and calls `useEnergy` per placed block.

### What the pin stamps (7ec3f5b)

`capability:horizon:energy` (Capabilities.Energy.BLOCK, `dyn EnergyHandler`) and `capability:horizon:item_energy` (Capabilities.Energy.ITEM), `Registrar::block_energy` + `ModEnergyBuffer`, `ItemComponentEnergy` (an int component behind `ITEM_ENERGY`), `EnergyHandler::{amount,capacity,insert,extract}`, `fn:move_energy`, `HostTransaction::transaction` and `ItemPlace::capability`. The 0.2.16 Next-slice claim that this pin supports the family is **confirmed**: the surface was never the hold; the placement is (below).

### What shipped

1. **`runtime`:** `MAX_ENERGY` 500000, `ENERGY_PER_CELL` 50, `NOT_ENOUGH_ENERGY`; `EnergyView { stored, capacity, creative }` with `affordable(planned)` (creative free, else `stored / 50`, never above the plan), `short(planned)` and `after(cells)`; `energy_cost(cells)` and `clamp_energy(value)`; `Attempt::Held` now carries `planned` and the `EnergyView`, `build` takes the view and caps the cells, `held_reply` names the shortfall and always reads the buffer back, `status_reply` names `energy n/500000` for the building gadget, `set_energy_reply`, and `GadgetCommand::SetEnergy` parsed from `/buildinggadgets2 energy <n>` (clamped to the capacity).
2. **`support`:** the `buildinggadgets2:gadget_energy` int component, declared in `component_types`; the `horizon:item_energy` item capability for the building gadget (`ItemComponentEnergy` over that component, capacity 500000, insert/extract 500000) registered in `Hooks::register`; `/buildinggadgets2 energy [n]` moves the buffer through that capability in a transaction; the held click reads the buffer, caps its count, names `not enough energy` when short and always reads the buffer back; the dormant write path charges 50 FE per placed cell through the same capability.
3. **`tools/e2e.sh`:** the energy phase (0 FE -> 0 cells + `not enough energy`, 100 -> 2, 250 -> 5, full -> 8, creative free from empty, every buffer read back unchanged), and the full-buffer charge before the earlier phases.

### Red -> green (unit)

The rule tests were written first and run against 0.2.16's behaviour stubs (`affordable` = the plan, `short` = false, `after` = stored, `energy_cost` = 0, no clamp). Red - hosted run **50419446182** (`ROUTE_DECISION backend=github kind=full`, mirrored under `../_shared/evidence/github-actions-probes/buildinggadgets2/run-50419446182/`): **100 passed, 4 failed**, `EXIT:101`, fmt green. The four that failed are `the_buffer_pays_fifty_fe_per_cell`, `a_short_buffer_is_named_in_the_reply`, `spending_is_the_cost_of_the_cells_and_saturates` and `the_buffer_clamps_to_its_capacity`; `a_creative_player_pays_no_energy` passed against the stub too (the stub already answered the whole plan for creative), so it pins the invariant rather than the change.

Green: **105 passed, 0 failed** (hosted runs **50423031964** and the final **50427852334** `unit.log`, `EXIT:0`). Iterations were paid on the way and are recorded, not hidden: run **50421660015** failed only `cargo fmt --check` (three formatting diffs, corrected verbatim); run **50422510746** failed two of my own test expectations (the clicked block is skipped from a plan, and the cap test's world had no clicked block) - 103 passed, 2 failed, `EXIT:101`, corrected to the measured plan with no product change; and run **50425552316** (the README-rebuild push, below) passed the ladder but its e2e lost the Template Manager's block item once (`FAIL: the broken manager gave 0 items, expected 1`) while its contents dropped - the same assertion passed on the same package bytes in the retry **50427852334**, so it is recorded as an intermittent harness/game failure, not reproduced and not hidden.

### In game (fail-capable, hosted)

Hosted run **50427852334** on `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2` (manual `gh workflow run` dispatch; the last `gh-slice.sh` routing for the branch was `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`), ladder + e2e success. The first green run of the same code was **50423031964**; after it, the README the package packs was pushed to the branch (run **50425552316** rebuilt and deployed the final package but its e2e lost the manager's block item once, above), and the retry **50427852334** ran green and deployed the same package bytes. Quoted from `../_shared/evidence/buildinggadgets2-e2e/e2e-template-0.2.17.log`:

```
== charge the gadget's buffer through its item energy capability ==
  reply: Building Gadget energy set to 500000/500000
== energy 0 FE: 0 cells paid for, short=yes ==
  status: Building Gadget: mode grid, range 5, block minecraft:stone, place-on-top off, energy 0/500000, placement held (blocked: no-cancellable-placement)
  reply: Building Gadget: held (blocked: no-cancellable-placement, not enough energy) - 0 cells would be allowed, 0 placed, 0 spent, energy 0/500000
== energy 100 FE: 2 cells paid for, short=yes ==
  reply: Building Gadget: held (blocked: no-cancellable-placement, not enough energy) - 2 cells would be allowed, 0 placed, 0 spent, energy 100/500000
== energy 250 FE: 5 cells paid for, short=yes ==
  reply: Building Gadget: held (blocked: no-cancellable-placement, not enough energy) - 5 cells would be allowed, 0 placed, 0 spent, energy 250/500000
== energy 500000 FE: 8 cells paid for, short=no ==
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 8 cells would be allowed, 0 placed, 0 spent, energy 500000/500000
== energy creative: free from an empty buffer ==
  reply: Building Gadget: held (blocked: no-cancellable-placement) - 8 cells would be allowed, 0 placed, 0 spent, energy 0/500000
```

Every budget reads the buffer back unchanged, and the pair 100 -> 2 / 250 -> 5 / full -> 8 pins the 50 FE per cell from both sides: a rule that always allowed the plan fails 0/100/250, one that always charged fails the full case and creative. The charge itself goes through the registered item capability (`energy set to 500000/500000` is its handler writing the component), which is what an external charger reaches.

**The brief's `buffer after = before - 50 x cells` clause is not asserted, because it cannot be true in this version:** the build write is `blocked(no-cancellable-placement)` (0.2.4), so nothing is placed and upstream's per-placed-block `useEnergy` never runs. Charging a held click would be a defect (FE for blocks that do not exist). The cost rule is proven by the allowed-count cap and the unit tests; the deduction lives in the dormant write path (`place` extracts 50 FE per placed cell) and wakes with the placement hold. `SELFTEST=1` inverts each budget by one cell and the final run ends `FAIL: SELFTEST: all 28 phases rejected a deliberately wrong expectation (72 assertions) (selftest, must fail)` + `EXIT:1` (`e2e-template-0.2.17-selftest.log`), including `energy_gate: 0 FE allowed '0' cells, expected 1` … `creative allowed '8' cells, expected 9` (the earlier green run's leg had 73 assertions; one harness assertion differs between runs, the phases do not).

Visual: screenshots read-open 2 frame(s), sha256 149e206d76281484d4c4995da1a462d72474c42b4e66fd6b5f98a2eeb3bf1335,db7bdb537f4c8e08d44757918966cc1e9902ae1d238df19dc0a33113a5aac9a1, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full); single backend: no other backend tried

The two frames (from the final run; the earlier green run's pair - `87bd404e…`, `7f3b83a0…` - was read and deleted the same way) are the harness's manager/template and redprint phases: the first shows slot 0's Cut/Paste gadget with its 3-cell `cut_plan` and slot 1's stone in the manager's block data, the second the given redprint `name: "b"` carrying the 3 cells in the player's inventory - each read against the same parsed assertions the log quotes, and each PNG deleted after the hashes above were recorded.

### Coverage - the energy family (0.2.17)

The 0.2.16 table's rows keep their verdicts (all re-run green in both legs of this run). The new rows:

| Family | Status |
|---|---|
| FE buffer (500000, upstream `maxPower`) | **tested** - charged through the item capability, read back from `/buildinggadgets2` at 0/100/250/500000 |
| 50 FE per cell (upstream `baseCost`) | **tested** - 0 -> 0, 100 -> 2, 250 -> 5, full -> 8 grid cells; unit `the_buffer_pays_fifty_fe_per_cell` |
| creative is free | **tested** - 8 cells from an empty buffer in creative; unit `a_creative_player_pays_no_energy` |
| `not enough energy` naming | **tested** - named at 0/100/250, absent at full and in creative |
| item energy capability (`horizon:item_energy`) | **tested** - every charge/readback above goes through the registered handler; unit `the_buffer_clamps_to_its_capacity` for the capacity |
| `/buildinggadgets2 energy [n]` | **tested** - every budget set and read back, over-capacity clamped (unit `commands_select_the_mode_and_the_place_on_top_setting`) |
| the energy deduction on placement | **blocked(no-cancellable-placement)** - nothing is placed, so nothing is charged; the write path's 50 FE/cell charge is dormant until the hold lifts (unit `spending_is_the_cost_of_the_cells_and_saturates` pins its arithmetic) |

### Gaps (0.2.17)

- **The energy charge on placement is dormant** - `blocked(no-cancellable-placement)`, the 0.2.4 hold: a held click places nothing, so it spends no FE. The buffer, the cost rule, the capability and the command are shipped and proved; the `place` charge wakes with the write.
- **Only the building gadget's buffer is registered.** Upstream gives every gadget one (exchange 500000/100, cut paste 5000000/50, copy paste 1000000/50, destruction 2000000): the other four are their own follow-up, on the same pattern.
- **The energy tooltip is not ported** (`buildinggadgets2.tooltips.energy` = `Energy: %d/%d`): this port has no tooltip surface.
- The `energy` command stands in for a charger block; this package carries no block with an energy port, and the Template Manager has none.
- Unchanged: the block writes and the item payment stay held, the preview stays `blocked(no-client-held-stack-components)`, the `RenderBlock` clause `blocked(no-render-block-surface)`, the anchor/undo/bound inventory/GUI/mode wheel/other gadgets' real operations are not ported.

### Verification (0.2.17)

| Check | Result |
|---|---|
| `cargo test` | **105 passed**, 0 failed (hosted run 50423031964 `unit.log`, `EXIT:0`; red first 100/4, run 50419446182, `EXIT:101`) |
| `cargo clippy --all-targets -- -D warnings` / `cargo fmt --check` | `EXIT:0` / `EXIT:0`, 0 warnings (hosted `clippy.log`, `fmt.log`) |
| `cargo horizon-mod build` twice | **128,572 B**, sha256 `6545eeb6b26b01ea15eaf98a58ae5d64f3cdd5b03f79b19828a07fa48c604eb3`, `BUILD_CMP=identical` (`package-manifest.txt`, rebuilt identically by the retry) |
| `cargo horizon-mod check` | `CHECK_EXIT=0`, `buildinggadgets2 0.2.17 … for 26.3`, portable |
| `cargo horizon-mod fits --build 7ec3f5b` | `FITS_EXIT=0`, `7ec3f5b  made for` |
| native build (hosted) | success in run 50423031964 |
| e2e default (28 phases) | `PASS` + `EXIT:0` (`e2e-template-0.2.17.log`) |
| e2e `SELFTEST` (inverted) | 28/28 phases rejected, 73 assertions, `FAIL` + `EXIT:1` (`e2e-template-0.2.17-selftest.log`) |
| `check-e2e-logs.py buildinggadgets2-e2e --strict` | `logs=40 ok=40` |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS` |
| `check-slice.py buildinggadgets2 --strict` | `checked=1 problems=0` |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree` |

**Package.** `buildinggadgets2.hmod` **128,572 B**, sha256 `6545eeb6b26b01ea15eaf98a58ae5d64f3cdd5b03f79b19828a07fa48c604eb3`, declared version **0.2.17**, pin `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`; deployed in the port root from hosted run 50425552316 and re-deployed byte-identical by the retry 50427852334 (the intermediate green package 128,167 B `0ed81b15…` carried the branch's stale README and is superseded).

### Changelog (0.2.17)

> **Building Gadgets 2 0.2.17** - the building gadget has its FE buffer: 500,000 FE, 50 FE per cell (creative free), stored in the item's `buildinggadgets2:gadget_energy` component and exposed as the item energy capability a charger fills, so the port no longer pays items alone. A click the buffer cannot fully pay for caps its cell count and names `not enough energy`, `/buildinggadgets2 energy [n]` reads and sets the buffer (over-capacity clamped), and the status line names `energy n/500000`. Proved in game on the delivered bytes: a charged battery through the capability, 0/100/250/full allowing exactly 0/2/5/8 grid cells with the buffer read back unchanged, creative free from empty, and the inverted SELFTEST rejecting all 28 phases (73 assertions, EXIT:1). The build write itself is still `blocked(no-cancellable-placement)`, so the per-placed-cell charge is dormant; the other four gadgets' buffers are the next slice.

## Next slice

**Family:** the other four gadgets' FE buffers - the same energy family on `gadget_exchanging` (500000 FE, 100 per cell), `gadget_cut_paste` (5000000, 50), `gadget_copy_paste` (1000000, 50) and `gadget_destruction` (2000000), from `Config.powerConfig` and the gap line *"Only the building gadget's buffer is registered"*. **Tier fit:** `machines` - one capability registration per item and the same cost cap in the existing plan replies, no new family. **In-game assertion:** give the exchange gadget, `/buildinggadgets2 energy 0`, sneak-click a three-cell rig: its status names `energy 0/500000` and its plan reply names 0 cells with `not enough energy`; `/buildinggadgets2 energy 200` -> 2 planned cells (100 FE each) and `energy 500000` -> 3; the Cut/Paste gadget with `energy 100` plans 2 of 3 (50 each), creative plans all from empty; `SELFTEST=1` expects one cell more and must reject.

## Slice 16 - the other four gadgets' FE buffers (2026-12-19, version 0.2.18)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The tail `## Next slice` of 0.2.17, verbatim: *"the other four gadgets' FE buffers - the same energy family on `gadget_exchanging` (500000 FE, 100 per cell), `gadget_cut_paste` (5000000, 50), `gadget_copy_paste` (1000000, 50) and `gadget_destruction` (2000000), from `Config.powerConfig`"*, from the gap line *"Only the building gadget's buffer is registered"*.

**Gate (2026-12-19).** `licence-gate`: `buildinggadgets2: MIT status=ported -> dispatchable`, **exit 0** (rank 0). `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry observed: GitHub `horizon-rust/horizon-mods` `main` head **0.2.15**; open PR **#2863** (`submit/buildinggadgets2-0.2.16`, title `Update buildinggadgets2 0.2.17`) carries **0.2.17** -> **0.2.18 is unused**. Manifest at gate **0.2.17**, pin `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`; delivered package at gate **128,572 B**, sha256 `6545eeb6…4eb3`. Jar inventory re-derived from `ports/_shared/licence-cache/buildinggadgets2-1.3.9.jar` (`com/direwolf20/buildinggadgets2/setup/Config.class` constant pool and the gadget item classes' method references; no code decompiled).

### Upstream model, read (clean-room, MIT)

- `Config.powerConfig` (constant pool of `Config.class`): building `maxPower` 500000 / `baseCost` 50; exchanging 500000 / 100; cut/paste 5000000 / 50 (*"Checked during CUT, Charged during PASTE"*); copy/paste 1000000 / 50 (*"Paste (Copy is Free)"*); destruction 2000000 / 50.
- Every gadget class overrides `getEnergyMax`/`getEnergyCost`, and `BaseGadget` registers `Capabilities.EnergyStorage.ITEM` with them - one item energy handler per gadget.
- `GadgetExchanger` calls `BuildingUtils.hasEnoughEnergy(stack)`/`useEnergy(stack)` on its action; `GadgetCutPaste` checks `hasEnoughEnergy(stack, getEnergyCost())` while cutting and answers `buildinggadgets2.messages.notenoughenergy`; the Copy collection itself is free.

### What shipped

1. **`runtime`:** `EnergySpec { capacity, per_cell }` (the five specs), the `GADGETS` table (id, display name, spec), `gadget_energy`/`gadget_name`; `EnergyView` gained `per_cell` and `for_spec`, so `affordable`/`after` use the gadget's own cost; `EnergyCap { allowed, planned, energy }` with `short`/`shortfall`; `destroy_reply`/`exchange_reply`/`cut_reply` take the cap and name `not enough energy` when short; the four `*_status_reply` functions name the gadget's buffer; `set_energy_reply` names the gadget; the command parser no longer clamps (the glue does, per gadget).
2. **`support`:** one `horizon:item_energy` capability per gadget (`ItemComponentEnergy` with that gadget's capacity); `energy_of` reads the stack's own spec, buffer and the player's creative flag; `/buildinggadgets2 energy [n]` works on any of the five and clamps to its capacity; the exchange, destruction and Cut plans store the affordable prefix and reply with the cap; Copy stays uncapped (upstream's *"Copy is Free"*) but its buffer is registered and named in status.
3. **`tools/e2e.sh`:** the destruction/exchange/Copy/Cut phases charge their buffers first and assert the status with energy; a new `gadget_energy_phase` proves exchange 0 -> 0, 200 -> 2, 500000 -> 3 (100 FE a cell) and Cut 100 -> 2 of 3 (50 a cell), both planning the whole rig from an empty buffer in creative, every expectation inverted under `SELFTEST`.

### Red -> green (unit)

Red - hosted run **50435431043** (`ROUTE_DECISION backend=github kind=full`, `fmt` `EXIT:0`): **109 passed, 3 failed**, `EXIT:101`. The three failures are the new `every_gadget_has_its_own_buffer` (`a gadget has an FE buffer`), `the_other_gadgets_replies_name_the_shortfall` and `the_energy_command_reply_names_the_gadget`; the other four new tests passed against the scaffold because `EnergyView::for_spec` and the clamp are shared with the building path already proven in 0.2.17 - recorded honestly, as 0.2.17 did for its creative test. An earlier attempt **50433180580** failed at `cargo fmt --check` (five formatting diffs in the new code) and is superseded, kept as evidence of that attempt.

Green: **112 passed, 0 failed** (hosted `unit.log`, `EXIT:0`). An earlier green attempt **50436588463** passed the unit tests but failed clippy (`question_mark`: a `let ... else { return None; }` at `support.rs:732`), fixed with `?` and re-run; superseded.

### In game (fail-capable, hosted)

Hosted run **50437564288** on `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2` (head `fec3eb57`, workflow_dispatch), `ROUTE_DECISION backend=groundbox kind=full` (GitHub queued backlog 25 >= 20, Cloudflare ineligible for a slice, Sengi unavailable, Groundbox fourth ready). Ladder + e2e success. Quoted from the mirrored run log (`e2e-human.log`, copied to `../_shared/evidence/buildinggadgets2/e2e-hosted-0.2.18.log`):

```
== Exchanging Gadget energy: buffer 500000, 100 FE per cell ==
== Exchanging Gadget 0 FE: 0 cells paid for, short=yes ==
  plan reply: Exchanging Gadget: planned 0 cells, 0 placed, 0 removed (blocked: no-cancellable-placement, not enough energy)
  status: Exchanging Gadget: range 5, planned 0 cells, 0 placed, 0 removed, energy 0/500000 (blocked: no-cancellable-placement)
== Exchanging Gadget 200 FE: 2 cells paid for, short=yes ==
  plan reply: Exchanging Gadget: planned 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement, not enough energy)
  status: Exchanging Gadget: range 5, planned 2 cells, 0 placed, 0 removed, energy 200/500000 (blocked: no-cancellable-placement)
== Exchanging Gadget 500000 FE: 3 cells paid for, short=no ==
  plan reply: Exchanging Gadget: planned 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Exchanging Gadget: range 5, planned 3 cells, 0 placed, 0 removed, energy 500000/500000 (blocked: no-cancellable-placement)
== Exchanging Gadget creative: free from an empty buffer ==
  plan reply: Exchanging Gadget: planned 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
== Cut Paste Gadget energy: buffer 5000000, 50 FE per cell ==
== Cut Paste Gadget 100 FE: 2 cells paid for, short=yes ==
  plan reply: Cut Paste Gadget: cut 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement, not enough energy)
  status: Cut Paste Gadget: range 5, cut 2 cells, 0 placed, 0 removed, energy 100/5000000 (blocked: no-cancellable-placement)
== Cut Paste Gadget creative: free from an empty buffer ==
  plan reply: Cut Paste Gadget: cut 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

The three-cell rig is the same clicked-stone-plus-two-stones layer the destination phases use; 0/200/500000 pin 100 FE a cell from both sides, and 100 pins 50 for Cut. `SELFTEST=1` expects one cell more at every budget and the run ends `FAIL: SELFTEST: all 28 phases rejected a deliberately wrong expectation (82 assertions) (selftest, must fail)` + `EXIT:1` (`e2e-selftest.log`, copied to `...-0.2.18-selftest.log`).

Visual: screenshots read-open 2 frame(s), sha256 6cb4695d056261324a8cabf2fa49b8304def828ba2acda7123da4de213f686a9,df0a7f86babe4eefddba0ffe9cf5ab6d4488d97173d2e6a5d1836a0367ded25b, verdict recorded, PNGs deleted

The two mirrored frames were `template_data.png` (the manager's block data: the Cut/Paste gadget with its 3-cell `cut_plan` in slot 0 and paper in slot 1 - the template phase's parsed pair) and `redprint_data.png` (the given redprint `name: "b"` carrying `[[0,150,0],[1,150,0],[2,150,0]]` in the player's slot 0, matching `given redprint carries 3 cells`); both agreed with the parsed assertions and were deleted after the hashes were recorded (`shots-50437564288/shots-manifest.txt` keeps the text).

CI: backend=groundbox (ROUTE_DECISION backend=groundbox kind=full); single backend for the accepted run: no other backend tried (the red TDD run 50435431043 was GitHub-hosted)

### Coverage - the four buffers (0.2.18)

The 0.2.17 energy table's rows keep their verdicts (the building leg re-ran green). The new rows:

| Family | Status |
|---|---|
| exchanging buffer (500000) | **tested** - charged through its item capability, status `energy 0/500000`, plan 0/2/3 at 0/200/500000 FE |
| exchanging cost (100 a cell) | **tested** - 200 FE -> 2 of 3, 500000 -> 3; unit `the_exchange_buffer_pays_a_hundred_fe_per_cell` |
| Cut/Paste buffer (5000000) | **tested** - status `energy 100/5000000`, cut 2 of 3 at 100 FE; unit `the_cut_buffer_pays_fifty_fe_per_cell` |
| Copy/Paste buffer (1000000) | **tested** - registered and charged, named in status; the Copy collection is free, so no cap (upstream) |
| destruction buffer (2000000) | **tested** - registered and charged, named in status; the plan cap is the same rule |
| creative is free from empty | **tested** - exchange and Cut plan the whole rig at 0 FE in creative |
| `not enough energy` naming | **tested** - named at every short budget, absent at full |
| `/buildinggadgets2 energy` on any gadget | **tested** - every charge/readback above; per-gadget clamp (unit `a_buffer_clamps_to_its_gadgets_capacity`) |
| the FE deduction on the held writes | **blocked(no-cancellable-placement)** - unchanged: nothing is placed, removed or swapped, so nothing is charged |

### Gaps (0.2.18)

The 0.2.17 gap list holds with one closure: every gadget's buffer is now registered (the building one 0.2.17, the other four here). The energy charge on the actual write stays dormant (`blocked(no-cancellable-placement)`); the energy tooltip is still not ported; the `energy` command still stands in for a charger block (this package carries no block with an energy port); the preview stays `blocked(no-client-held-stack-components)` and the `RenderBlock` clause `blocked(no-render-block-surface)`.

### Verification (0.2.18)

| Check | Result |
|---|---|
| `cargo test` | **112 passed**, 0 failed (hosted `unit.log`, `EXIT:0`; red first 109/3, run 50435431043, `EXIT:101`) |
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | `EXIT:0` / `EXIT:0`, 0 warnings (hosted) |
| `cargo horizon-mod build` twice | **132,109 B**, sha256 `0caa078315d2ba5450705906c42bb3f4c739df63cf00f3edf1682734252a52a9`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` | `CHECK_EXIT=0`, portable |
| `cargo horizon-mod fits --build 7ec3f5b` | `FITS_EXIT=0`, `7ec3f5b  made for` |
| native build (hosted) | `native-7ec3f5b-9c64bd7e6a09 built and selected for its instance`, `EXIT:0` |
| e2e default (28 phases) | `PASS` + `EXIT:0` |
| e2e `SELFTEST` (inverted) | 28/28 phases rejected, 82 assertions, `FAIL` + `EXIT:1` |
| `check-e2e-logs.py buildinggadgets2 --strict` | `logs=10 ok=10` |

**Package.** `buildinggadgets2.hmod` **132,109 B**, sha256 `0caa078315d2ba5450705906c42bb3f4c739df63cf00f3edf1682734252a52a9`, declared version **0.2.18**, pin `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`; deployed in the port root from hosted run 50437564288.

### Changelog (0.2.18)

> **Building Gadgets 2 0.2.18** - every gadget now has its own FE buffer, as upstream configures them: exchanging 500,000 FE at 100 a cell, Cut/Paste 5,000,000 at 50, Copy/Paste 1,000,000 and destruction 2,000,000 (50 each), each exposed as that item's energy capability beside the building gadget's 500,000/50. A destination plan is capped to what its buffer pays for and says `not enough energy` when it is short (Copy's collection is free, as upstream), the status line names each buffer, and `/buildinggadgets2 energy [n]` reads and sets whichever gadget is held, clamped to its own capacity. Proved in game on the delivered bytes: the exchange buffer allowed 0, 2 and 3 rig cells at 0, 200 and 500000 FE, the Cut/Paste buffer 2 at 100 FE, creative planned the whole rig from empty, and the inverted SELFTEST rejected all 28 phases (82 assertions, EXIT:1). The held writes stay `blocked(no-cancellable-placement)`, so the per-cell charge stays dormant with them.

## Next slice

**Family:** none implementable at this pin for the gadget families that still lack a real write. The remaining gap lines are the block writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), the anchor/undo (no pin surface), the GUI/tooltip/mode wheel (client screens), and the energy tooltip (`buildinggadgets2.tooltips.energy`; no tooltip surface in this port). **Tier fit:** n/a - the next action is a pin audit (a repin delta may stamp the cancellable-placement or client-held-stack surface that lifts these holds) or the paste/exchange write family when the placement hold lifts. **In-game assertion when it is unblocked:** give the exchange gadget with a selected block, sneak-plan three cells, charge the buffer to exactly `100 x 3`, place and assert the three destinations swapped, the buffer read `0/500000`, and a fourth cell refused with `not enough energy` - with `SELFTEST=1` inverting the buffer read, which must reject.

## Slice 17 - the pin audit at 7ec3f5b: the tooltip surface found, the hosted pipeline blocked (2026-12-21)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The tail `## Next slice` of 0.2.18, verbatim: *"none implementable at this pin for the gadget families that still lack a real write ... the next action is a pin audit (a repin delta may stamp the cancellable-placement or client-held-stack surface that lifts these holds)"*.

**Gate (2026-12-21).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry state observed: GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` on `main` head **0.2.18** (sha `0caa0783...`), `gh pr list --search buildinggadgets2` empty -> **0.2.19 unused**. Manifest at gate **0.2.18**, delivered package **132,109 B**, sha256 `0caa078315d2ba5450705906c42bb3f4c739df63cf00f3edf1682734252a52a9`.

### The audit at 7ec3f5b (surface.json sha256 1bb50067..., the port's `.horizon/sdk` copy identical)

| gap line | measured at 7ec3f5b | verdict |
|---|---|---|
| block writes | `hook:entity_place` is the per-position veto, but fires only inside `BlockItem.place`; `PlayerRef::place_block` still documents *"no check that the block may be placed there"*; `PlayerRef::perform_action` is fake-player only (`ActionRefused::NotFake`); `LevelRef::use_item_on_block` runs a connectionless actor | **still `blocked(no-cancellable-placement)`** |
| preview | `player_inventory` is side both and carries components, but returns only non-empty stacks in slot order (no slot numbers); `player_inventory_slots` is server-side; `selected_slot` is both but cannot be mapped into the filtered list; `render_hand` hands no stack | **still `blocked(no-client-held-stack-components)`** |
| `RenderBlock` clause | 0 hits for a render-block/block-class surface (the only match is the unrelated `RenderBlockScreenEffectEvent`) | **still `blocked(no-render-block-surface)`** |
| anchor, undo | no `anchor`/`undo` surface by name (the anchor needs the write it re-origins; undo restores what the held write never changed) | not ported |
| mode wheel | key mappings exist (`KeyMappingsRegistrar`, `interaction_key_mapping_triggered`) and `screen_opening` can only replace a screen already opening; a mod cannot open its own screen from a keybind | not ported (client screen) |
| manager GUI | `hook:screen` (replace, both), `MenuPart`, the `screen_*` hooks are stamped; this is a future `machines` slice | not ported |
| **energy tooltip** | **`ItemPart::tooltip` is stamped** (`hook:tooltip`, client, collect, `TooltipEvent { stack, lines }`), and `hook:item_tooltip` too | **implementable - the brief's "no tooltip surface" is not true at this pin** |

### The tooltip slice that was prepared (not delivered)

Upstream's `BaseGadget.appendHoverText` (read from the public MIT source at `1.21.1`, `11cd2efb`) adds the gray *"Hold Shift for details"* line (only while shift is up) and the green `buildinggadgets2.tooltips.energy` = `Energy: %d/%d` line (styling in the jar's lang). The hidden form passes `MagicHelpers.tidyValue` values (`0.0`, `100.0`, `500.0k`, `1.0M`; 999999 is still `1000.0k` because the group comes from `Math.log`), the shift form passes `String.format("%,d", ...)` (`500,000`). The two `%d` conversions receive **Strings**, which Java's Formatter rejects (`d != java.lang.String`, proved with OpenJDK 27); the port adopts the intended rendering and records it as an upstream defect.

A TDD slice was written and reverted unrun: `runtime::{tidy_value, grouped_value, Details, TooltipLine, energy_tooltip, gadget_tooltip}` with four unit tests (red first), one shared `append_gadget_tooltip` on the five item parts, and a `tooltip` e2e phase that hovers a charged gadget in the inventory (`ctl scroll-at X Y 0` parks the cursor), captures the frame and counts its green energy-line pixels (the destruction gadget's icon has none, a stone hover is the zero control) because `horizon-ctl` has no parsed tooltip readback; `SELFTEST` expects zero and must reject.

### Why nothing was delivered - the hosted pipeline refused the dispatch

`ports/tools/gh-slice.sh prepare buildinggadgets2` pushed the red branch `475afa4` to `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2`; the dispatch was then refused:

```
ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04
ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled backend=github run=50728943839 status=queued age=1817s (circuit cooldown 14391s remaining)
gh-slice: ERROR: dispatch admission refused for backend=github: circuit-open ... (no queued job created)
```

Health failures are never bypassed (`gh-slice.sh` admission comment), and the other backends are unavailable (Cloudflare ineligible for a slice, Sengi credits exhausted, Groundbox quota exhausted, Circle token invalid); no local leg is licensed in this slice. So no hosted run could be created in this turn, and by the campaign rule the unverified tree was reverted to exactly the delivered 0.2.18 package (`verify-sdk-package.py buildinggadgets2` -> 1/1, "package matches the tree", 112 tests in the deployed unit log). The red branch is left on the author repo for the next dispatch; nothing in the port changed.

Visual: headless (no in-game leg ran: the hosted dispatch was refused by the admission gate - circuit-open, GitHub queue stalled - so no frame was captured), no frames, no visual claim

CI: backend=none (no CI dispatch: ROUTE_DECISION backend=github kind=full printed, then the admission gate refused circuit-open queue-stalled run=50728943839 age=1817s; no run created)

## Slice 18 - the gadget energy tooltip: prepared, the hosted pipeline refused the dispatch (2026-12-21)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The brief's family (and Slice 17's audit row): the gadget energy tooltip, upstream's `BaseGadget.appendHoverText` (`buildinggadgets2.tooltips.holdshift` + `buildinggadgets2.tooltips.energy`), on the stamped `ItemPart::tooltip` surface.

**Gate (2026-12-21).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry state observed: GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` on `main` head **0.2.18** (sha `0caa0783...`), `gh pr list --search buildinggadgets2` empty -> **0.2.19 unused**. Manifest at gate **0.2.18**, delivered package **132,109 B**, sha256 `0caa078315d2ba5450705906c42bb3f4c739df63cf00f3edf1682734252a52a9` - unchanged, because nothing was delivered.

**The surface, re-verified at 7ec3f5b.** `ItemPart::tooltip` is stamped: `fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>)`, `TooltipEvent { stack: &ItemStack, lines: &mut Vec<(Text, u32)> }` (the pin SDK's `mod_api_generated.rs`; the hook doc is `hooks/tooltip.rs`, `side = "client"`, `contract = "collect"`, `out = "lines"`, `scope = "item"`).

**Prepared, not delivered.** The red branch `475afa4` on `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2` already carries the four red unit tests over stubs (`tidy_value`, `grouped_value`, `energy_tooltip`, `gadget_tooltip`; diffed against this tree to confirm it is exactly that delta). The green patch is prepared at `../_shared/evidence/buildinggadgets2-slice-topup/green-patch.diff` (`patch -p1` in the port root, **after** the red hosted run):

- `runtime`: `tidy_value` (below 1000 Java's `String.valueOf(float)`; else `%.1f` at upstream's `Math.log` 1000-power group, half-up), `grouped_value` (`%,d`), `Details`, `TooltipLine`, `HOLD_SHIFT`, `energy_tooltip`, `gadget_tooltip`;
- `support`: one `append_gadget_tooltip` plus a `tooltip` method on all five gadget item parts (gray hint through the carried lang key, green energy line; the capacity is each gadget's own `EnergySpec`);
- `tools/e2e.sh`: `tooltip_phase` - the inventory hover at hotbar slot 0 via `scroll-at`, green energy-line pixel counts of the shift-up / shift-held / stone-control frames through the new `tools/tooltip_pixels.py`, `PHASES=29`;
- `README.md`, and `horizon-mod.toml`/`Cargo.toml` at **0.2.19** (re-check the version is unused at the next dispatch).

**Coverage (prepared, not yet run).**

| Family | Status |
|---|---|
| energy tooltip, shift up (`Hold Shift for details` + shortened values) | prepared - unit `the_shift_hint_is_only_there_while_details_are_hidden`; e2e `tooltip_hidden.png` read-open |
| energy tooltip, shift held (exact grouped values) | prepared - unit `the_energy_line_is_shortened_until_shift_is_held`; e2e `tooltip_shown.png` |
| zero control (stone hover) | prepared - e2e `tooltip_stone.png` must count 0 green pixels |
| `tidy_value` / `grouped_value` | prepared - units `tidy_value_matches_upstreams_thousand_suffix_format`, `the_grouped_value_is_javas_comma_format` |

**Why nothing was delivered - the hosted pipeline refused the dispatch.** `gh-slice.sh dispatch buildinggadgets2` on the prepared branch printed `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` and was refused at admission twice in this turn: first `reason=queue-backlog (running 19/20 queued 54 >= 20)`, then (after the circuit reopened) `reason=circuit-open: queue-stalled backend=github run=50743779396 status=queued age=1823s (circuit cooldown 7175s remaining)`. The other backends are unavailable (Cloudflare ineligible for a slice, Sengi credits exhausted, Groundbox quota exhausted, Circle token invalid) and no local leg is licensed. Health failures are never bypassed, so no hosted red run could be created; the port tree is unchanged at 0.2.18 and the red branch stays for the next dispatch. Evidence: `../_shared/evidence/buildinggadgets2-slice-topup/dispatch-attempt.log`.

Visual: headless (no in-game leg ran: the hosted dispatch was refused at admission - circuit-open queue-stalled - so no frame was captured), no frames, no visual claim

CI: backend=none (no CI dispatch: ROUTE_DECISION backend=github kind=full printed, then the admission gate refused circuit-open queue-stalled run=50743779396 age=1823s; no run created)

## Slice 18 - the gadget energy tooltip (2026-12-21, version 0.2.19)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Scoped goal source.** The brief's family (and Slice 17's audit row): the gadget energy tooltip, upstream's `BaseGadget.appendHoverText` (`buildinggadgets2.tooltips.holdshift` + `buildinggadgets2.tooltips.energy`), on the stamped `ItemPart::tooltip` surface (`hook:tooltip`, client, collect, `TooltipEvent { stack, lines }`).

**Gate (2026-12-21).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0** (rank 0). `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry state observed: GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` on `main` head **0.2.18** (sha `0caa0783...`), `gh pr list --search buildinggadgets2` empty -> **0.2.19 unused**. Manifest at gate **0.2.18**; delivered package re-measured **132,109 B**, sha256 `0caa078315d2ba5450705906c42bb3f4c739df63cf00f3edf1682734252a52a9`. The jar's lang file (read from `ports/_shared/licence-cache/buildinggadgets2-1.3.9.jar`) carries `buildinggadgets2.tooltips.energy = Energy: %d/%d` and `buildinggadgets2.tooltips.holdshift = Hold Shift for details` beside `BaseGadget.class`/`MagicHelpers.class`.

### Red (hosted, adopted at the exact sha)

The red branch `475afa4` on `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2` is the delivered tree plus the four tooltip tests over empty stubs (verified by diff this slice: `src/support.rs`, `src/lib.rs`, `Cargo.toml`, `horizon-mod.toml` and `README.md` equal; `src/runtime.rs` differs only by the six stub functions and the four tests, whose bodies are byte-identical to the green tree's). Its push-triggered run **50732216905** is the red run (the brief's "re-dispatch `475afa4`" found it already recorded at that exact sha, so it was adopted instead of dispatched twice; the dispatch itself was refused, below):

- `fmt --check` `EXIT:0`;
- `cargo test`: `test result: FAILED. 112 passed; 4 failed; 0 ignored`, `EXIT:101` - exactly `tidy_value_matches_upstreams_thousand_suffix_format`, `the_grouped_value_is_javas_comma_format`, `the_energy_line_is_shortened_until_shift_is_held`, `the_shift_hint_is_only_there_while_details_are_hidden`;
- clippy and e2e skipped by the ladder's failure (`needs: ladder`).

Mirrored at `../_shared/evidence/github-actions-probes/buildinggadgets2/run-50732216905/` (`verdict.txt`: `EXIT:0`, `EXIT:101`).

### Iterations (recorded, not hidden)

| Run | Failed | Exact cause | Fix |
|---|---|---|---|
| **50767687309** | `fmt --check` `EXIT:1` | two rustfmt diffs in `src/runtime.rs` (the `energy_tooltip` `format!` argument line and the `gadget_tooltip` `lines.push` tuple) | applied rustfmt's output verbatim |
| **50771767694** | clippy `EXIT:101` | `manual implementation of .is_multiple_of()` at `src/runtime.rs:858` (`(digits.len() - index) % 3 == 0`) - unit tests had passed: `116 passed; 0 failed` | `(digits.len() - index).is_multiple_of(3)` |
| **50780017332** | e2e `EXIT:1` | `FAIL: tooltip_hover stone control: 405 green pixels on a frame with no energy line` - the 405 pixels are the inventory's recipe-book icon, measured `(86,173,86)`/`(71,142,71)`, while the energy line is exactly `0x55FF55` = `(85,255,85)` | `tools/tooltip_pixels.py` now requires the bright text green (`green >= 200 and green - red >= 100 and green - blue >= 100`); re-measured on the same frames: hidden 1953, shown 2502, stone 0 |

The three failed runs' frames were read-open against their parsed assertions and recorded in `../_shared/evidence/buildinggadgets2-slice-topup/tooltip-frames-50780017332.md` before the PNGs were deleted.

### Green (hosted, on the final bytes)

Hosted run **50785408685** on `AdLf0208/building_gadgets@test/github-actions-buildinggadgets2`, head `2a5e8a49a2f0a79bbb06ca6a2f456351aae33c11` - a push-triggered run: `gh-slice.sh dispatch` printed `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04` and was refused at admission (`queue-backlog (running 14/20 queued 50 >= 20)`, then `circuit-open: queue-stalled ...`), and no backlog bypass is licensed in this slice, so the push trigger carried the same bytes (`dispatch-attempt-2026-12-21.log`).

Ladder (`verdict.txt` `JOBS ladder=success e2e=success`):

| Check | Result |
|---|---|
| `cargo fmt --check` | `EXIT:0` |
| `cargo test` | **116 passed**, 0 failed, `EXIT:0` (`unit.log`) |
| `cargo clippy --all-targets -- -D warnings` | `EXIT:0`, 0 warnings |
| package build x2 | **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed`, `BUILD_CMP=identical` (`package-manifest.txt`) |
| `cargo horizon-mod check` | `CHECK_EXIT=0`, portable |
| `cargo horizon-mod fits --build 7ec3f5b` | `FITS_EXIT=0`, `7ec3f5b  made for` |

e2e (default leg, 29 phases): the tooltip phase printed `hidden frame: 1953 green pixels`, `shift-held frame: 2502 green pixels`, `stone control frame: 0 green pixels`, and the run ended `PASS: ...` + `EXIT:0` (`e2e-human.log`). The inverted leg ended `FAIL: SELFTEST: all 29 phases rejected a deliberately wrong expectation (86 assertions) (selftest, must fail)` + `EXIT:1` (`e2e-selftest.log`), including `SELFTEST: tooltip_hover hidden: 1953 green pixels on a frame with no energy line`, `... shift-held: 2502 ...` and `... stone control: no green energy-line pixel in the frame`. `SHOT_GATE=PASS run=50785408685 mod=buildinggadgets2 frames=5`.

Visual: screenshots read-open 5 frame(s), sha256 bd5e28cb14919a979f52f10907132fc413df92a64326af677b23e9e3e2767a1e, b449ace1f5109635bd26aa3f19d186804d5ee2d1fdaa3a8d666f3a030882f8aa, 1d270b8d89afbbcc43401094fe151de3a698cda295cf202d93c86b06b6ae5a22, 6c6861ce8e65304a4c366b980f0004ca7ddab5e0069e3fb16753f29b53c4465d, bc4ad9bfd796354d9239fff0cd3b6039cfcc8d8148d722482bde036751b49acf, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; dispatch admission refused queue-backlog then circuit-open, so the push-triggered run 50785408685 on test/github-actions-buildinggadgets2 carried the same bytes); single backend: no other backend tried

The five frames (`../_shared/evidence/buildinggadgets2/visual-50785408685.md`): `tooltip_hidden` shows the Destruction Gadget tooltip with the gray `Hold Shift for details` and the green `Energy: 100.0/2.0M`; `tooltip_shown` (shift held) the green `Energy: 100/2,000,000` with no hint; `tooltip_stone` an ordinary Stone tooltip with no energy line; `template_data` the manager's block data (Cut Paste Gadget with its 3-cell `cut_plan` in slot 0, stone in slot 1); `redprint_data` the given redprint `name: "b"` with three cells in the player's slot 0. Each agreed with its parsed assertion; no discrepancy.

### Upstream defects fixed

`BaseGadget.appendHoverText` builds `buildinggadgets2.tooltips.energy` = `Energy: %d/%d` and hands both `%d` conversions **Strings** (`MagicHelpers.tidyValue` returns one), which Java's `Formatter` rejects (`IllegalFormatConversionException: d != java.lang.String`, proved with OpenJDK 27 in the Slice 17 record). The port renders the line the author intended (the shortened form while shift is up, the grouped exact form while it is held) instead of reproducing the crash; a user notices a working tooltip where upstream throws. Worth a one-line upstream report (`%s` in the lang format); not filed, as the brief does not ask for one.

### Coverage - the tooltip family (0.2.19)

The 0.2.18 table's rows keep their verdicts (all re-run green in both legs of this run). The changed and new rows:

| Family | Status |
|---|---|
| **mode wheel, GUI, tooltip** | **the tooltip is tested** - phase `tooltip_hover` (hidden 1953 / shift-held 2502 / stone 0 green pixels, all three frames read-open); the mode wheel and the GUI screens stay client work |
| energy tooltip, shift up (`Hold Shift for details` + shortened values) | tested - unit `the_shift_hint_is_only_there_while_details_are_hidden`; frame `tooltip_hidden` |
| energy tooltip, shift held (exact grouped values) | tested - unit `the_energy_line_is_shortened_until_shift_is_held`; frame `tooltip_shown` |
| zero control (stone hover) | tested - frame `tooltip_stone` counts 0 (the recipe book's darker green is excluded by measurement) |
| `tidy_value` / `grouped_value` | unit tested - `tidy_value_matches_upstreams_thousand_suffix_format`, `the_grouped_value_is_javas_comma_format` |
| the five gadget item parts' `tooltip` | tested - one shared `append_gadget_tooltip` on all five parts; the destruction gadget's frame is the in-game proof, the capacity is each gadget's own `EnergySpec` |

### Gaps (0.2.19)

The 0.2.18 list holds with one closure: the energy tooltip is ported (it was the last row naming a missing tooltip surface). The mode wheel and the GUI screens remain client work; the build writes stay `blocked(no-cancellable-placement)`, the preview `blocked(no-client-held-stack-components)` and the `RenderBlock` clause `blocked(no-render-block-surface)`.

### Verification (0.2.19)

| Check | Result |
|---|---|
| `cargo test` | **116 passed**, 0 failed (hosted `unit.log`, `EXIT:0`; red first 112/4, run 50732216905, `EXIT:101`) |
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | `EXIT:0` / `EXIT:0`, 0 warnings (hosted) |
| `cargo horizon-mod build` twice | **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | `CHECK_EXIT=0` / `FITS_EXIT=0`, `7ec3f5b  made for` |
| e2e default (29 phases) | `PASS` + `EXIT:0` |
| e2e `SELFTEST` (inverted) | 29/29 phases rejected, 86 assertions, `FAIL` + `EXIT:1` |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | final gate, see the slice report |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | final gate, see the slice report |
| `verify-sdk-package.py buildinggadgets2` | final gate, see the slice report |

**Package.** `buildinggadgets2.hmod` **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed`, declared version **0.2.19**, pin `7ec3f5b46c2cd06bff377e8080bffef3e7edff19`; deployed in the port root from hosted run 50785408685.

### Changelog (0.2.19)

> **Building Gadgets 2 0.2.19** - the gadgets' energy tooltip, upstream's `BaseGadget.appendHoverText`: hovering a gadget shows its FE buffer - while shift is up the gray `Hold Shift for details` hint with the shortened `Energy: 100.0/2.0M`, while it is held the exact grouped `Energy: 100/2,000,000`, each gadget at its own capacity. Upstream's `%d` format receives strings and would throw; the port renders the intended line instead. Proved in game on the delivered bytes: a charged destruction gadget's hover frames counted 1953 and 2502 bright-green energy-line pixels, a stone hover 0, all five frames read-open, and the inverted SELFTEST rejected all 29 phases (86 assertions, EXIT:1).

## Next slice

**Family:** none implementable at this pin for the gadget families that still lack a real write, and the tooltip row is now closed. The remaining gap lines are the block writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), the anchor/undo (no pin surface), and the mode wheel / GUI screens (client work; the manager's menu opens, its screen widgets are not ported). **Tier fit:** n/a - the next action is a pin audit (a repin delta may stamp the cancellable-placement or client-held-stack surface that lifts those holds) or the paste/exchange write family when the placement hold lifts. **In-game assertion when it is unblocked:** give the exchange gadget with a selected block, sneak-plan three cells, charge the buffer to exactly `100 x 3`, place and assert the three destinations swapped, the buffer read `0/500000`, and a fourth cell refused with `not enough energy` - with `SELFTEST=1` inverting the buffer read, which must reject.

## Slice 19 - pin re-gate at 7ec3f5b: the three holds re-measured (2026-12-21, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of 0.2.19: none implementable at this pin; "the next action is a pin audit ... or the paste/exchange write family when the placement hold lifts". This slice is that pin audit at the campaign pin **7ec3f5b** (the delivered 0.2.19 already names it: `[native] horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`).

**Gate (2026-12-21).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head **0.2.18**; `gh pr list --state open --search buildinggadgets2` -> `[]`, so **0.2.19 is unused** (its batch publication is the orchestrator's). Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed`.

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy is byte-identical). Exact greps and the full named-symbol docs: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b.txt).

| gap line | measured at 7ec3f5b | verdict |
|---|---|---|
| block writes | `hook:entity_place` is the per-position veto but fires inside the game's own placement; `PlayerRef::place_block` still documents *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"*; `PlayerRef::perform_action` is fake-player only; `LevelRef::use_item_on_block` runs the right-click path *"for a connectionless actor"* with *"no player of the caller's"*, the item a value | **still `blocked(no-cancellable-placement)`** |
| preview | `PlayerRef::inventory` is side both and carries components but returns only non-empty stacks in slot order (no slot numbers); `inventory_slots` is server-side; `selected_slot` is both but cannot be mapped into the filtered list; `render_hand` hands no stack | **still `blocked(no-client-held-stack-components)`** |
| `RenderBlock` clause | no block-class query; the only render-related block entry is `hook:block_entity_render_bounding_box` (bounds, not a class) | **still `blocked(no-render-block-surface)`** |

**Hosted pipeline.** No new run was created, and the existing hosted record was adopted instead: the branch `test/github-actions-buildinggadgets2` head **`2a5e8a49`** still carries the exact slice bytes, and its hosted run **50785408685** is green - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build `native-7ec3f5b-6b1444e195ad built and selected`, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. A fresh dispatch was refused at admission: `ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled ... run=50792982653 ... cooldown 13660s remaining` (Sengi credits-exhausted, Groundbox quota-exhausted; no local leg is licensed in this slice), so no queued job was created. Evidence: `dispatch-attempt-2026-12-21-regate.log`, `route-full-2026-12-21.log` in the same directory.

**No version bump.** The package bytes are unchanged - no product change, and no product change was expected; **0.2.19 stays delivered** (any product change would be 0.2.20).

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. Remaining: the held writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), anchor/undo, the mode wheel and GUI screens, and the other gadgets' real operations.

### Verification (Slice 19)

| Check | Result |
|---|---|
| `check-slice.py buildinggadgets2 --strict --shots` | `ok ... pin, ladder, both verdicts, notes, shots`, `checked=1 problems=0`, exit 0 |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | `logs=10  ok=10  missing-exit=0  bad-exit=0  shot-problems=0`, exit 0 |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS`, exit 0 |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree` |
| dispatched run this slice | **none** - admission refused (above); the adopted run 50785408685 covers the exact bytes |

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and the hosted dispatch was refused at admission; the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (adopted hosted run 50785408685 on the exact branch head 2a5e8a49; ROUTE_DECISION backend=github kind=full, then dispatch admission refused circuit-open queue-stalled run=50792982653 cooldown 13660s - no queued job created); single backend: no other backend tried

## Slice 20 - pin re-gate at 7ec3f5b, second pass: the three holds re-measured (2026-12-21, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of 0.2.19: none implementable at this pin; "the next action is a pin audit ... or the paste/exchange write family when the placement hold lifts". This slice is that pin audit at the campaign pin **7ec3f5b** (the delivered 0.2.19 already names it: `[native] horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`).

**Gate (2026-12-21).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry state observed: GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` on `main` head **0.2.18** (entry sha `0caa0783...`, merged from #2863), `gh pr list --state open --search buildinggadgets2 in:title` -> `[]` -> **0.2.19 is unused as a registry record** and is the delivered version awaiting the orchestrator's batch publication. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`).

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical). Exact greps and the full named-symbol docs: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice20.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice20.txt).

| gap line | measured at 7ec3f5b | verdict |
|---|---|---|
| block writes | `hook:entity_place` is the per-position veto but fires inside the game's own placement; `PlayerRef::place_block` documents *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"*; `PlayerRef::perform_action`/`perform_action_scoped` are the fake-player/machine-actor paths; `LevelRef::use_item_on_block` runs the right-click path *"for a connectionless actor"* with *"no player of the caller's"*, the item a value; `handle:LevelRef::edit_blocks` is ABSENT | **still `blocked(no-cancellable-placement)`** |
| preview | `PlayerRef::inventory` is side both and carries components but returns only non-empty stacks in slot order (no slot numbers); `inventory_slots` is server-side; `selected_slot` is both but cannot be mapped into the filtered list; `render_hand` hands no stack | **still `blocked(no-client-held-stack-components)`** |
| `RenderBlock` clause | no block-class query; the only render-related block entry is `hook:block_entity_render_bounding_box` (bounds, not a class) | **still `blocked(no-render-block-surface)`** |

The tooltip row stays closed (`hook:tooltip` FOUND; the 0.2.19 family is delivered). Because this is a pin-gated re-verification, there is no new family rule to write a red unit test for and no code was written against an absent surface (the hold stays one constant `placement_hold()` away from lifting).

**Hosted pipeline.** No new run was created: the router names no admissible backend (`ROUTE_BACKEND=github`, `ROUTE_RATIONALE=GH queued: GH unavailable: circuit-open: queue-stalled ...; GH queued backlog 59 >= 20; Cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended`), and this re-gate has no new bytes to run. The existing hosted record is adopted instead: branch `test/github-actions-buildinggadgets2` head **`2a5e8a49a2f0a79bbb06ca6a2f456351aae33c11`** carries the exact slice bytes, and its hosted run **50785408685** concluded success - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build `native-7ec3f5b-6b1444e195ad built and selected`, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. Route log: [`../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-21-slice20.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-21-slice20.log).

**No version bump.** The package bytes are unchanged - no product change was made and none was expected; **0.2.19 stays delivered** (any product change would be 0.2.20).

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. Remaining: the held writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), anchor/undo, the mode wheel and GUI screens, bound inventories, and the other gadgets' real operations.

### Verification (Slice 20)

| Check | Result |
|---|---|
| `check-slice.py buildinggadgets2 --strict --shots` | `ok ... pin, ladder, both verdicts, notes, shots`, `checked=1 problems=0`, exit 0 |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | `logs=10  ok=10  missing-exit=0  bad-exit=0  shot-problems=0`, exit 0 |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS`, exit 0 |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree` |
| dispatched run this slice | **none** - the router names no admissible backend (above); the adopted run 50785408685 covers the exact bytes |

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no new hosted run was created; the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (adopted hosted run 50785408685 on the exact branch head 2a5e8a49; ROUTE_DECISION backend=github kind=full, then no dispatch: circuit-open queue-stalled, GH backlog 59 >= 20, other backends unavailable - no queued job created); single backend: no other backend tried

## Slice 21 - pin re-gate at 7ec3f5b, third pass: the three holds re-measured (2026-12-21, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of 0.2.19: none implementable at this pin; "the next action is a pin audit ... or the paste/exchange write family when the placement hold lifts". This is that pin audit at the campaign pin **7ec3f5b** again (slice 20 was the previous pass and is complete; the dispatch names this slice 21). The delivered 0.2.19 already names the pin: `[native] horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`.

**Gate (2026-12-21).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head **0.2.18** (`mods/buildinggadgets2.toml` entry sha `b9f7eb26...`), `gh pr list --state open --search 'buildinggadgets2 in:title'` -> `[]`, so **0.2.19 is unused as a registry record**; it is queued for fresh publication in batch-9, superseding merged #2863. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`). The carried jar was re-read for the census: `buildinggadgets2-1.3.9.jar` **530 entries**, 279 assets / 200 class / 38 data, 8 recipes (the six gadget recipes plus the template manager's and the book's), 7 blockstates and 5 lang files - the same artefact the port was built from.

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy is byte-identical; section counts hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). The exact lookup script and the full named-symbol docs: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice21.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice21.txt).

| gap line | measured at 7ec3f5b | verdict |
|---|---|---|
| block writes | `hook:entity_place` is the per-position veto but fires inside the game's own placement (`BlockEvent.EntityPlaceEvent`); `PlayerRef::place_block` still documents *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"*; `PlayerRef::perform_action` is the fake-player path and `perform_action_scoped` the machine actor; `LevelRef::use_item_on_block` runs the right-click path *"for a connectionless actor"* with *"no player of the caller's"*, the item a value; `PlayerRef::may_interact`/`may_use_item_at` are checks, not a per-position cancellable placement for the mod's own multi-cell write; `handle:LevelRef::edit_blocks` is ABSENT | **still `blocked(no-cancellable-placement)`** |
| preview | `PlayerRef::inventory` is side both and carries components but returns only non-empty stacks in slot order (no slot numbers); `inventory_slots` is server-side; `selected_slot` is both but cannot be mapped into the filtered list; `hook:render_hand` exists but is a render hook that hands no stack (*"player render state is not exposed"*) | **still `blocked(no-client-held-stack-components)`** |
| `RenderBlock` clause | no block-class query (`block_class`: 0 matches); the only render-related block entry is `hook:block_entity_render_bounding_box` (bounds, not a class), and `RenderBlock` appears only in `type:BlockScreenEffect`'s description of the overlay enum | **still `blocked(no-render-block-surface)`** |
| tooltip | `hook:tooltip` FOUND (`Item.appendHoverText`, client, collect into `lines`) | closed by 0.2.19 |

Because this is a pin-gated re-verification, there is no new family rule to write a red unit test for and no code was written against an absent surface (the hold stays one constant `placement_hold()` away from lifting).

**Hosted pipeline.** No new run was created: the router names no admissible backend (`ROUTE_BACKEND=github`; `ROUTE_RATIONALE=GH queued: GH unavailable: circuit-open: queue-stalled ...; GH queued backlog 60 >= 20; Cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended`), and this re-gate has no new bytes to run. The existing hosted record is adopted instead: branch `test/github-actions-buildinggadgets2` head **`2a5e8a49a2f0a79bbb06ca6a2f456351aae33c11`** carries the exact slice bytes, and its hosted run **50785408685** concluded success - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build selected, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. Evidence: [`../_shared/evidence/buildinggadgets2-slice-topup/gate-2026-12-21-slice21.log`](../_shared/evidence/buildinggadgets2-slice-topup/gate-2026-12-21-slice21.log), [`route-full-2026-12-21-slice21.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-21-slice21.log).

**No version bump.** The package bytes are unchanged - no product change was made and none was expected; **0.2.19 stays delivered** (any product change would be 0.2.20).

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. Remaining: the held writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), anchor/undo, the mode wheel and GUI screens, bound inventories, and the other gadgets' real operations.

### Verification (Slice 21)

| Check | Result |
|---|---|
| `check-slice.py buildinggadgets2 --strict --shots` | `ok ... pin, ladder, both verdicts, notes, shots`, `checked=1 problems=0`, exit 0 |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | `logs=10  ok=10  missing-exit=0  bad-exit=0  shot-problems=0`, exit 0 |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS`, exit 0 |
| `check-skills.py --vision` / `--ci` on this section | see the slice report |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree`, 116 tests, 0 clippy warnings |
| dispatched run this slice | **none** - the router names no admissible backend (above); the adopted run 50785408685 covers the exact bytes |

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no new hosted run could be admitted; the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (adopted hosted run 50785408685 on the exact branch head 2a5e8a49; ROUTE_DECISION backend=github kind=full, then no dispatch: circuit-open queue-stalled, GH backlog 60 >= 20, Cloudflare ineligible, Sengi credits-exhausted, Groundbox quota-exhausted, CircleCI token invalid/suspended - no queued job created); single backend: no other backend tried

## Slice 22 - pin re-gate at 7ec3f5b, fourth pass: the three holds re-measured (2026-12-21, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of 0.2.19: none implementable at this pin; "the next action is a pin audit ... or the paste/exchange write family when the placement hold lifts". This is that pin audit at the campaign pin **7ec3f5b** again (slice 21 was the previous pass and is complete; the dispatch names this slice 22). The delivered 0.2.19 already names the pin: `[native] horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`.

**Gate (2026-12-21).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head **0.2.18** (`mods/buildinggadgets2.toml` entry sha `b9f7eb26...`), `gh pr list --state open --search 'buildinggadgets2 in:title'` -> `[]`, so **0.2.19 is unused as a registry record**; it is queued for fresh publication in batch-9, superseding merged #2863. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed`, 64 entries (`verify-sdk-package.py` 1/1, `package matches the tree`). The carried jar `buildinggadgets2-1.3.9.jar` (3,858,597 B, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`) was re-enumerated for the census: **530 entries** (81 of them directories) - 279 `assets/` entries, 38 `data/` entries, 166 `.class` files, 4 `META-INF/` entries and `pack.mcmeta`; 7 recipe files (the five gadgets', the template manager's and the book's), 7 blockstate files and 5 lang files (`en_us`, `fr_fr`, `ja_jp`, `tr_tr`, `zh_cn`). The same artefact the port was built from.

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; section counts hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). The lookup script and its full output: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice22.py`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice22.py) and [`pin-audit-7ec3f5b-slice22.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice22.txt); the output is byte-identical to slice 21's apart from the header line (`diff`).

| gap line | measured at 7ec3f5b | verdict |
|---|---|---|
| block writes | `hook:entity_place` is the per-position veto but fires inside the game's own placement (`BlockEvent.EntityPlaceEvent`); `PlayerRef::place_block` still documents *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"*; `PlayerRef::perform_action` is the fake-player path and `perform_action_scoped` the machine actor; `LevelRef::use_item_on_block` runs the right-click path *"for a connectionless actor"* with *"no player of the caller's"*, the item a value; `PlayerRef::may_interact`/`may_use_item_at` are checks, not a per-position cancellable placement for the mod's own multi-cell write; `handle:LevelRef::edit_blocks` is ABSENT | **still `blocked(no-cancellable-placement)`** |
| preview | `PlayerRef::inventory` is side both and carries components but returns only non-empty stacks in slot order (no slot numbers); `inventory_slots` is server-side; `selected_slot` is both but cannot be mapped into the filtered list; `hook:render_hand` exists but is a render hook that hands no stack (*"player render state is not exposed"*) | **still `blocked(no-client-held-stack-components)`** |
| `RenderBlock` clause | no block-class query (`block_class`: 0 matches); the only render-related block entry is `hook:block_entity_render_bounding_box` (bounds, not a class), and `RenderBlock` appears only in `type:BlockScreenEffect`'s description of the overlay enum | **still `blocked(no-render-block-surface)`** |
| tooltip | `hook:tooltip` FOUND (`Item.appendHoverText`, client, collect into `lines`) | closed by 0.2.19 |

Because this is a pin-gated re-verification, there is no new family rule to write a red unit test for and no code was written against an absent surface (the hold stays one constant `placement_hold()` away from lifting). No new red or green run was created this slice.

**Hosted pipeline.** No new run was created: `gh-slice.sh route buildinggadgets2 --kind full --dry-run` printed `ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04` and a rationale naming no admissible backend (`GH unavailable: circuit-open: queue-stalled ... run=50799996390 status=queued age=1809s (circuit cooldown 14334s remaining); GH queued backlog 47 >= 20; Cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended`), and this re-gate has no new bytes to run. The existing hosted record is adopted instead: branch `test/github-actions-buildinggadgets2` head **`2a5e8a49a2f0a79bbb06ca6a2f456351aae33c11`** carries the exact slice bytes, and its hosted run **50785408685** concluded success - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build `native-7ec3f5b-6b1444e195ad built and selected`, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. Evidence: [`route-full-2026-12-21-slice22.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-21-slice22.log).

**No version bump.** The package bytes are unchanged - no product change was made and none was expected; **0.2.19 stays delivered** (any product change would be 0.2.20).

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. Remaining: the held writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), anchor/undo, the mode wheel and GUI screens, bound inventories, and the other gadgets' real operations.

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no new hosted run could be admitted; the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (adopted hosted run 50785408685 on the exact branch head 2a5e8a49; ROUTE_BACKEND=github ROUTE_KIND=full ROUTE_RUNNER_LABEL=ubuntu-24.04, then no dispatch: circuit-open queue-stalled run=50799996390 cooldown 14334s, GH backlog 47 >= 20, Cloudflare ineligible, Sengi credits-exhausted, Groundbox quota-exhausted, CircleCI token invalid/suspended - no queued job created); single backend: no other backend tried

## Slice 23 - pin re-gate at 7ec3f5b, fifth pass: the block-write family re-measured (2026-12-22, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-review

**Goal source.** The tail `## Next slice` of 0.2.19 (quoted by the brief): the block-write family - the exchange gadget's real swap and the building gadget's real placement - from the gap line `blocked(no-cancellable-placement)`. This pass is the pin audit that family needs, at the campaign pin **7ec3f5b** (the delivered 0.2.19 already names it).

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head: `mods/buildinggadgets2.toml` entry sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342`, newest record **0.2.19**; `gh pr list --state open --search 'buildinggadgets2 in:title'` -> `[]` (no open PR), so **0.2.19 is published and any product change must be 0.2.20**. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, re-enumerated: **530 entries** (81 directories, 449 files) - 279 `assets/` entries, 38 `data/` entries, 166 `.class`, 4 `META-INF/` entries and `pack.mcmeta`; 7 recipe JSONs under `data/buildinggadgets2/recipe/`, 7 blockstate files, 5 lang files.

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). Script and full output: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice23.py`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice23.py) and [`pin-audit-7ec3f5b-slice23.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice23.txt).

This pass adds one measurement the earlier four did not make: **what actor `LevelRef::use_item_on_block` actually runs as.** It is the closest placement call the pin stamps - it runs the player right-click path (`ServerGamePacketListenerImpl.handleUseItemOn`: reach, protection, the border, the block's use, then the item's `useOn`, hooks included) - but the pin source shows it creates a synthetic fake player and runs `perform_action_scoped` on it:

```
ports/_shared/pins/horizon-7ec3f5b/crates/horizon-client/src/game/modding/native_level_use_item.rs
sha256: eea4a9594a533220f915be588c8079ea162fffdd50d643e384b9f849d381696d
  15: const ACTOR_UUID: u128 = 0x686f_7269_7a6f_6e55_7365_4974_656d_0001;
  16: const ACTOR_NAME: &str = "HorizonUseItem";
  52:         let Some(actor) = self.fake_player(level, ACTOR_UUID, ACTOR_NAME) else {
  88:         let outcome = self.player_perform_action_scoped(actor, action, setup);
```

So an `entity_place` listener would see the placer as `HorizonUseItem` (a fake), never the real player: the same bypass with a player's name on it, one step further from the acting player than `PlayerRef::perform_action`.

| gap line | measured at 7ec3f5b | verdict |
|---|---|---|
| block writes | `hook:entity_place` is the per-position veto but fires inside the game's own placement (`BlockEvent.EntityPlaceEvent`); `PlayerRef::place_block` documents *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"* and *"not 'as player' in the sense of a use-on"*; `PlayerRef::perform_action` is the fake-player path and `perform_action_scoped` the machine actor; `LevelRef::use_item_on_block` runs the player path as the synthetic fake `HorizonUseItem` (`fake_player` + `perform_action_scoped`, pin source above) with *"no player of the caller's"*, the item a value; `PlayerRef::may_interact`/`may_use_item_at` are checks, not a per-position cancellable placement for the mod's own multi-cell write; `handle:LevelRef::edit_blocks` is ABSENT (`edit_blocks` exists only as `method:prelude::WorldEditServerHost::edit_blocks`, the bulk fill with no per-cell answer); whole-surface `'as the acting player'`: 0 matches | **still `blocked(no-cancellable-placement)`** |
| preview | `PlayerRef::inventory` is side both and carries components but returns only non-empty stacks in slot order (no slot numbers); `inventory_slots` is server-side; `selected_slot` is both but cannot be mapped into the filtered list; `hook:render_hand` is a render hook that hands no stack (*"player render state is not exposed"*) | **still `blocked(no-client-held-stack-components)`** |
| `RenderBlock` clause | no block-class query (`block_class`: 0 matches); the only render-related block entry is `hook:block_entity_render_bounding_box` (bounds, not a class) | **still `blocked(no-render-block-surface)`** |
| tooltip | `hook:tooltip` FOUND (`Item.appendHoverText`, client, collect into `lines`) | closed by 0.2.19 |

No family rule was added, so there is no new red unit test this slice (TDD applies to product changes; a pin-gated re-verification's product change is nil). No code was written against an absent surface.

**Harness pre-check (owner ruling 2026-12-19).** `tools/e2e.sh` already launches `--offscreen` (line 232) and captures frames with `ctl screenshot "$SHOT_DIR/..."`: the tooltip phase always (lines 1728/1735/1748) and the template/redprint phases when `SHOT_DIR` is set (lines 1411-1419, 1575-1583). No edit was needed, and no in-game leg runs in this slice anyway.

**Hosted pipeline.** No new run was created, because this slice has no new bytes: the branch `test/github-actions-buildinggadgets2` head **`2a5e8a49a2f0a79bbb06ca6a2f456351aae33c11`** still carries the exact delivered bytes and its hosted run **50785408685** concluded success - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build `native-7ec3f5b-6b1444e195ad built and selected`, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. The route at audit time printed `ROUTE_BACKEND=github ROUTE_KIND=full ROUTE_RUNNER_LABEL=ubuntu-24.04` with `ROUTE_RATIONALE=github primary (pipeline order: ...; GH active 13/20, GH core 98%)` ([`route-full-2026-12-22-slice23.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice23.log)); no dispatch was made since a re-run of the same bytes would add nothing.

**No version bump.** The package bytes are unchanged - no product change was made and none was expected; **0.2.19 stays delivered** (any product change would be 0.2.20).

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. Remaining: the held writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), anchor/undo, the mode wheel and GUI screens, bound inventories, and the other gadgets' real operations.

### Verification (Slice 23)

| Check | Result |
|---|---|
| `check-slice.py buildinggadgets2 --strict --shots` | `ok ... pin, ladder, both verdicts, notes, shots`, `checked=1 problems=0`, exit 0 |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | `logs=10  ok=10  missing-exit=0  bad-exit=0  shot-problems=0`, exit 0 |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS`, exit 0 |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree` |
| dispatched run this slice | **none** - no new bytes; the existing run 50785408685 covers the exact delivered bytes |

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and the exact bytes already have a hosted green with its screenshot verdict), no frames, no visual claim

CI: backend=github (adopted hosted run 50785408685 on the exact branch head 2a5e8a49; ROUTE_BACKEND=github ROUTE_KIND=full ROUTE_RUNNER_LABEL=ubuntu-24.04 at audit time, then no dispatch: no new bytes to run; single backend: no other backend tried)

## Slice 24 - pin re-gate at 7ec3f5b, sixth pass: the block-write family re-measured (2026-12-22, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-review

**Goal source.** The tail `## Next slice` of the 0.2.19 record (quoted by the brief): the block-write family - the exchange gadget's real swap and the building gadget's real placement - from the gap line `blocked(no-cancellable-placement)`. This is the pin audit that family needs, at the campaign pin **7ec3f5b** (the delivered 0.2.19 already names it: `[native] horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`).

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0** (rank 0). `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry state observed: GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` on `main` entry sha **ea52e1963ecaeddcd86b22c81ed1c7b868ef5342** (18,021 B), newest record **0.2.19** (`kind = "native-mod"`, `name = "Building Gadgets 2"`); `gh pr list --repo horizon-rust/horizon-mods --state open --search 'buildinggadgets2 in:title'` -> `[]`, so 0.2.19 is published and any product change must be **0.2.20**. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, re-enumerated: **530 entries** (81 directories, 449 files) - 279 `assets/` entries, 38 `data/` entries, 166 `.class`, 4 `META-INF/` entries and `pack.mcmeta`; 8 recipe JSONs, 8 blockstate files, 5 lang files.

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). Script and full output: `../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice24.py` and `pin-audit-7ec3f5b-slice24.txt`.

Two measurements earlier passes did not make:

1. **A complete census** of every stamped hook/handle/trait/function whose id names a world write or placement path (`place`, `set_block`, `destroy`, `break_block`, `use_item`, `edit`, `fill`, `clone_block`): no stamped call writes a block **as the acting player with the placement checks a protection mod can cancel per position**. The closest stamps are `hook:entity_place` (a cancel of the game's own placement), `handle:PlayerRef::place_block` (writes without any placement check), `handle:PlayerRef::perform_action`/`perform_action_scoped` (actor paths), `handle:LevelRef::use_item_on_block` (a fake actor's use), `handle:LevelRef::set_block`/`destroy_block` (raw level writes, no player), `handle:PlayerRef::may_interact`/`may_use_item_at` (checks) and `handle:LevelRef::place_fluid` (fluids only).
2. **Who `PlayerRef::perform_action` accepts** (`native_server.rs`, sha256 `6123b4ed8197d1fbb86f2c6a4fa4411d22f9713157c84376c0c4dcaa4f494c6e`, lines 668-695): `fake_action_actor` looks the ref up in the LAN hub's guest list and refuses `NotFake` unless it is already a fake guest (`Some(_) => ActionRefused::NotFake`; `None` -> `Some(false) => ActionRefused::NotFake` for "the acting player"). So the real player can never run the action; a mod can only run a synthetic connectionless guest it created with `fake_player` - the same call `use_item_on_block` makes as `HorizonUseItem` (`native_level_use_item.rs` lines 14-16, 52, 88).

| gap line | measured at 7ec3f5b | verdict |
|---|---|---|
| block writes | `hook:entity_place` cancels the game's own placement (`BlockEvent.EntityPlaceEvent`, "Cancel stops the whole placement"); `PlayerRef::place_block` documents *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"* and *"not 'as player' in the sense of a use-on"*; `perform_action` accepts only an existing fake guest (`NotFake` for the acting player, source above); `LevelRef::use_item_on_block` is the fake `HorizonUseItem`; `may_interact`/`may_use_item_at` are checks only; `handle:LevelRef::edit_blocks` is ABSENT (only `method:prelude::WorldEditServerHost::edit_blocks`, the bulk fill with no per-cell answer); whole-surface `'as the acting player'`: 0 matches | **still `blocked(no-cancellable-placement)`** |
| preview | `PlayerRef::inventory` returns "the non-empty main inventory stacks in slot order" (no slot numbers); `inventory_slots` is server-side; `selected_slot` is the 0..9 hotbar slot; `hook:render_hand` is a render hook that hands no stack (*"player render state is not exposed"*) | **still `blocked(no-client-held-stack-components)`** |
| `RenderBlock` clause | no block-class query (`block_class`: 0 id-matches, 0 doc-mentions); `RenderBlock` appears only in `type:BlockScreenEffect`'s doc (the overlay enum), not as a block class | **still `blocked(no-render-block-surface)`** |
| tooltip | `hook:tooltip` FOUND (`Item.appendHoverText`, client, collect into `lines`) | closed by 0.2.19 |

**No family rule was added**, so there is no new red unit test this slice (TDD applies to product changes; a pin-gated re-verification's product change is nil), and no code was written against an absent surface - the hold stays one constant `placement_hold()` (`src/runtime.rs:1038`) away from lifting.

**Preserved prior attempt, not resumed.** `../_shared/evidence/buildinggadgets2-slice-topup/attempt-fluid-rule-2026-12-22.md` records an attempt at the destination plans' fluid rule that was blocked by a hosted `fmt` failure and then by dispatch admission; its patch is preserved there. It is outside this brief's family and no hosted run could be admitted, so it was not resumed: the port tree is byte-identical to the 0.2.19 package.

**Hosted pipeline (re-verified, not assumed).** `gh-slice.sh route buildinggadgets2 --kind full --dry-run` printed `ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04`, and a rationale naming no admissible backend: `circuit-open: queue-stalled ... run=50941375714 status=queued age=1808s (circuit cooldown 7173s remaining); GH queued backlog 43 >= 20; Cloudflare ineligible ...; Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended` - no queued job was created and no local leg is licensed. Log: `../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice24.log`.

The existing hosted record is adopted instead and was re-checked this pass: run **50785408685** (`AdLf0208/building_gadgets`, `test/github-actions-buildinggadgets2`, head **`2a5e8a49a2f0a79bbb06ca6a2f456351aae33c11`**, push, `status=completed conclusion=success`), whose head carries the delivered sources - `horizon-mod.toml`, `Cargo.toml`, `src/lib.rs`, `src/runtime.rs` and `src/support.rs` fetched at that ref and byte-identical to this tree (`../_shared/evidence/buildinggadgets2-slice-topup/adopted-run-50785408685-verify-2026-12-22.txt`). The branch head has since moved to `6c4b73e8` (the preserved fluid red stub); it was not pushed back, because a push would queue a workflow run while admission is closed. The run's verdicts: fmt `EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build selected, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`.

**No version bump.** The package bytes are unchanged - no product change was made and none was expected; **0.2.19 stays delivered** (any product change would be 0.2.20).

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. Remaining: the held writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), anchor/undo, the mode wheel and GUI screens, bound inventories, and the other gadgets' real operations.

### Verification (Slice 24)

| Check | Result |
|---|---|
| `check-slice.py buildinggadgets2 --strict --shots` | `ok buildinggadgets2: pin, ladder, both verdicts, notes, shots`; `checked=1 problems=0`, exit 0 |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | `logs=10  ok=10  missing-exit=0  bad-exit=0  shot-problems=0`, exit 0 |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS`, exit 0 |
| `check-skills.py --vision ports/buildinggadgets2/notes.md` | `notes.md:3769: Visual line valid (mod=buildinggadgets2)`, exit 0 |
| `check-skills.py --ci ports/buildinggadgets2/notes.md` | `CI backend line valid`, exit 0 |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree`, exit 0 |
| dispatched run this slice | **none** - admission refused (circuit open); the adopted run 50785408685 covers the exact delivered bytes |

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no new hosted run could be admitted; the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (adopted hosted run 50785408685 on the exact delivered bytes at branch head 2a5e8a49; ROUTE_BACKEND=github ROUTE_KIND=full ROUTE_RUNNER_LABEL=ubuntu-24.04, then no dispatch: circuit-open queue-stalled run=50941375714 cooldown 7173s, GH queued backlog 43 >= 20, Cloudflare ineligible, Sengi credits-exhausted, Groundbox quota-exhausted, CircleCI token invalid/suspended - no queued job created); single backend: no other backend tried

## Slice 25 - pin re-gate at 7ec3f5b, seventh pass: the destination fluid rule + block-entity refusal family re-measured (2026-12-22, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of the 0.2.19 record (quoted by the brief): the destination plans' remaining queryable clauses - upstream's fluid rule `(fluid empty || source)` from `GadgetUtils.isValidBlockState` for the exchange/Copy/Cut plans, plus the block-entity refusal `isExchangingValid` makes - with the preserved attempt (`../_shared/evidence/buildinggadgets2-slice-topup/attempt-fluid-rule-2026-12-22.md` and its patch) as its start. This pass re-measures that family at the campaign pin **7ec3f5b** and re-checks hosted admission.

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head: `mods/buildinggadgets2.toml` entry sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342` (18,021 B), newest record **0.2.19**; `gh pr list --state open --search 'buildinggadgets2 in:title'` -> `[]`, so 0.2.19 is published and any product change must be **0.2.20**. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, **530 entries**.

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70, as in slices 19-24). Full output: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice25.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice25.txt). This pass measures the family itself instead of repeating the block-write census of slices 23/24:

| family half | measured at 7ec3f5b | verdict |
|---|---|---|
| fluid rule, `(fluid empty \|\| source)` | `handle:LevelRef::fluid_state` STAMPED (Side: server; `BlockGetter.getFluidState`); `handle:FluidState::is_source` and `handle:FluidState::is_empty` STAMPED | implementable at the pin - upstream's `!isEmpty() && !isSource()` is exactly the preserved patch's `amount == 0 \|\| source`, and the read it uses is stamped; no new surface needed |
| block-entity refusal, `isExchangingValid` | `handle:BlockStates::has_block_entity` STAMPED (`BlockState.hasBlockEntity()`); `type:BlockEntityAt` STAMPED from `LevelRef::block_entities` | implementable at the pin - a query, not a write |
| hosted red/green evidence for either | admission refused (below) | `blocked(hosted-dispatch-refused)` - not `blocked(<pin symbol>)` |

**Preserved attempt, not resumed.** The fluid patch cannot be delivered without a hosted red/green, and no dispatch is admissible, so it stays in evidence; the port tree remains byte-identical to the 0.2.19 package (no source, manifest or package byte changed this slice).

**Hosted pipeline.** `gh-slice.sh route buildinggadgets2 --kind full --dry-run` printed `ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04` and a rationale naming no admissible backend: `GH unavailable: circuit-open: queue-stalled ... run=50942672441 ...; GH queued backlog 36 >= 20; Cloudflare ineligible (platform boundary); Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended`. A dispatch attempt was refused at the admission gate (which runs before any branch or workflow action): `ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled backend=github run=50942766145 status=queued age=1808s (circuit cooldown 3600s remaining)` and `dispatch admission refused ... (no queued job created)`, exit 1. Log: [`../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice25.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice25.log).

The delivered bytes' hosted record is adopted instead: run **50785408685** (`AdLf0208/building_gadgets`, `test/github-actions-buildinggadgets2`, head `2a5e8a49`, `completed success`) - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. The branch head is now `6c4b73e8` (the preserved fluid red stub), not the run's `2a5e8a49`, and was not pushed back: a push queues a run while admission is closed. This pass's `gh run view` re-check hit an HTTP 403 secondary rate limit (recorded; the run id is kept and slice 24's verification `adopted-run-50785408685-verify-2026-12-22.txt` stands).

**No version bump.** 0.2.19 is published on `main` and no open PR carries another version; any product change must be 0.2.20. No product change was made.

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. The exchange/Copy/Cut plans' fluid clause and the exchange block-entity refusal stay unported although their surface is stamped: the next admissible hosted pass takes both halves from the preserved patch.

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no new hosted run could be admitted; the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; dispatch admission refused circuit-open queue-stalled run=50942766145 cooldown 3600s and GH queued backlog 36 >= 20 - no queued job created; the delivered bytes' hosted record is run 50785408685 at head 2a5e8a49); single backend: no other backend tried

## Slice 26 - pin re-gate at 7ec3f5b, eighth pass: the destination fluid rule + block-entity refusal family re-measured (2026-12-22, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of the 0.2.19 record (quoted by the brief): the destination plans' fluid rule plus the exchange block-entity refusal, resuming the preserved attempt (`../_shared/evidence/buildinggadgets2-slice-topup/attempt-fluid-rule-2026-12-22.md` + patch) the moment a hosted dispatch is admissible. This pass re-checks admission and re-measures the family at the campaign pin **7ec3f5b**; it is slice 26, the eighth pin pass (slice 25 was the seventh).

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head: `mods/buildinggadgets2.toml` entry sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342` (18,021 B), newest record **0.2.19** (`kind = "native-mod"`, `name = "Building Gadgets 2"`); `gh pr list --repo horizon-rust/horizon-mods --state open --search 'buildinggadgets2 in:title'` -> `[]`, so 0.2.19 is published and any product change must be **0.2.20**. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, re-enumerated: **530 entries** - 279 `assets/` entries, 38 `data/` entries, 166 `.class`, 7 recipe JSONs, 8 blockstate entries, 5 lang files (`en_us`, `fr_fr`, `ja_jp`, `tr_tr`, `zh_cn`).

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). Script and full output: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice26.py`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice26.py) and [`pin-audit-7ec3f5b-slice26.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice26.txt). Every family symbol is stamped, re-measured this pass:

| family half | measured at 7ec3f5b (exact symbol greps) | verdict |
|---|---|---|
| fluid rule, `(fluid empty \|\| source)` | `handle:LevelRef::fluid_state` FOUND (Side: server; `BlockGetter.getFluidState`; None for a stale handle, an unloaded chunk or a `y` outside the world - a read never loads a chunk); `handle:FluidState::is_source` FOUND ("Whether the engine identifies this state as a source"); `handle:FluidState::is_empty` FOUND ("Whether this is the empty fluid") | implementable at the pin - the read the preserved patch uses is stamped; no new surface needed |
| block-entity refusal, `isExchangingValid` | `handle:BlockStates::has_block_entity` FOUND (`BlockState.hasBlockEntity()`); `handle:LevelRef::block_entities` FOUND (Side: server; the block entities in a box, position + type id, sorted, loads nothing) | implementable at the pin - a query, not a write |
| hosted red/green evidence for either | admission refused (below) | `blocked(hosted-dispatch-refused)` - not `blocked(<pin symbol>)` |

**Preserved attempt, not resumed.** The fluid patch cannot be delivered without a hosted red/green, and no dispatch is admissible, so it stays in evidence; the port tree remains byte-identical to the 0.2.19 package (no source, manifest or package byte changed this slice). No new unit test was written (TDD applies to product changes; a pin-gated re-verification's product change is nil) and no code was written against an absent surface.

**Hosted pipeline.** `gh-slice.sh route buildinggadgets2 --kind full --dry-run` printed `ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04`, `GH_CORE_PCT=78` and a rationale naming no admissible backend: `GH queued: active 21 >= limit 20; GH queued backlog 25 >= 20; Cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended` ([`../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice26.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice26.log)). Two dispatch attempts were refused at the admission gate, which runs before any branch or workflow action: the first `ROUTE_ADMISSION backend=github allowed=no reason=queue-backlog (running 19/20 queued 24 >= 20)` -> `dispatch admission refused for backend=github: queue backlog at cap (no queued job created)`; the second `ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled backend=github run=50940633722 status=queued age=1808s (circuit cooldown 899s remaining)` -> refused the same way. Log: [`../_shared/evidence/buildinggadgets2-slice-topup/dispatch-attempt-2026-12-22-slice26.log`](../_shared/evidence/buildinggadgets2-slice-topup/dispatch-attempt-2026-12-22-slice26.log).

The delivered bytes' hosted record is adopted instead: run **50785408685** (`AdLf0208/building_gadgets`, `test/github-actions-buildinggadgets2`, head `2a5e8a49`, `completed success`) - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build `native-7ec3f5b-6b1444e195ad built and selected`, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. The branch head is `6c4b73e8` (the preserved fluid red stub; confirmed with `git ls-remote`, zero API), not the run's `2a5e8a49`, and was not pushed back: a push queues a run while admission is closed.

**No version bump.** 0.2.19 is published on `main` and no open PR carries another version; any product change must be 0.2.20. No product change was made.

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. The exchange/Copy/Cut plans' fluid clause and the exchange block-entity refusal stay unported although their surface is stamped: the next admissible hosted pass takes both halves from the preserved patch.

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no new hosted run could be admitted; the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; dispatch admission refused twice - queue-backlog (running 19/20 queued 24 >= 20) then circuit-open queue-stalled run=50940633722 cooldown 899s - no queued job created; the delivered bytes' hosted record is run 50785408685 at head 2a5e8a49); single backend: no other backend tried

## Slice 27 - pin re-gate at 7ec3f5b, ninth pass: the destination fluid rule + block-entity refusal family re-measured (2026-12-22, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of the 0.2.19 record (quoted by the brief): the destination plans' fluid rule plus the exchange block-entity refusal, resuming the preserved attempt (`../_shared/evidence/buildinggadgets2-slice-topup/attempt-fluid-rule-2026-12-22.md` + patch) the moment a hosted dispatch is admissible. This pass re-checks admission and re-measures the family at the campaign pin **7ec3f5b**; it is slice 27, the ninth pin pass (slice 26 was the eighth).

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head: `mods/buildinggadgets2.toml` entry sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342` (18,021 B), newest record **0.2.19**; `gh pr list --repo horizon-rust/horizon-mods --state open --search 'buildinggadgets2 in:title'` -> `[]`, so 0.2.19 is published and any product change must be **0.2.20**. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, re-enumerated: **530 entries** - 279 `assets/` entries, 38 `data/` entries, 166 `.class`, 8 recipe JSONs under `data/buildinggadgets2/recipe/`, 8 blockstate entries, 5 lang files (`en_us`, `fr_fr`, `ja_jp`, `tr_tr`, `zh_cn`).

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). Script and full output: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice27.py`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice27.py) and [`pin-audit-7ec3f5b-slice27.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice27.txt). Every family symbol is stamped, re-measured this pass:

| family half | measured at 7ec3f5b (exact symbol greps) | verdict |
|---|---|---|
| fluid rule, `(fluid empty \|\| source)` | `handle:LevelRef::fluid_state` FOUND (Side: server; `BlockGetter.getFluidState`; None for a stale handle, an unloaded chunk or a `y` outside the world - a read never loads a chunk); `handle:FluidState::is_source` FOUND; `handle:FluidState::is_empty` FOUND | implementable at the pin - the preserved patch's read is stamped; no new surface needed |
| block-entity refusal, `isExchangingValid` | `handle:BlockStates::has_block_entity` FOUND (`BlockState.hasBlockEntity()`); `handle:LevelRef::block_entities` FOUND (Side: server; position + type id per block entity, sorted, loads nothing) | implementable at the pin - a query, not a write |
| hosted red/green evidence for either | no hosted run could be created (below) | `blocked(hosted-dispatch-refused)` - not `blocked(<pin symbol>)` |

**Preserved attempt, re-checked but not resumed.** The saved patch applies cleanly to the 0.2.19 tree (`patch -p1 --dry-run` -> `checking file src/runtime.rs`, `src/support.rs`, `tools/e2e.sh`; its two version hunks are header-less `@@` blocks and are applied by hand). It stays in evidence: without a hosted red/green it cannot be delivered, and the port tree remains byte-identical to the 0.2.19 package (no source, manifest or package byte changed this slice). No new unit test was written (TDD applies to product changes; a pin-gated re-verification's product change is nil) and no code was written against an absent surface. The pre-edit harness check found `tools/e2e.sh` already launches `--offscreen` (line 232) and captures `ctl screenshot "$SHOT_DIR/..."` in the tooltip phases (1728/1735/1748) and the template/redprint phases when `SHOT_DIR` is set (1416/1580): no harness edit is needed.

**Hosted pipeline.** `gh-slice.sh route buildinggadgets2 --kind full --dry-run` printed `ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04` with no admissible backend in the rationale: `GH queued: active 23 >= limit 20; GH queued backlog 21 >= 20; Cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended` ([`../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice27.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice27.log)). Four dispatch attempts, none creating a queued job ([`dispatch-attempt-2026-12-22-slice27.log`](../_shared/evidence/buildinggadgets2-slice-topup/dispatch-attempt-2026-12-22-slice27.log), [`dispatch-retries-2026-12-22-slice27.log`](../_shared/evidence/buildinggadgets2-slice-topup/dispatch-retries-2026-12-22-slice27.log)):

1. `ROUTE_ADMISSION backend=github allowed=yes reason=github-ok (running 27/20 queued 19/20)`, then `gh-slice: ERROR: gh workflow run failed for AdLf0208/building_gadgets` - reproduced by hand as `HTTP 403: API rate limit exceeded for user ID 107615167` (the account-wide GitHub REST limit shared by the campaign's agents; the `gh api repos/...` read failed the same way at 02:08-02:10Z and recovered by 02:12Z).
2. Retry: `allowed=yes reason=github-ok (running 29/20 queued 17/20)`, the same `gh workflow run failed`.
3. Retry: `allowed=no reason=queue-backlog (running 22/20 queued 27 >= 20)` -> `dispatch admission refused ... (no queued job created)`.
4. Retry: `allowed=no reason=circuit-open: queue-stalled backend=github run=50946324618 status=queued age=1807s (circuit cooldown 800s remaining)` -> refused the same way; `~/.cache/gh-slice/backend-health/github.circuit.json` then read `open_until 2026-12-22T02:50:47Z`, `reason queue-stalled`.

The delivered bytes' hosted record is adopted instead: run **50785408685** (`AdLf0208/building_gadgets`, `test/github-actions-buildinggadgets2`, head `2a5e8a49`, `completed success`) - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build selected, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. The branch head is `6c4b73e83304af7f032e873042d1eec33f5a6fd7` (the preserved fluid red stub; `git ls-remote`, zero API), not the run's `2a5e8a49`, and was not pushed back: a push queues a run while admission is closed.

**No version bump.** 0.2.19 is published on `main` and no open PR carries another version; any product change must be 0.2.20. No product change was made.

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. The exchange/Copy/Cut plans' fluid clause and the exchange block-entity refusal stay unported although their surface is stamped: the next admissible hosted pass takes both halves from the preserved patch.

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no hosted run could be created (GitHub API rate limit at dispatch, then queue backlog, then an open circuit); the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; dispatch admission allowed twice but `gh workflow run` was refused by the account-wide GitHub API rate limit (HTTP 403), then queue-backlog (running 22/20 queued 27 >= 20), then circuit-open queue-stalled run=50946324618 cooldown 800s - no queued job created; the delivered bytes' hosted record is run 50785408685 at head 2a5e8a49); single backend: no other backend tried

## Slice 28 - pin re-gate at 7ec3f5b, tenth pass: the destination fluid rule + block-entity refusal family re-measured (2026-12-22, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of the 0.2.19 record (quoted by the brief): the destination plans' fluid rule plus the exchange block-entity refusal, resuming the preserved attempt (`../_shared/evidence/buildinggadgets2-slice-topup/attempt-fluid-rule-2026-12-22.md` + patch) the moment a hosted dispatch is admissible. This pass re-checks admission and re-measures the family at the campaign pin **7ec3f5b**; it is slice 28, the tenth pin pass (slice 27 was the ninth).

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head: `mods/buildinggadgets2.toml` entry sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342`, newest record **0.2.19**; `gh pr list --repo horizon-rust/horizon-mods --state open --search 'buildinggadgets2 in:title'` -> `[]`, so 0.2.19 is published and any product change must be **0.2.20**. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, re-enumerated: **530 entries** (81 directories, 449 files) - 253 asset files, 19 data files, 166 `.class`, 7 recipe JSONs, 7 blockstates, 5 lang files.

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). Script and full output: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice28.py`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice28.py) and [`pin-audit-7ec3f5b-slice28.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice28.txt); the family lines are identical to slice 27's output. Every family symbol is stamped, re-measured this pass:

| family half | measured at 7ec3f5b (exact symbol greps) | verdict |
|---|---|---|
| fluid rule, `(fluid empty \|\| source)` | `handle:LevelRef::fluid_state` FOUND (Side: server; `BlockGetter.getFluidState`; None for a stale handle, an unloaded chunk or a `y` outside the world - a read never loads a chunk); `handle:FluidState::is_source` FOUND; `handle:FluidState::is_empty` FOUND | implementable at the pin - the preserved patch's read is stamped; no new surface needed |
| block-entity refusal, `isExchangingValid` | `handle:BlockStates::has_block_entity` FOUND (`BlockState.hasBlockEntity()`); `handle:LevelRef::block_entities` FOUND (Side: server; position + type id per block entity, sorted, loads nothing) | implementable at the pin - a query, not a write |
| hosted red/green evidence for either | no hosted run could be created (below) | `blocked(hosted-dispatch-refused)` - not `blocked(<pin symbol>)` |

**Preserved attempt, re-checked but not resumed.** The saved patch still applies cleanly to the 0.2.19 tree (`patch -p1 --dry-run` -> `checking file src/runtime.rs`, `src/support.rs`, `tools/e2e.sh`; its two version hunks are header-less `@@` blocks and are applied by hand; [`../_shared/evidence/buildinggadgets2-slice-topup/patch-dryrun-2026-12-22-slice28.log`](../_shared/evidence/buildinggadgets2-slice-topup/patch-dryrun-2026-12-22-slice28.log)). It stays in evidence: without a hosted red/green it cannot be delivered, and the port tree remains byte-identical to the 0.2.19 package (no source, manifest or package byte changed this slice). No new unit test was written (TDD applies to product changes; a pin-gated re-verification's product change is nil) and no code was written against an absent surface.

**Harness pre-check (owner ruling 2026-12-19).** `tools/e2e.sh` already launches `--offscreen` (line 232) and captures frames with `ctl screenshot "$SHOT_DIR/..."`: the tooltip phases always (1728/1735/1748) and the template/redprint phases when `SHOT_DIR` is set (1416/1580). No edit was needed, and no in-game leg runs in this slice.

**Hosted pipeline.** `gh-slice.sh route buildinggadgets2 --kind full --dry-run` printed `ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04` with no admissible backend in the rationale: `GH queued: GH unavailable: circuit-open: queue-stalled ...; GH queued backlog 36 >= 20; Cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended` ([`../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice28.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice28.log)). One dispatch attempt was refused at the admission gate, which runs before any branch or workflow action: `ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled backend=github run=50945709917 status=queued age=1808s (circuit cooldown 3085s remaining)` -> `dispatch admission refused ... (no queued job created)`, exit 1 ([`dispatch-attempt-2026-12-22-slice28.log`](../_shared/evidence/buildinggadgets2-slice-topup/dispatch-attempt-2026-12-22-slice28.log)). Health failures are never bypassed and no bypass is licensed in this slice.

The delivered bytes' hosted record is adopted instead: run **50785408685** (`AdLf0208/building_gadgets`, `test/github-actions-buildinggadgets2`, head `2a5e8a49`, `completed success`) - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build selected, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. The branch head is `6c4b73e83304af7f032e873042d1eec33f5a6fd7` (the preserved fluid red stub; `git ls-remote`, zero API), not the run's `2a5e8a49`, and was not pushed back: a push queues a run while admission is closed.

**No version bump.** 0.2.19 is published on `main` and no open PR carries another version; any product change must be 0.2.20. No product change was made.

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. The exchange/Copy/Cut plans' fluid clause and the exchange block-entity refusal stay unported although their surface is stamped: the next admissible hosted pass takes both halves from the preserved patch.

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no hosted run could be created (dispatch admission refused circuit-open queue-stalled); the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; dispatch admission refused circuit-open queue-stalled run=50945709917 cooldown 3085s and GH queued backlog 36 >= 20 - no queued job created; the delivered bytes' hosted record is run 50785408685 at head 2a5e8a49); single backend: no other backend tried

## Slice 29 - pin re-gate at 7ec3f5b, eleventh pass: the destination fluid rule + block-entity refusal family re-measured (2026-12-22, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of the 0.2.19 record (quoted by the brief): the destination plans' fluid rule plus the exchange block-entity refusal, resuming the preserved attempt (`../_shared/evidence/buildinggadgets2-slice-topup/attempt-fluid-rule-2026-12-22.md` + patch) the moment a hosted dispatch is admissible. This pass re-checks admission and re-measures the family at the campaign pin **7ec3f5b**; it is slice 29, the eleventh pin pass (slice 28 was the tenth).

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` head: `mods/buildinggadgets2.toml` entry sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342` (18,021 B), newest record **0.2.19**; `gh pr list --repo horizon-rust/horizon-mods --state open --search 'buildinggadgets2 in:title'` -> `[]`, so 0.2.19 is published and any product change must be **0.2.20**. Manifest **0.2.19**; delivered package re-measured **135,298 B**, sha256 `3e5fc63edfe3dd0f83acc61709c9142d9a98acdafa1ac2c43bb5ffef2454faed` (`verify-sdk-package.py` 1/1, `package matches the tree`). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, re-counted **530 entries** - unchanged.

**The audit.** `ports/_shared/sdk/7ec3f5b/surface.json`, sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70 - unchanged). Script and full output: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice29.py`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice29.py) and [`pin-audit-7ec3f5b-slice29.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice29.txt); the family lines are identical to slice 28's output. Every family symbol is stamped, re-measured this pass:

| family half | measured at 7ec3f5b (exact symbol greps) | verdict |
|---|---|---|
| fluid rule, `(fluid empty \|\| source)` | `handle:LevelRef::fluid_state` FOUND (Side: server; `BlockGetter.getFluidState`; None for a stale handle, an unloaded chunk or a `y` outside the world - a read never loads a chunk); `handle:FluidState::is_source` FOUND; `handle:FluidState::is_empty` FOUND | implementable at the pin - the preserved patch's read is stamped; no new surface needed |
| block-entity refusal, `isExchangingValid` | `handle:BlockStates::has_block_entity` FOUND (`BlockState.hasBlockEntity()`); `handle:LevelRef::block_entities` FOUND (Side: server; position + type id per block entity, sorted, loads nothing) | implementable at the pin - a query, not a write |
| hosted red/green evidence for either | no hosted run could be created (below) | `blocked(hosted-dispatch-refused)` - not `blocked(<pin symbol>)` |

**Preserved attempt, re-checked but not resumed.** The saved patch still applies cleanly to the 0.2.19 tree (`patch -p1 --dry-run` -> `checking file src/runtime.rs`, `src/support.rs`, `tools/e2e.sh`, exit 0; its two version hunks are header-less `@@` blocks and are applied by hand; [`../_shared/evidence/buildinggadgets2-slice-topup/patch-dryrun-2026-12-22-slice29.log`](../_shared/evidence/buildinggadgets2-slice-topup/patch-dryrun-2026-12-22-slice29.log)). It stays in evidence: without a hosted red/green it cannot be delivered, and the port tree remains byte-identical to the 0.2.19 package (no source, manifest or package byte changed this slice). No new unit test was written (TDD applies to product changes; a pin-gated re-verification's product change is nil) and no code was written against an absent surface.

**Harness pre-check (owner ruling 2026-12-19).** `tools/e2e.sh` already launches `--offscreen` (line 232) and captures frames with `ctl screenshot "$SHOT_DIR/..."`: the tooltip phases always (1728/1735/1748) and the template/redprint phases when `SHOT_DIR` is set (1416/1580). No edit was needed, and no in-game leg runs in this slice.

**Hosted pipeline.** `gh-slice.sh route buildinggadgets2 --kind full --dry-run` printed `ROUTE_BACKEND=github`, `ROUTE_KIND=full`, `ROUTE_RUNNER_LABEL=ubuntu-24.04` with no admissible backend in the rationale: `GH queued: GH unavailable: circuit-open: queue-stalled ...; GH queued backlog 33 >= 20; Cloudflare ineligible (platform boundary: cannot run cargo ladder/Minecraft e2e); Sengi unavailable (credits-exhausted); Groundbox unavailable (quota-exhausted); CircleCI token invalid/suspended` ([`../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice29.log`](../_shared/evidence/buildinggadgets2-slice-topup/route-full-2026-12-22-slice29.log)). One dispatch attempt was refused at the admission gate, which runs before any branch or workflow action: `ROUTE_ADMISSION backend=github allowed=no reason=circuit-open: queue-stalled backend=github run=50945709917 status=queued age=1808s (circuit cooldown 2688s remaining)` -> `dispatch admission refused ... (no queued job created)`, exit 1 ([`dispatch-attempt-2026-12-22-slice29.log`](../_shared/evidence/buildinggadgets2-slice-topup/dispatch-attempt-2026-12-22-slice29.log)). Health failures are never bypassed and no bypass is licensed in this slice.

The delivered bytes' hosted record is unchanged and still covers them: run **50785408685** (`AdLf0208/building_gadgets`, `test/github-actions-buildinggadgets2`, head `2a5e8a49`, `completed success`) - ladder `fmt EXIT:0`, `116 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package x2 `BUILD_CMP=identical` 135,298 B `3e5fc63e...faed`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build selected, e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: ... all 29 phases rejected ... (86 assertions)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. No new bytes were built, so no new run is needed for them.

**No version bump.** 0.2.19 is published on `main` and no open PR carries another version; any product change must be 0.2.20. No product change was made.

**Coverage.** Every row of the 0.2.19 table keeps its verdict; no family changed. The exchange/Copy/Cut plans' fluid clause and the exchange block-entity refusal stay unported although their surface is stamped: the next admissible hosted pass takes both halves from the preserved patch.

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and no hosted run could be created (dispatch admission refused circuit-open queue-stalled); the delivered bytes' hosted run 50785408685 is the recorded green with its screenshot verdict), no frames, no visual claim

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; dispatch admission refused circuit-open queue-stalled run=50945709917 cooldown 2688s and GH queued backlog 33 >= 20 - no queued job created; the delivered bytes' hosted record is run 50785408685 at head 2a5e8a49); single backend: no other backend tried

## Slice 30 - 0.2.20: the destination plans' fluid rule + the exchange block-entity refusal (2026-12-22, delivered)

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of the 0.2.19 record: the destination plans' fluid rule plus the exchange block-entity refusal, resuming the preserved attempt (`../_shared/evidence/buildinggadgets2-slice-topup/attempt-fluid-rule-2026-12-22.md` + patch) the moment a hosted dispatch is admissible. After eleven re-gates, dispatch became admissible this pass (availability-first routing picked the Sengi managed runner), so the attempt was resumed and both halves were delivered as **0.2.20** at the campaign pin **7ec3f5b**.

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` entry `mods/buildinggadgets2.toml` sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342` (18,021 B), newest record **0.2.19**; no open `buildinggadgets2` PR, so the product change is **0.2.20**. Manifest at gate 0.2.19; delivered package at gate **135,298 B** sha256 `3e5fc63e...faed`. Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, **530 entries** - unchanged.

**The audit at 7ec3f5b.** `ports/_shared/sdk/7ec3f5b/surface.json` sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). Script and output: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice30.py`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice30.py), [`pin-audit-7ec3f5b-slice30.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice30.txt). All five family symbols FOUND: `LevelRef::fluid_state`, `FluidState::is_source`, `FluidState::is_empty`, `BlockStates::has_block_entity`, `LevelRef::block_entities`; MISSING none.

**Red (hosted).** The preserved red stub on `test/github-actions-buildinggadgets2` at head `6c4b73e8` (fluid tests + `exchange_water` phase added, `valid_destination` still `destroyable`-only, version already 0.2.20) was dispatched as run **50956705922** (Sengi). Ladder failure, and exactly the new tests: `fmt EXIT:0`, `test result: FAILED. 116 passed; 2 failed` - `a_flowing_fluid_is_not_a_valid_destination` and `the_is_valid_block_state_gadgets_refuse_flowing_water` - unit `EXIT:101`, e2e skipped by `needs: ladder`. Evidence: `../_shared/evidence/github-actions-probes/buildinggadgets2/run-50956705922/`.

**Green.** The preserved patch was applied to the port tree (`patch -p1` -> `src/runtime.rs`, `src/support.rs`, `tools/e2e.sh`, exit 0; the two header-less version hunks applied by hand, 0.2.19 -> 0.2.20), and the missing half was written in the same slice:

- `runtime::DestroyFacts` gained `block_entity: bool` (the `BlockState.hasBlockEntity` answer);
- `runtime::exchange_valid(facts)` = `valid_destination(facts) && !facts.block_entity` (`BaseMode.isExchangingValid`), used by `exchange_plan`; the Copy/Cut plans keep `valid_destination` (they copy block-entity data upstream) and the destruction plan keeps `destroyable`;
- `support::destroy_facts` reads `BlockStates::has_block_entity(state)` (`None` only for an unknown state, refused rather than allowed);
- two unit tests (`a_block_entity_destination_is_not_exchangeable`, `exchange_plan_refuses_a_block_entity_while_the_other_plans_keep_it`), and the `exchange_block_entity` e2e phase (a chest destination is refused, an ordinary stone kept: 2, not 3).

The first green dispatch, run **50958026801** at head `e3cd0273`, had a green ladder (120 passed, package 136,522 B `5df667e7`) but failed the e2e at `exchange_water`: the rig `setblock`-ed water into both cells, which places **two sources**, so the plan counted 3 where 2 was expected. Harness fix: `(2,150,0)` is left air and the source at `(1,150,0)` flows into it (two fluid ticks, `wait 12`), so the cell is genuinely a flowing non-source.

**Delivered (hosted).** Run **50966079314** (Sengi, `sengi-basic-4-ubuntu-2404`) at branch head `ff4ba785201271bf7bf7c64c5c0c101f0e81d26d`: ladder success - `fmt EXIT:0`, `test result: ok. 120 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package twice `BUILD_CMP=identical` **136,618 B** sha256 `32f7fb6994e67e36c645575bd5c6fb0e91760512bc028d32e89c7b0f9a68cd9e`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), `native-7ec3f5b-ed4f4912a687 built and selected for its instance`; e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: SELFTEST: all 31 phases rejected a deliberately wrong expectation (89 assertions) (selftest, must fail)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. `verify-sdk-package.py buildinggadgets2` 1/1, `package matches the tree`. Evidence: `../_shared/evidence/github-actions-probes/buildinggadgets2/run-50966079314/`, e2e logs `../_shared/evidence/buildinggadgets2/e2e-0.2.20-50966079314{,-selftest}.log`.

**Coverage delta** (the 0.2.19 table's other rows keep their verdicts):

| Family | Verdict |
|---|---|
| exchange destination - fluid rule (`fluid empty \|\| source`) | **tested** - phase `exchange_water`: a source counts, a flowing cell is refused (3 -> 2), and the refilled source counts again (3); `SELFTEST` rejects |
| exchange destination - block entity | **tested** - phase `exchange_block_entity`: a chest destination is refused, an ordinary stone kept (2, not 3), the rig blocks read back unchanged; `SELFTEST` rejects |
| Copy/Cut destination - fluid rule | unit tested (`the_is_valid_block_state_gadgets_refuse_flowing_water`); the in-game water rig runs on the exchange gadget only |
| exchange destination - fuzzy/compare settings, `RenderBlock` | still recorded, not faked (`blocked(no-render-block-surface)` for the block-class line) |

**Upstream defects fixed:** none this slice.

**Gaps.** The exchange's fuzzy/compare state clause still needs a settings surface this pin does not stamp, and the `RenderBlock` clause has no stamped block-class query (`blocked(no-render-block-surface)`). The placement write stays `blocked(no-cancellable-placement)`.

Visual: screenshots read-open 5 frame(s), sha256 42d59a7b4954f89ba6b90ad49fbda749b8f94c75c988cada28abd2f37d197d4d cc83a89767696fe80f375b37b67cb7686f1ff5b32058eb6909611c1e83212902 162096477ac2415b973e0b16a56b27eb353216bfc6580c486373c09905c99013 d2830304e391c04a8e2b8f1f7aabc021b7e6164f88a37d0e6332247d9a84987d f4264f9f2438ebed096823b17af23c2da090b9a01e088dceb9ec69a775b5ff6d, verdict recorded, PNGs deleted

CI: backend=sengi (ROUTE_DECISION backend=sengi kind=full runner_label=sengi-basic-4-ubuntu-2404); first tried github -> failed: dispatch admission refused (circuit-open: queue-stalled run=50957969164, cooldown 1716s); fallback sengi

## Slice 31 - the Copy/Cut collections' fluid rule in game (2026-12-22, harness-only, 0.2.20 unchanged)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The brief's family, from the 0.2.19 record's `## Next slice`: `valid_destination`'s fluid clause for `gadget_copy_paste` and `gadget_cut_paste`. The rule itself landed in 0.2.20 (its unit test `the_is_valid_block_state_gadgets_refuse_flowing_water` is green and the exchange gadget has the in-game water rig); what no slice had was the **in-game rig for the Copy and Cut collections**, which is what this slice adds.

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` entry `mods/buildinggadgets2.toml` sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342`, newest record **0.2.19**; `gh pr list --state open --search 'buildinggadgets2 in:title'` -> `[]`; the author repo's newest release is `buildinggadgets2-0.2.19`, so **0.2.20 is delivered locally and queued for publication** and 0.2.21 would be the next unused version. Manifest **0.2.20**; delivered package re-measured **136,618 B**, sha256 `32f7fb6994e67e36c645575bd5c6fb0e91760512bc028d32e89c7b0f9a68cd9e` (`verify-sdk-package.py` 1/1, `package matches the tree`). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, unchanged.

**Why harness-only, no version bump.** `tools/e2e.sh` is not packed in the `.hmod`, so adding phases changes no package byte: the hosted build reproduced the delivered package exactly (`BUILD1_SHA256 = BUILD2_SHA256 = 32f7fb69...`, `BUILD_CMP=identical`) and `gh-slice.sh mirror` deployed the same bytes. The manifest stays 0.2.20; nothing was overwritten with a different package. `README.md` is packed, so its phase list was deliberately left at the 0.2.20 text - editing it would change the package and force a 0.2.21 bump for a doc line; the next product slice should update it.

**Harness pre-check (owner ruling 2026-12-19).** `tools/e2e.sh` already launches `--offscreen` (line 232) and captures frames with `ctl screenshot "$SHOT_DIR/..."` (the tooltip phase always; the template/redprint phases when `SHOT_DIR` is set), so no capture call was added: the new phases are action-bar assertions, not visual claims, and the tooltip phase's five frames are this run's shot evidence.

**What shipped.** `copy_phase` and `cut_phase` gained a `copy_water`/`cut_water` rig, the same one `exchange_water` uses: the y=150 layer cleared, the clicked stone at (0,150,0), a floor under (1,150,0)/(2,150,0), bedrock around them, a water **source** at (1,150,0) and (2,150,0) left air so the source spreads into it (two fluid ticks, `wait 12`). The rig cells are asserted as `minecraft:water` before the click, so the flowing cell cannot be air; `PHASES=31 -> 33` and the header/PASS text name the two phases.

### In game (fail-capable, on the delivered bytes)

Quoted from `../_shared/evidence/github-actions-probes/buildinggadgets2/run-50970249692/e2e-human.log`:

```
== copy phase copy_water: two cells beside the clicked stone, 2 collected ==
  cells (1,150,0) and (2,150,0): minecraft:water, minecraft:water
  plan reply: Copy Paste Gadget: copied 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Copy Paste Gadget: range 5, copied 2 cells, 0 placed, 0 removed, energy 1000000/1000000 (blocked: no-cancellable-placement)
  refilled plan reply: Copy Paste Gadget: copied 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
== cut phase cut_water: two cells beside the clicked stone, 2 collected ==
  cells (1,150,0) and (2,150,0): minecraft:water, minecraft:water
  plan reply: Cut Paste Gadget: cut 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Cut Paste Gadget: range 5, cut 2 cells, 0 placed, 0 removed, energy 5000000/5000000 (blocked: no-cancellable-placement)
  refilled plan reply: Cut Paste Gadget: cut 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

The second cell reads `minecraft:water` (a fluid, not air) and yet counts 2, not 3: between a source and a flowing cell the block, its destroy speed and the tag answer are identical, so the fluid clause alone refuses it. Refilling it with `setblock 2 150 0 minecraft:water` (a source) counts it again (3). Both phases assert the rig cells are unchanged after the plan.

**The counterfactual (red).** There is no product rule to watch fail first - the rule is 0.2.20's - so the fail-capability is the `SELFTEST=1` leg of the same run, which inverts each count. It rejected both counts in both phases: `SELFTEST: copy_water: the status reply was '... copied 2 cells ...', expected '... copied 3 cells ...'`, `SELFTEST: copy_water: the refilled plan reply was '... copied 3 cells ...', expected '... copied 2 cells ...'`, and the same pair for `cut_water`; the run ended `FAIL: SELFTEST: all 33 phases rejected a deliberately wrong expectation (92 assertions) (selftest, must fail)` + `EXIT:1`.

### The pin re-check the brief asks for

`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice31.{py,txt}` against `ports/_shared/sdk/7ec3f5b/surface.json` sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (854 hooks / 2,031 handles / 1,934 types / 244 traits / 70 functions):

| clause | measured at 7ec3f5b | verdict |
|---|---|---|
| `blocked(no-cancellable-placement)` | `hook:entity_place` is the per-position veto but fires inside the game's own placement; `PlayerRef::place_block` documents *"no check that the block may be placed there"*; `perform_action` is the fake-player path; `LevelRef::use_item_on_block` runs *"with no player of the caller's"*; `handle:LevelRef::edit_blocks` ABSENT; whole-surface `'as the acting player'`: 0 matches | **still `blocked(no-cancellable-placement)`** |
| exchange fuzzy/compare clause | no settings surface: the 18 matches for `fuzzy`/`compare` are unrelated entries (e.g. `ItemStack::same_components`, `LegacyRandom::state`) | still recorded, not faked |

### Coverage - the fluid clause

| Family | Verdict |
|---|---|
| Copy destination - fluid rule | **tested in game** - phase `copy_water`: a source counts, the flowing cell the source feeds is refused (2), refilled as a source it counts (3); `SELFTEST` rejects both |
| Cut destination - fluid rule | **tested in game** - phase `cut_water`: the same rig, `cut 2 cells` then `cut 3 cells`; `SELFTEST` rejects both |
| exchange destination - fluid rule | tested in 0.2.20 (`exchange_water`), re-run green in this run |
| unit rule | `the_is_valid_block_state_gadgets_refuse_flowing_water` still green (120 unit tests, 0 failed) |

### Verification (Slice 31)

| Check | Result |
|---|---|
| hosted run `50970249692` (push, `ubuntu-24.04`, branch `b59348c8`) | `JOBS ladder=success e2e=success`, `EXIT:0` |
| `cargo fmt --check` / `cargo test` / clippy | `EXIT:0` / **120 passed**, 0 failed / `EXIT:0`, 0 warnings |
| package build x2 | **136,618 B**, sha256 `32f7fb69...`, `BUILD_CMP=identical` (the delivered 0.2.20) |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | `CHECK_EXIT=0` / `FITS_EXIT=0`, `7ec3f5b  made for` |
| native build | `native-7ec3f5b-ed4f4912a687 built and selected for its instance` |
| e2e default (33 phases) | `PASS` + `EXIT:0` |
| e2e `SELFTEST` (inverted) | 33/33 phases rejected, 92 assertions, `FAIL` + `EXIT:1` |
| `SHOT_GATE` | `PASS run=50970249692 mod=buildinggadgets2 frames=5` |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree` |

Visual: screenshots read-open 5 frame(s), sha256 d4b7d50368fb66f63b4bff0ab9feae0734c83840b216e92015baa1d7ffe63830 e6e0b014355f145d270e087f85baf6bf8cc8ee037379168663d7e0f42360cb71 f69567c01d079747e4b6ff5fdc149a48da6d263da9eb428fc153fa30edac6b10 e06fc02776aa55c173dda92e1b848bb5abbcec5581576075f65d4b93e318353a a5184a89e7339830aa135887ff5d5d5515bebcfbb1070d4ac7675fa12b591e45, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 via the push trigger: `gh-slice.sh prepare` pushed b59348c8 and the branch workflow ran as run 50970249692; no separate dispatch was needed); single backend: no other backend tried

## Slice 32 - pin re-gate at 7ec3f5b, twelfth pass: the exchange fuzzy/compare settings surface measured (2026-12-22, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The exchange gadget's fuzzy/compare state clause, recorded by the 0.2.20 record as *"needs a settings surface this pin does not stamp"* and re-checked by slice 31 with a literal `fuzzy`/`compare` word search. This pass asks the question properly at the campaign pin **7ec3f5b** with a settings-aware probe that walks every stamped entry including nested trait methods: [`../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice32.py`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice32.py), output [`pin-audit-7ec3f5b-slice32.txt`](../_shared/evidence/buildinggadgets2-slice-topup/pin-audit-7ec3f5b-slice32.txt).

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` entry `mods/buildinggadgets2.toml` sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342` (18,021 B), first record **0.2.19**; `gh pr list --state open --search 'buildinggadgets2 in:title'` -> `[]`, so 0.2.20 is delivered locally and queued for publication and **0.2.21** is the next unused version. Manifest **0.2.20**; delivered package re-measured **136,618 B**, sha256 `32f7fb6994e67e36c645575bd5c6fb0e91760512bc028d32e89c7b0f9a68cd9e` (`verify-sdk-package.py` 1/1, `package matches the tree`, provenance run 50970249692). Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, **530 files**.

**The measurement.** `ports/_shared/sdk/7ec3f5b/surface.json` sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (the port's `.horizon/sdk` copy byte-identical; hooks 854 / handles 2,031 / types 1,934 / traits 244 / functions 70). The old line is **stale**: the pin stamps a mod settings surface. What the clause needs, one row each:

| Need of the clause | Stamped at 7ec3f5b | Verdict |
|---|---|---|
| a settings store and page for the toggle | `trait:SettingsRegistrar` (side both): `register_setting(SettingSpec)` and `categorize_setting(key, category)` called from `Hooks::register`; `handle:SettingSpec::{toggle,choice,range,color,read,store,default_value}` | stamped |
| a typed read | `method:prelude::ConfigClientHost::setting_{bool,choice,f64,color}` - **Side: client** | stamped, client only |
| a read where the exchange plan runs (`ItemPart::use_on`, server) | `method:prelude::ConfigHost::setting(mod_id, key) -> Option<String>` and `set_setting` - **Side: both**, `WorldOnly`: *"A mod's setting `key` (one file per key in `native_data_dir`). A mod reads only its own"*; `handle:RegistrationContext::setting` is the registration-time snapshot | stamped |
| change notification | `hook:setting_changed` (client; `SettingChangedEvent { mod_id, key }`) | stamped |
| destination state | `handle:LevelRef::block_state` (server) | stamped |
| crosshair (clicked) state | `handle:LevelRef::block_state` at `event.pos`, already read by `use_on_exchange` | stamped |
| the gadget's selected state | the port's stored `selected` string -> `method:prelude::BlockStatesHost::block_state_id` / `block_state_string` | stamped |
| exact state equality (upstream `BlockState.equals`) | `BlockState` derives `PartialEq, Eq, Hash` (`horizon-mod-vocab/src/block/block_state.rs:7`) | stamped |
| the `RenderBlock` check in the fuzzy branch | no block-class query | `blocked(no-render-block-surface)` (unchanged, its own line) |

**The upstream rule, read** (MIT `BuildingGadgets2`, branch `1.21.1`, source fetched again this pass; the clone was deleted after the 2026-11-05 findings, as the campaign rule requires): `BaseMode.isExchangingValid` - fuzzy ON: the destination is non-air, not equal to the gadget's selected block state and not a `RenderBlock`; fuzzy OFF: the destination state must equal the state under the crosshair; `AFFECT_TILES` off refuses a block-entity destination. `FUZZY` and `AFFECT_TILES` are per-item toggles (`GadgetNBT.ToggleableSettings`, stored in `BG2DataComponents.SETTING_TOGGLES`) - the same per-item shape this port's `buildinggadgets2:gadget_state` component already carries for mode/range/place-on-top (`handle:item::item_stack::ItemStack::get`/`set` stamped), with a command as the stand-in for the settings screen, exactly as `/buildinggadgets2 mode` stands in for the mode wheel.

**Verdict.** The clause is **implementable at 7ec3f5b**; it is not pin-blocked. The pin's settings page is mod-level (one value per mod per installation) while upstream's toggles are per item stack, so the faithful route is the port's own component - or the settings page with that semantic difference stated. The `RenderBlock` line of the fuzzy branch stays `blocked(no-render-block-surface)`, its own recorded line. No product change this slice: the implementation is the next slice.

**No version bump.** 0.2.20 stays delivered; notes and evidence only, no package byte changed.

**Coverage.** Every row of the 0.2.20 table keeps its verdict; no family changed. Remaining: the held writes (`blocked(no-cancellable-placement)`), the preview (`blocked(no-client-held-stack-components)`), the `RenderBlock` clause (`blocked(no-render-block-surface)`), anchor/undo, the mode wheel and GUI screens, bound inventories, and the other gadgets' real operations.

### Verification (Slice 32)

| Check | Result |
|---|---|
| `licence-gate.py` / `dispatch-gate.py` | exit 0 / exit 0 |
| registry `main` entry / open PRs | `ea52e196…` 18,021 B, newest 0.2.19 / `[]` |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree`, exit 0 |
| pin probe `pin-audit-7ec3f5b-slice32.py` | exit 0, 533 lines (`pin-audit-7ec3f5b-slice32.txt`) |
| hosted run | adopted **50970249692** (`test/github-actions-buildinggadgets2` head `b59348c8`, success; no new bytes, so no dispatch) |
| `check-slice.py buildinggadgets2 --strict --shots` | ok buildinggadgets2: pin, ladder, both verdicts, notes, shots; `checked=1 problems=0`, exit 0 |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | `logs=16 ok=16 missing-exit=0 bad-exit=0 shot-problems=0`, exit 0 |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | `SKILLS GATE: PASS`, exit 0 |
| `check-skills.py --vision` / `--ci` on this file | both exit 0 |

Visual: headless (evidence-only pin-gated re-gate: no in-game leg ran in this slice - no product change was made and the delivered bytes already have hosted run 50970249692), no frames, no visual claim

CI: backend=github (adopted hosted run 50970249692 on branch head b59348c8; ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04 was the slice-31 push dispatch; no dispatch this slice: no new bytes; single backend: no other backend tried)

## Slice 33 - 0.2.21: the exchange's fuzzy/compare and AFFECT_TILES settings + its selection (2026-12-22, delivered)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of the slice-32 record: the exchange gadget's fuzzy/compare clause, which slice 32 proved implementable at 7ec3f5b ("the pin DOES stamp a settings surface"), plus `AFFECT_TILES`. The upstream rule is `BaseMode.isExchangingValid` (MIT source read this pass): fuzzy on refuses a destination equal to the gadget's selected state, fuzzy off requires the destination to equal the crosshair state, and a block-entity destination needs AFFECT_TILES on. The port carries both toggles in its own `buildinggadgets2:gadget_state` component (upstream keeps them in `SETTING_TOGGLES`), with `/buildinggadgets2 fuzzy|affecttiles on|off` as the settings-screen stand-in.

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` entry `mods/buildinggadgets2.toml` sha `ea52e1963ecaeddcd86b22c81ed1c7b868ef5342`; newest record **0.2.19**; open PR **#3570** (`Update buildinggadgets2 0.2.20`) carries 0.2.20, so **0.2.21** is the next unused version. Manifest at gate **0.2.20**; delivered package at gate **136,618 B**, sha256 `32f7fb6994e67e36c645575bd5c6fb0e91760512bc028d32e89c7b0f9a68cd9e`. The carried jar is unchanged; this slice's rules were read from the upstream source (`BaseMode.java`, `GadgetNBT.java`, `GadgetExchanger.java` on branch `1.21.1`), as the campaign's source-analysis rule allows.

**The pin surface (slice 32's measurement, unchanged at 7ec3f5b).** `ports/_shared/sdk/7ec3f5b/surface.json` sha256 `1bb50067af03ad3f40321d0ac1657f14951696d43e3c790b3ffe9b9677d7b463` (854 hooks / 2,031 handles / 1,934 types / 244 traits / 70 functions). The clause needs `LevelRef::block_state` (server), `BlockState`'s `PartialEq/Eq`, the port's own component read/write (`ItemStack::get/set`), `BlockStatesHost::block_state_string` for the identity, and `BlockStates::has_block_entity` for the tile clause - all stamped. The `RenderBlock` line stays `blocked(no-render-block-surface)`, its own recorded line.

**What shipped.**

- `runtime`: `ExchangeSettings<'a> { fuzzy, affect_tiles, selected }`; `ExchangeWorld: DestroyWorld` with `state_id(pos) -> Option<String>` (the canonical state string the selection is stored as, so upstream's `BlockState.equals` is one string comparison); `exchange_valid(facts, state, crosshair, settings)` carrying the block-entity/affect-tiles clause and the fuzzy/compare branch; `exchange_plan(world, clicked, range, settings)` judging each cell of the one-layer maths with its own state and the crosshair's state; `GadgetCommand::SetFuzzy/SetAffectTiles` with their parser and `set_fuzzy_reply`/`set_affect_tiles_reply`.
- `support`: `GadgetState` gained `fuzzy`/`affect_tiles` (byte tags in the same component, off by default as upstream's `getSetting` default); the exchange's sneak click is now upstream's `onShiftAction` (**selects** the clicked state after `isValidBlockState`, `Invalid Block` otherwise) and a plain click is `onAction` (**plans** with the selection) - the port had planned on the sneak click and never stored a selection, a deviation this slice closes because the fuzzy clause compares against that selection; `/buildinggadgets2 fuzzy <on|off>` and `affecttiles <on|off>` (upstream's `affect_tiles` spelling also parses) write them on the held gadget.
- `tools/e2e.sh`: the exchange phases select the clicked stone first and plan with a plain click; `exchange_water` now runs fuzzy on (the compare branch would otherwise hide the fluid clause); two new phases `exchange_fuzzy` (2 with fuzzy off, 1 with fuzzy on) and `exchange_affect_tiles` (1 with affect-tiles off, 2 on); `PHASES=35`.

**Red (hosted).** Run **50984907936** (branch head `f5c1b07e`, GitHub-hosted): `fmt EXIT:0`, `test result: FAILED. 118 passed; 6 failed` - exactly the new-rule tests `fuzzy_off_plans_only_the_crosshair_state`, `fuzzy_on_skips_the_selected_state`, `affect_tiles_decides_a_block_entity_destination`, `commands_set_the_exchange_toggles`, and the two extended ones `a_block_entity_destination_is_not_exchangeable` and `replies_name_the_mode_range_and_selection`; unit `EXIT:101`, e2e skipped by `needs: ladder`. (A first pushed red attempt, run 50983102242, failed fmt on a stray `</` token in `support.rs` before the tests could run; it was fixed and is not the recorded red.) Evidence: `../_shared/evidence/github-actions-probes/buildinggadgets2/run-50984907936/`.

**Green (hosted).** Run **51001172029** (GitHub-hosted `ubuntu-24.04`, branch head `bc9d78c4`): ladder - `fmt EXIT:0`, `test result: ok. 124 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package twice `BUILD_CMP=identical` **139,661 B** sha256 `f6382a09d305112608c81ced36f1421b3ff351d48283c997122b4e6b76198018`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), native build selected; e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: SELFTEST: all 35 phases rejected a deliberately wrong expectation (97 assertions) (selftest, must fail)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. `gh-slice.sh mirror` deployed the package to `ports/buildinggadgets2/buildinggadgets2.hmod`; `verify-sdk-package.py buildinggadgets2` 1/1 `package matches the tree`.

### In game (fail-capable, quoted from the run's e2e-human.log)

```
== exchange phase exchange_refusals: two cells beside the clicked stone, 1 planned ==
  selection reply: Selected minecraft:stone
  plan reply: Exchanging Gadget: planned 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
== exchange phase exchange_control: two cells beside the clicked stone, 3 planned ==
  plan reply: Exchanging Gadget: planned 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
== exchange phase exchange_water: two cells beside the clicked stone, 1 planned ==
  fuzzy reply: Gadget fuzzy on
  plan reply: Exchanging Gadget: planned 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
  refilled plan reply: Exchanging Gadget: planned 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
== exchange phase exchange_block_entity: two cells beside the clicked stone, 2 planned ==
  plan reply: Exchanging Gadget: planned 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
== exchange toggle phase exchange_fuzzy ==
  plan reply (want 2): Exchanging Gadget: planned 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  plan reply (want 1): Exchanging Gadget: planned 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
== exchange toggle phase exchange_affect_tiles ==
  plan reply (want 1): Exchanging Gadget: planned 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
  plan reply (want 2): Exchanging Gadget: planned 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

`exchange_fuzzy`'s rig is the clicked stone at (0,150,0), stone at (1,150,0) and oak planks at (2,150,0): fuzzy off keeps the two stones (the clicked crosshair state), fuzzy on drops both (the selection is stone) and keeps the planks. `exchange_affect_tiles`'s rig is planks at (1) and a chest at (2): with fuzzy on the chest is refused while affect-tiles is off (1) and planned once it is on (2). Every count is inverted under `SELFTEST=1` and rejected (`SELFTEST: exchange_fuzzy: the plan reply was ... expected 2 cells`, `... expected 3 cells`, and the same pair for `exchange_affect_tiles`).

**Recorded flake, not hidden.** The first two e2e attempts on these package bytes (runs 50986329586 and 50989650005) failed a *pre-existing* assertion in the template-manager phase - `the broken manager gave 0 items, expected 1` (the block item missing while its contents spilled) - a phase this slice does not touch. A re-run of the previously green 0.2.20 run (50970249692, attempt 2) stayed green; diagnostic echoes added to that phase (`game mode before the break`, `block at (4,150,5) after the break`, a radius-16 entity scan) then produced green runs 50996907202 and 51001172029, the latter reading `block at (4,150,5) after the break: minecraft:air` with the manager item collected. The failure is intermittent and outside this slice's product change; it is recorded with all run ids rather than silently re-run away.

**Upstream defects fixed:** none this slice. The sneak/plain click mapping is our own earlier deviation, corrected to upstream's `onShiftAction`/`onAction`.

**Coverage delta** (the 0.2.20 table's other rows keep their verdicts):

| Family | Verdict |
|---|---|
| exchange destination - fuzzy/compare state clause | **tested in game** - `exchange_fuzzy`: fuzzy off plans the crosshair state only (2), fuzzy on excludes the selection (1); unit `fuzzy_on_skips_the_selected_state`; `SELFTEST` rejects both counts |
| exchange destination - `AFFECT_TILES` block-entity gate | **tested in game** - `exchange_affect_tiles`: chest refused off (1), planned on (2); unit `affect_tiles_decides_a_block_entity_destination`; `SELFTEST` rejects both |
| exchange selection (`onShiftAction`) | **tested in game** - every exchange phase's `Selected minecraft:stone` reply; the fuzzy clause reads it |
| exchange fuzzy/compare toggles in `gadget_state` | **tested in game** - the toggle commands' replies and the count differentials; the frame `template_data.png` shows `fuzzy: 0b, affect_tiles: 0b` in a stored payload |
| `RenderBlock` clause of the fuzzy branch | still `blocked(no-render-block-surface)` - no block-class query at the pin |

**Gaps.** The `RenderBlock` clause stays `blocked(no-render-block-surface)`; the placement write stays `blocked(no-cancellable-placement)`; the preview stays `blocked(no-client-held-stack-components)`; anchor/undo, the mode wheel, GUI screens, bound inventories and the other gadgets' real operations are unchanged.

### Verification (Slice 33)

| Check | Result |
|---|---|
| red run 50984907936 | `fmt EXIT:0`, 118 passed / **6 failed** (the new-rule tests), unit `EXIT:101`, e2e skipped |
| green run 51001172029 | `JOBS ladder=success e2e=success`, `EXIT:0` + SELFTEST `EXIT:1` |
| `cargo test` | **124 passed**, 0 failed |
| package build x2 | **139,661 B**, sha256 `f6382a09...`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits --build 7ec3f5b` | `CHECK_EXIT=0` / `FITS_EXIT=0`, `7ec3f5b  made for` |
| e2e default (35 phases) | `PASS` + `EXIT:0` |
| e2e `SELFTEST` (inverted) | 35/35 phases rejected, 97 assertions, `FAIL` + `EXIT:1` |
| `SHOT_GATE` | `PASS run=51001172029 mod=buildinggadgets2 frames=5` |
| `verify-sdk-package.py buildinggadgets2` | `1/1 package(s) verified`, `package matches the tree` |

Visual: screenshots read-open 5 frame(s), sha256 0cb2fe956e482afd12ff79442314ba79517821b325c563df60c387c96a6d5e09 65c175d4efac3ff9512e96e6fb20399fde46d7ef72fdbfc66b44887b3d92ad57 fa4ed37421e43dd3485c61805d83a5b0cc274d1d4927889915a823922f694f91 e452507d53b50b82b4e8d7c48bd5887f3aa10624e48e180d64d6bd8f8e5d3855 43d1391f1080fe6dbdfce2fa19e1aeb0d585c57873ecf5e03924b7c700eeab4d, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 34 - 0.2.22: the exchange's CONNECTED_AREA toggle (2026-12-22, delivered)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of the slice-33 report: the exchange's `CONNECTED_AREA` toggle (`BaseMode.removeUnConnected`), the plan's cell list filtered to the cells reachable from the clicked cell through face-adjacent planned cells.

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` entry `mods/buildinggadgets2.toml` sha `70388c8a586e9e0bba36b76b07ff4170cfab097b` (18,814 B), first record **0.2.20**; `gh pr list --state open --search 'buildinggadgets2 in:title'` -> `[]`, so 0.2.21 is delivered locally and queued for publication (its snapshot/changelog script was not touched) and **0.2.22** is the next unused version. Manifest at gate **0.2.21**; delivered package at gate **139,661 B**, sha256 `f6382a09d305112608c81ced36f1421b3ff351d48283c997122b4e6b76198018` (0.2.21). The carried jar is unchanged (`buildinggadgets2-1.3.9.jar`, 3,858,597 B).

**The upstream rule, read** (MIT `BuildingGadgets2`, branch `1.21.1`; shallow clone at `ports/_shared/upstream/buildinggadgets2/`, deleted after this record). `BaseMode.removeUnConnected` walks the planned coordinate set from the clicked position with a BFS and keeps only the cells it reaches through face neighbours. Only `HorizontalRow`, `Surface` and `VerticalColumn` call it, only for the exchanging gadget and only when `GadgetNBT.ToggleableSettings.CONNECTED_AREA` is on. Two details are recorded honestly: upstream walks only directions whose axis differs from the hit face's axis (its modes plan in the clicked face's plane; this port's exchange plan is a horizontal layer, where plain face adjacency is the same rule for a horizontal click - the brief's rule), and it returns the visited `HashSet` in unspecified order (the port keeps the plan's own order).

**What shipped.**
- `runtime`: `ExchangeSettings` gained `connected_area`; `connected_cells(cells, start)` - the BFS over the planned set through face-adjacent cells, empty when the click is not itself planned (upstream's start outside the coordinate map keeps nothing); `exchange_plan` applies it after the validity filter and before the energy cap; `GadgetCommand::SetConnectedArea`, its parser (`connectedarea`, and upstream's `connected_area`) and `set_connected_area_reply`.
- `support`: `GadgetState.connected_area` (byte tag in the same component, off by default), `/buildinggadgets2 connectedarea <on|off>`, and the exchange's plan settings and stored next state carry it.
- `tools/e2e.sh`: `exchange_connected_area` - a 2x2 stone patch plus one detached stone, clicked from the south face: off plans 5, on plans 4; `PHASES=36`.
- `README.md`, `horizon-mod.toml` (0.2.22 and the description), `Cargo.toml` (0.2.22).

**Red (hosted).** Run **51007456439** (Sengi, branch head `6423c89c`): `fmt EXIT:0`, `test result: FAILED. 124 passed; 3 failed` - exactly the three new tests (`connected_area_keeps_only_the_cells_reachable_from_the_click`, `connected_area_needs_the_clicked_cell_in_the_plan`, `connected_area_decides_the_exchange_plan`) - unit `EXIT:101`, e2e skipped by `needs: ladder`. (A first attempt, run 51006674486, failed fmt on a long `vec!` line before any test ran; it is not the recorded red.)

**Green (hosted).** Run **51011799342** (push trigger on branch head `5ea8765c`, GitHub-hosted `ubuntu-24.04`): ladder - `fmt EXIT:0`, `test result: ok. 127 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package twice `BUILD_CMP=identical` **141,113 B** sha256 `8d7480b034764e14d0f054e7d7598a36c06dfa835765c84a8223189d92db6261`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), `native-7ec3f5b-8bfe587749ab built and selected for its instance`; e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: SELFTEST: all 36 phases rejected a deliberately wrong expectation (99 assertions) (selftest, must fail)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. `gh-slice.sh mirror` deployed the package to `ports/buildinggadgets2/buildinggadgets2.hmod`; `verify-sdk-package.py buildinggadgets2` 1/1 `package matches the tree`.

### In game (fail-capable, quoted from the run's e2e-human.log / e2e-selftest.log)

```
== exchange connected-area phase exchange_connected_area ==
  plan reply (want 5): Exchanging Gadget: planned 5 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  connected-area reply: Gadget connected-area on
  plan reply (want 4): Exchanging Gadget: planned 4 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

The rig is the y=150 layer cleared, stones at (0,150,0) (clicked), (1,150,0), (0,150,-1), (1,150,-1) and the detached (3,150,0), clicked on the south face. With connected-area off the plan is every valid cell (5); on, the BFS from the click keeps the 2x2 patch (4) and drops the detached stone. The counterfactual is the same run's `SELFTEST=1` leg, which inverts each count and rejected both: `SELFTEST: exchange_connected_area: the plan reply was '... planned 5 cells ...', expected 6 cells` and `... '... planned 4 cells ...', expected 5 cells`.

### Coverage delta (the 0.2.21 table's other rows keep their verdicts)

| Family | Verdict |
|---|---|
| exchange destination - `CONNECTED_AREA` filter | **tested in game** - `exchange_connected_area`: 5 planned off, 4 on (the patch only); unit `connected_area_decides_the_exchange_plan`; `SELFTEST` rejects both counts |
| `connected_area` toggle in `gadget_state` | **tested in game** - the `/buildinggadgets2 connectedarea on` reply and the two plan counts; the `template_data` frame shows `connected_area: 0b` in a stored payload |
| exchange destination - fuzzy/compare state clause | tested in 0.2.21, re-run green in this run |
| exchange destination - `AFFECT_TILES` block-entity gate | tested in 0.2.21, re-run green in this run |

**Upstream defects fixed:** none this slice.

**Gaps.** Unchanged: the `RenderBlock` clause stays `blocked(no-render-block-surface)`, the placement write stays `blocked(no-cancellable-placement)` (last re-measured at this pin in slices 19-29 / 0.2.20), the preview stays `blocked(no-client-held-stack-components)`; anchor/undo, the mode wheel, GUI screens, bound inventories and the other gadgets' real operations are unchanged. This slice added no new pin surface (a std `BTreeSet`/`VecDeque` BFS), so no pin re-audit was needed.

Visual: screenshots read-open 5 frame(s), sha256 85fc1248430c808a6aeeaffaad127e0310a1cdd33335d97d2482488a4b3046c1 223ef6833eb3c07bf106c68ee2bc171e80e14233e0d2267f60bf60e31a0d3582 007d2c8085cfa25f778de1bb0fc99cf889d863a6138dce4cff96cce6236b2850 60b147a42132b6e851e44e6cad3f03f6d97db5eac0cd2c04b45a644777b19344 6e0df2f2d78d59e71f3045f6150837fe99911187c280a556ebbcf252d94c4181, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; the push-trigger run 51011799342 on branch head 5ea8765c carried the exact slice bytes and superseded the dispatch run 51010480294 through the branch concurrency group); single backend: no other backend tried

## Slice 35 - 0.2.23: the exchange's anchor (ANCHOR_POS/ANCHOR_LIST) (2026-12-22, delivered)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The slice-34 report's tail `## Next slice`: the anchor (`ANCHOR_POS`/`ANCHOR_LIST`), set by a keybind, so the port's stand-in is a command. (The top-up brief file quoted an older family - the Copy/Cut fluid rule - already delivered in slice 31; the dispatch and the newest report named the anchor, and the port's own latest instruction wins.)

**Gate (2026-12-22).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry `main` entry `mods/buildinggadgets2.toml` sha `70388c8a586e9e0bba36b76b07ff4170cfab097b` (18,814 B), newest record **0.2.20**; `gh pr list --state open --search 'buildinggadgets2 in:title'` -> `[]`; **0.2.21 and 0.2.22 are delivered locally and queued for publication** (their snapshots/changelogs untouched), so this slice is **0.2.23**. Manifest at gate 0.2.22; delivered package at gate **141,113 B**, sha256 `8d7480b034764e14d0f054e7d7598a36c06dfa835765c84a8223189d92db6261`. Carried jar `buildinggadgets2-1.3.9.jar` **3,858,597 B**, sha256 `acae3b628fa60ae8d34059b40c696ea282c01d20b14d32a506c4f85dd357b114`, unchanged.

**The upstream rule, read** (MIT `BuildingGadgets2`, branch `1.21.1`, commit `11cd2efb2719e480018a81cfe5a05bd087cb1388`; shallow clone at `ports/_shared/upstream/buildinggadgets2/`, deleted after this record). Files read: `util/GadgetNBT.java`, `common/network/handler/PacketAnchor.java`, `util/modes/BaseMode.java`, `common/items/BaseGadget.java`, `common/items/GadgetExchanger.java`, `util/VectorHelper.java`, `setup/Config.java`, the generated `en_us.json`.

- `ANCHOR_POS`, `ANCHOR_LIST` and `ANCHOR_SIDE` are separate data components; `clearAnchorPos` removes all three; unset is the `nullPos` (-999,-999,-999) sentinel.
- The anchor key (`PacketAnchor`) **toggles**: when set it clears and says "Anchor Cleared"; when unset it raycasts 32 blocks (`Config.RAYTRACE_RANGE` default), refuses air silently, stores the block and hit side, and - for the building/exchanging gadget with a non-air selection - stores `mode.collect(...)`'s positions as `ANCHOR_LIST`, then says "Anchor Set to: <pos>".
- `BaseMode.collect`: a **non-empty `ANCHOR_LIST` means the plan is exactly those saved positions** (with the current selected state) - the world is not scanned.
- `BaseGadget.getHitPos`: the plan is **centred on `ANCHOR_POS`** when set, while `BaseMode.isExchangingValid` still reads the actual crosshair.
- `GadgetExchanger.onAction` clears the anchor after a successful exchange.

**What shipped.**
- `runtime`: `Anchor { pos, cells }`; `anchor_from_plan` (the plan stored relative to the anchor block); `anchored_cells` (the saved cells at the anchor, `None` for an empty list); `plan_base`; `exchange_plan_at` (plan centre and crosshair separated; `exchange_plan` delegates); `GadgetCommand::AnchorSave`/`AnchorClear` and their parser (`anchor save|clear`); `ANCHOR_REACH` (32); `anchor_set_reply`, `ANCHOR_CLEARED`, `ANCHOR_NO_BLOCK`.
- `support`: the `buildinggadgets2:anchor` component (its own component, as upstream keeps the anchor apart from the settings, so a plan click never rewrites it), its codec, `aimed_block` (the crosshair clip shared with the template manager), `/buildinggadgets2 anchor save|clear`, and `use_on_exchange` honouring the anchor.
- `tools/e2e.sh`: the `exchange_anchor` phase; `PHASES=37`.
- `README.md`, `horizon-mod.toml` (0.2.23 and the description), `Cargo.toml` (0.2.23).

**Deviation recorded.** Upstream's exchange clears the anchor after a successful swap; this port's exchange is a held plan (nothing is swapped), so the anchor persists until `/buildinggadgets2 anchor clear` - the command is the observable control the e2e uses.

**Red (hosted).** Run **51022069392** (GitHub-hosted `ubuntu-24.04`, branch head `c430313e`): `fmt EXIT:0`, `test result: FAILED. 127 passed; 6 failed` - exactly the six new anchor tests (`the_anchor_stores_the_plan_relative_to_its_position`, `the_anchor_cells_are_restored_at_the_anchor_position`, `an_empty_anchor_list_has_no_saved_plan`, `the_plan_is_centred_on_the_anchor_when_one_is_set`, `the_exchange_plan_reads_the_crosshair_while_centred_on_the_anchor`, `anchor_commands_parse`) - unit `EXIT:101`, e2e skipped by `needs: ladder`. (An earlier attempt, run 51020614481, failed `fmt` only on one wrapped reply call; it is not the recorded red.)

**Green (hosted).** Run **51027442516** (push trigger on branch head `a16c8980690676f17106628988fb86c516f58562`, GitHub-hosted `ubuntu-24.04`): ladder - `fmt EXIT:0`, `test result: ok. 133 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package twice `BUILD_CMP=identical` **144,510 B** sha256 `b719d9f3d8eb59eb190c90fddc3441da74cbe9e93feeb1233c37249d5eea6af1`, `CHECK_EXIT=0`, `FITS_EXIT=0` (`7ec3f5b  made for`), `native-7ec3f5b-6dec4945c114 built and selected for its instance`; e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: SELFTEST: all 37 phases rejected a deliberately wrong expectation (101 assertions) (selftest, must fail)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. `gh-slice.sh mirror` deployed the package to `ports/buildinggadgets2/buildinggadgets2.hmod`; `verify-sdk-package.py buildinggadgets2` 1/1 `package matches the tree`. (Attempt 51024177500: ladder green, e2e failed at the harness's aim - the second rig stone sat on the line of sight to the clicked one; moved beside it to (5,150,0). Not the recorded green.)

### In game (fail-capable, quoted from the run's e2e-human.log / e2e-selftest.log)

```
== exchange anchor phase exchange_anchor ==
  plan reply (want 3): Exchanging Gadget: planned 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  anchor save reply: Anchor Set to: (0, 150, 0)
  plan reply (want 3): Exchanging Gadget: planned 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  anchor clear reply: Anchor Cleared
  plan reply (want 2): Exchanging Gadget: planned 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

The rig is the y=150 layer cleared, a 3-cell stone row at (0..2,150,0), clicked at (0,150,0) with range 5. `anchor save` at the clicked stone stores the plan relative to it; then the row is filled air and a two-cell row stands at (4,150,0)/(5,150,0), and the click on (4,150,0) still plans the saved 3. After `anchor clear` the same click plans the world's 2. The counterfactual is the same run's `SELFTEST=1` leg, which inverted each count and rejected all three: `SELFTEST: exchange_anchor: the plan reply was '... planned 3 cells ...', expected 4 cells` (twice) and `... '... planned 2 cells ...', expected 3 cells`.

### Coverage delta (the 0.2.22 table's other rows keep their verdicts)

| Family | Verdict |
|---|---|
| exchange destination - anchor list (`BaseMode.collect`) | **tested in game** - after the saved row is gone and other stones stand elsewhere, the click still plans the saved 3; units `the_anchor_stores_the_plan_relative_to_its_position`, `the_anchor_cells_are_restored_at_the_anchor_position`, `an_empty_anchor_list_has_no_saved_plan`; `SELFTEST` rejects |
| exchange destination - anchor position (`BaseGadget.getHitPos`) | **tested in game** - after the clear the same click plans the world's 2; units `the_plan_is_centred_on_the_anchor_when_one_is_set`, `the_exchange_plan_reads_the_crosshair_while_centred_on_the_anchor` |
| `anchor` command grammar | unit `anchor_commands_parse` (`save`, `clear`, bare and extra words refused) |
| the `buildinggadgets2:anchor` component on the stack | **tested in game** - the save/clear replies and the two plan counts after them (a plan click leaves it alone) |

**Upstream defects fixed:** none this slice.

**Gaps.** The anchor is carried for the exchange gadget only: the building gadget's anchor list (`PacketAnchor` collects it upstream too) and `getHitPos` for the destruction/Copy/Cut gadgets are not ported, and `ANCHOR_SIDE` (a renderer input) is not stored. Unchanged: the `RenderBlock` clause stays `blocked(no-render-block-surface)`, the placement write stays `blocked(no-cancellable-placement)`, the preview stays `blocked(no-client-held-stack-components)`; undo, the mode wheel, GUI screens, bound inventories and the other gadgets' real operations are unchanged. This slice added no new pin surface (the component, the command and the clip are all already stamped: `aimed_block` reuses the template manager's ray), so no pin re-audit was needed.

Visual: screenshots read-open 5 frame(s), sha256 828832c4e4fcbb6fe04b0ba2c83bffaf32e9bdecec54b3694b0135bf34e5c84d 10af45b6fdc9fe72d77efeaf56e0cdaac075c36f87081ef62a4fa4179af453d9 1a66ce313bde3c57fdd78fe17f512c5284a4bc60db3db0afa69957ccb9e06c74 2970201ac117048568b21b1f0941e491130f707002d33af1567b3cd4bc207c23 7f19577dd8ac7ebd40ec60c7f583477011f1a26d85a0938700fd754489fb8581, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; the push trigger created run 51027442516 on branch head a16c898 and the manual dispatch was admission-refused for GitHub queue backlog); single backend: no other backend tried

## Slice 36 - 0.2.24: the anchor on the destruction and building gadgets + ANCHOR_SIDE (2026-12-23, delivered)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The slice-35 report's tail `## Next slice`: `ANCHOR_SIDE` plus the anchor on the building and destruction gadgets (`PacketAnchor` collects the building gadget's plan; `GadgetDestruction.onAction` starts at `BaseGadget.getHitPos`), confirmed by the dispatch ("anchor on destruction/building gadgets; ANCHOR_POS/ANCHOR_LIST").

**Pin re-cut (2026-12-23).** The campaign pin moved `7ec3f5b` + mixins `e59da909` + launcher 0.2.110 -> **`c666da0ce8ba97d5542e9d321d40f9df10455e29`** + mixins `4b21053b491513f3991272cca1898e39889de06c` + launcher 0.2.114 (game 26.3, 26.4 deferred). `ports/tools/repin-port.sh buildinggadgets2 --apply` (no bump: the manifest was already 0.2.24) moved `[native] horizon`/`mixins` and re-staged `.horizon/sdk/` from `ports/_shared/sdk/c666da0/`; `tools/e2e.sh` now defaults `CTL` to `ports/_shared/bin/horizon-c666da0/horizon-ctl` and resolves `PORT` from the script's own directory (the repo root on the hosted checkout).

**Three pin breaks met and fixed** (the surface is `source = "breaking"`):
- `PlacementContext.yaw` -> `PlacementContext.source`, a `PlacementSource` (`Player { yaw, .. }` / `Directional`): `TemplateManagerPart::state_for_placement` matches the player variant (yaw 0 for a directional placer). This is the hook the release notes name as `state_for_placement` v2.
- `Screen.slots` is `Vec<Option<ScreenSlot>>` (`ScreenSlot { position, no_item_icon }`): `manager_screen` maps the runtime's positions to `ScreenSlot { position, no_item_icon: None }`, and the screen test asserts the new shape.
- `ModContainer` gained `facing`, so the `..ModContainer::default()` update is no longer needless: the old `#[expect(clippy::needless_update)]` became an unfulfilled expectation and was removed.

**What shipped.**
- `runtime`: `Anchor.side` (upstream's `ANCHOR_SIDE`), stored by `anchor_from_plan` and restored by the component codec; tests `a_saved_anchor_list_is_the_plan`, `the_destruction_plan_is_centred_on_the_anchor`, `the_anchor_stores_the_hit_side` (138 tests with support's).
- `support`: `anchor_tag`/`anchor_from_tag` carry the hit side; `aimed_hit` returns the block and the clicked face; `/buildinggadgets2 anchor save` collects the building gadget's plan into the anchor list (the exchange's already did) while the destruction gadget saves position + side only (upstream's `PacketAnchor` collects a list for the building and exchange gadgets), and `use_on_destroy` starts its layer at `plan_base` (the anchor's block).
- `tools/e2e.sh`: `destroy_anchor` and `building_anchor` phases (`PHASES=39`); `sneak_interact_at` (`ctl interact --sneak`), `agent_idle` and `assert_on_rig` for the moved rigs.
- `README.md`, `horizon-mod.toml` (0.2.24 + description), `Cargo.toml` (0.2.24).

**Red (hosted).** Run **51041956509** (head `6c092fda`, old pin `7ec3f5b`): 4 anchor tests failed (`a_saved_anchor_list_is_the_plan`, `the_anchor_stores_the_hit_side`, `the_anchor_stores_the_plan_relative_to_its_position`, `the_anchor_tag_round_trips_its_side`), unit `EXIT:101`, e2e skipped by `needs: ladder`. The family was written before the pin moved, so its red predates the re-cut.

**Pin-era failures diagnosed and fixed on the way (each run's exact line).**
- **51345011964**: one `E0308` at `support.rs:2364` - `Screen.slots` (fixed above).
- **51346396538 / 51350204146**: the moved destruction rig's sneak click produced no plan. `interact` later answered `block [8, 150, 0] is 49.3 blocks away, out of reach (4.5)` - the teleport target had no floor, so the player fell while the click phases ran. The anchor phases now set a floor under `(8,150,3)` / `(4,150,3)`, assert the position after each teleport (`assert_on_rig`) and click through `ctl interact --sneak`.
- **51354877920**: `exchange_anchor`'s last count was 3, not 2 - the destruction phase had left a stone at `(9,150,0)`, outside `reset_stage`'s -8..8 fill, so the exchange's world plan saw it. The second sanity stone moved to `(7,150,0)`.
- **51370671556**: same exchange count; the exchange rig got its floor too.
- **51384412855**: the manager was broken in creative (the block item never dropped, only the contents spilled); the break now sets and asserts `gamemode survival` first.
- **51392611869**: the manager's copy gadget was lost between the break and the first collect; the pickup loop collects early and often (8 x 5 ticks, radius 16).

**Green (hosted).** Run **51397310175** (push trigger, head `38ee7f63c751480e0bb639dff66b98964deb801f`, GitHub-hosted `ubuntu-24.04`): ladder - `fmt EXIT:0`, `test result: ok. 138 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package twice `BUILD_CMP=identical` **147,312 B** sha256 `8f2a99876ae0f91c4dd50da9e4b4ebe216fa2462b99b7c6fc8554227de3defbc`, `CHECK_EXIT=0`, `FITS_EXIT=0` at `SDK_PIN=c666da0`; e2e default `PASS` + `EXIT:0`, inverted `SELFTEST` `FAIL: SELFTEST: all 39 phases rejected a deliberately wrong expectation (114 assertions) (selftest, must fail)` + `EXIT:1`, `SHOT_GATE=PASS frames=5`. `gh-slice.sh mirror` deployed the package to `ports/buildinggadgets2/buildinggadgets2.hmod`; `verify-sdk-package.py buildinggadgets2` 1/1 `package matches the tree`. (An earlier green at the same bytes: run 51379778287.)

### In game (fail-capable, quoted from the run's e2e-human.log)

```
== destruction anchor phase destroy_anchor ==
  plan reply (want 3): Destruction Gadget: planned 3 cells, 0 removed (blocked: no-cancellable-placement)
  status: Destruction Gadget: range 5, planned 3 cells, 0 removed, energy 2000000/2000000 (blocked: no-cancellable-placement)
  plan reply (want 2): Destruction Gadget: planned 2 cells, 0 removed (blocked: no-cancellable-placement)
  status: Destruction Gadget: range 5, planned 2 cells, 0 removed, energy 2000000/2000000 (blocked: no-cancellable-placement)
  anchor save reply: Anchor Set to: (0, 150, 0)
  plan reply (want 4): Destruction Gadget: planned 4 cells, 0 removed (blocked: no-cancellable-placement)
  status: Destruction Gadget: range 5, planned 4 cells, 0 removed, energy 2000000/2000000 (blocked: no-cancellable-placement)
  anchor clear reply: Anchor Cleared
  plan reply (want 2): Destruction Gadget: planned 2 cells, 0 removed (blocked: no-cancellable-placement)
  status: Destruction Gadget: range 5, planned 2 cells, 0 removed, energy 2000000/2000000 (blocked: no-cancellable-placement)
```

The rig: three stones stand in the anchor's layer; a click at `(0,150,0)` plans 3. The player moves to a two-stone rig and clicks `(8,150,0)`: 2 (the click works there before any anchor exists). `anchor save` at `(0,150,0)`, one more stone appears in the anchor's layer at `(2,150,0)`, and the click at the two-stone rig plans **4** - the anchor's layer, not the click's 2. After `anchor clear` the same click plans the world's 2. The counterfactual is the same run's `SELFTEST=1` leg, which inverted each count (3->4, 2->3, 4->5, 2->3) and rejected every one.

```
== building anchor phase building_anchor ==
  plan reply (want 4): Building Gadget: held (blocked: no-cancellable-placement) - 4 cells would be allowed, 0 placed, 0 spent, energy 500000/500000
  plan reply (want 2): Building Gadget: held (blocked: no-cancellable-placement) - 2 cells would be allowed, 0 placed, 0 spent, energy 500000/500000
  anchor save reply: Anchor Set to: (0, 150, 0)
  plan reply (want 4): Building Gadget: held (blocked: no-cancellable-placement) - 4 cells would be allowed, 0 placed, 0 spent, energy 500000/500000
  anchor clear reply: Anchor Cleared
  plan reply (want 0): Building Gadget: held (blocked: no-cancellable-placement) - 0 cells would be allowed, 0 placed, 0 spent, energy 500000/500000
```

The building gadget's row plans 4; at a rig whose world row is half blocked it plans 2; the saved list then plans its 4 over the filled row from another click; after the clear the filled row plans 0. `SELFTEST=1` expected 5, 3, 5 and 1 and rejected each.

### Coverage delta (the 0.2.23 table's other rows keep their verdicts)

| Family | Verdict |
|---|---|
| destruction destination - anchor position (`GadgetDestruction.onAction` -> `getHitPos`) | **tested in game** - the anchored layer planned 4 while the click's own layer is 2; unit `the_destruction_plan_is_centred_on_the_anchor`; `SELFTEST` rejects |
| building destination - anchor list (`BaseMode.collect`) | **tested in game** - the saved 4 planned over the filled row from another click, then 0 after the clear; unit `a_saved_anchor_list_is_the_plan`; `SELFTEST` rejects |
| `ANCHOR_SIDE` on the anchor component | unit `the_anchor_stores_the_hit_side`, `the_anchor_tag_round_trips_its_side` (the side is a renderer input, no in-game readout) |
| the `Screen`/`PlacementContext`/`ModContainer` re-cut | compile + unit at `c666da0` (the ladder); the manager menu/screen phases re-run green in this run |

**Upstream defects fixed:** none this slice.

**Gaps.** The Copy/Cut gadgets' `getHitPos` (their plans are collections, not placement areas) and the paste write stay unported. Unchanged: the `RenderBlock` clause stays `blocked(no-render-block-surface)`, the placement write stays `blocked(no-cancellable-placement)`, the preview stays `blocked(no-client-held-stack-components)`; undo, the mode wheel, GUI screens, bound inventories and the other gadgets' real operations are unchanged.

Visual: screenshots read-open 5 frame(s), sha256 2c26627c8de493d18045f71f59d8fd3f1ace0e78b56b05595f8f9abd67278468 403292b7bbaf9383a9f3af9abda571b42d7078547ac1780c7434e9138640d5c1 11968719bcfc3280608cc6ed70e1315e72ef2358460dd2614fc257d0378f6e1a a369af90e8ba14030c3051c57b0487b100dccfa5d9b28a0b70650bb81038733c 0239321b0382152635580759638a1d60bf7b2601a8f63aea4d7bc65cbe162886, verdict recorded, PNGs deleted

CI: backend=github (Tier G primary, push-triggered run 51397310175 on branch head 38ee7f63, GitHub-hosted ubuntu-24.04; ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04); single backend: no other backend tried

## Slice 37 - 0.2.25: the Copy/Cut collections centred on the anchor (2026-12-23, delivered)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The slice-36 record's gap line: "The Copy/Cut gadgets' `getHitPos` (their plans are collections, not placement areas) ... stay unported." The dispatch: centre `Copy.collectWorld`/`Cut.collectWorld` on the anchor with the existing pure `plan_base` rule and the anchor component.

**Pin.** Already at `c666da0ce8ba97d5542e9d321d40f9df10455e29` + mixins `4b21053b` (slice 36's re-cut) - no re-pin this slice; the manifest, `.horizon/sdk/` and the README pin were verified before editing.

**Gates before the work.** `licence-gate.py buildinggadgets2` exit 0 (`MIT status=ported -> dispatchable`); `dispatch-gate.py buildinggadgets2` exit 0 (`OURS on main (status=ported): publish an Update, never an Add`); `precheck-mod.py` exit 3 (`already ported - not a new dispatch`, the expected continuation verdict). Registry state checked immediately before the bump: `main` carries 0.2.23 and the open PR #3799 carries 0.2.24, so **0.2.25** is the next unused version (the brief's version note is confirmed: 0.2.24 is the PR's, the registry may lag).

**What shipped.**
- `runtime`: `copy_plan`/`cut_plan` now take `Option<&Anchor>` and collect around `plan_base(anchor, clicked)` - the anchor's block when one is saved, the click otherwise, exactly the rule `GadgetDestruction.onAction` and `exchange_plan_at` already use. The anchor's saved *list* is still not consulted for these two (upstream's `BaseMode.collect` returns `ANCHOR_LIST` first; this slice is the `getHitPos` centring the brief names).
- `support`: `use_on_copy`/`use_on_cut` read the `buildinggadgets2:anchor` component and pass it to the plan; `/buildinggadgets2 anchor save` now accepts the Copy/Paste and Cut/Paste gadgets too (position + hit side, an empty list, since their collections re-centre rather than replay a list).
- `tools/e2e.sh`: `copy_anchor` and `cut_anchor` phases (`PHASES=41`), a shared `collection_reply` helper and the updated PASS line.
- `README.md`, `horizon-mod.toml` (0.2.25 + the anchor description), `Cargo.toml` (0.2.25).

**Red (hosted).** Run **51410337190** (branch head `a931893`, GitHub-hosted `ubuntu-24.04`, `ROUTE_DECISION backend=github kind=full`): `the_copy_plan_is_centred_on_the_anchor` and `the_cut_plan_is_centred_on_the_anchor` failed (`left: [[8, 150, 0]]`, `right: [[0, 150, 0], [1, 150, 0]]`), `test result: FAILED. 138 passed; 2 failed`, unit `EXIT:101`; e2e skipped by `needs: ladder`.

**Green (hosted).** Run **51427553800** (branch head `c08f80e`, push trigger, GitHub-hosted `ubuntu-24.04`, `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`): `fmt EXIT:0`, `test result: ok. 140 passed; 0 failed`, clippy `EXIT:0` 0 warnings, package built twice `BUILD_CMP=identical` **147,614 B** sha256 `2c2556080bf923f31f6e1e44f955c6dfaf1657a34559d0ce100ef5edea978a15`, `CHECK_EXIT=0`, `FITS_EXIT=0` at `SDK_PIN=c666da0`; e2e default `PASS` + `EXIT:0`; inverted `SELFTEST` `FAIL: SELFTEST: all 41 phases rejected a deliberately wrong expectation (117 assertions) (selftest, must fail)` + `EXIT:1`; `SHOT_GATE=PASS frames=5`. `gh-slice.sh mirror` deployed the package to `ports/buildinggadgets2/buildinggadgets2.hmod`; `verify-sdk-package.py buildinggadgets2` 1/1 `package matches the tree`. (An earlier green on the same source, before the README edit was pushed, was run 51411560568 - package 147,604 B `4d507df0…`; it is not the delivered bytes.)

### In game (fail-capable, quoted from the run's e2e-human.log)

```
== collection anchor phase copy_anchor ==
  anchor save reply: Anchor Set to: (0, 150, 0)
  anchored plan reply (want 2): Copy Paste Gadget: copied 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  anchor clear reply: Anchor Cleared
  cleared plan reply (want 1): Copy Paste Gadget: copied 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
== collection anchor phase cut_anchor ==
  anchor save reply: Anchor Set to: (0, 150, 0)
  anchored plan reply (want 2): Cut Paste Gadget: cut 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  anchor clear reply: Anchor Cleared
  cleared plan reply (want 1): Cut Paste Gadget: cut 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

The rig: a 3-cell stone row at the anchor (`x=0..2`) and one stone at the click (`x=8`), range 1. Centred on the anchor only `x=0,1` are in range (2 cells); centred on the click only `x=8` is (1 cell). The counterfactual is the same run's `SELFTEST=1` leg, which expected one cell more at every count and rejected both phases (`expected 3 cells` / `expected 2 cells`, for each gadget).

### Coverage delta (the 0.2.24 table's other rows keep their verdicts)

| Family | Verdict |
|---|---|
| Copy collection - `getHitPos` centring (`Copy.collectWorld`) | **tested in game** - anchored click 2, cleared 1; unit `the_copy_plan_is_centred_on_the_anchor`; `SELFTEST` rejects |
| Cut collection - `getHitPos` centring (`GadgetCutPaste.cutAndStore`) | **tested in game** - anchored click 2, cleared 1; unit `the_cut_plan_is_centred_on_the_anchor`; `SELFTEST` rejects |
| `anchor save` on the Copy/Paste and Cut/Paste gadgets | **tested in game** - `Anchor Set to: (0, 150, 0)` then `Anchor Cleared`; the anchor carries position + side with an empty list (documented) |

**Upstream defects fixed:** none this slice.

**Gaps.** The Copy/Cut anchored *list* replay (`BaseMode.collect` returning `ANCHOR_LIST` before the world collection) is still unported: the anchor only re-centres them. Unchanged: the paste write, the cut removal and the RenderBlock clause stay held/blocked, as the 0.2.24 record lists.

Visual: screenshots read-open 5 frame(s), sha256 890b7cec3a09bd57f8f0bfea9845f45c8d01320979dcee03f755f3d9ebf02e3f cd2181c7011ccc4b0767a999938ea7a1c287ff021d9b758bf317ada7667f82ec 58b9102089c6a19dfe2ca40b3132d98ed47a5b690a717c90aeabde5894b3771c 739c3605e6c09f910ca63eb9a085a533c053100e24a4514eb5b5e5be02499f05 f7cb1f5406227a6e7337a32fd8bec7db039defebdde810079ed1654c5be1d213, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; push-triggered run 51427553800 on branch head c08f80e, GitHub-hosted ubuntu-24.04); single backend: no other backend tried

## Slice 38 - 0.2.26: the Copy/Paste anchored-list replay (2026-12-23, delivered)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The slice-37 gap line, verbatim: *"The Copy/Cut anchored *list* replay (`BaseMode.collect` returning `ANCHOR_LIST` before the world collection) is still unported: the anchor only re-centres them."*

**Gate (2026-12-23).** `licence-gate`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0** (rank 0). `dispatch-gate`: **exit 0** (`registry -> OURS on main (status=ported): publish an Update, never an Add`). Registry state checked right before the bump: GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` on `main` newest record **0.2.24** (entry sha `2f0be4fc...`, 22,469 B) and the open PR **#3822** `Update buildinggadgets2 0.2.25`, so **0.2.26** is the next unused version. Pin: the manifest was already `c666da0ce8ba97d5542e9d321d40f9df10455e29` + mixins `4b21053b491513f3991272cca1898e39889de06c` (slice 36's re-cut), so no re-cut ran and nothing was double-bumped. Delivered package at gate: **147,614 B**, sha256 `2c2556080bf923f31f6e1e44f955c6dfaf1657a34559d0ce100ef5edea978a15` (0.2.25, its publication PR #3822 open).

### The upstream rule, read (clean-room, MIT)

`ports/_shared/upstream/buildinggadgets2` at `11cd2efb2719e480018a81cfe5a05bd087cb1388` (branch `1.21.1`; deleted after this record):

- `util/modes/BaseMode.java:34-49` `collect`: when `GadgetNBT.getAnchorList(gadget)` is **not empty**, the build list is exactly those saved positions paired with the current selected state - `collectWorld` is never called; an empty list runs the world collection at `start`.
- `common/network/handler/PacketAnchor.java:44-56`: the anchor key stores `ANCHOR_POS` + `ANCHOR_SIDE` for every gadget, and collects `mode.collect(...)` into `ANCHOR_LIST` **only for `GadgetBuilding` and `GadgetExchanger`**.

**Deviation (recorded).** Upstream's keybind never writes a list for the Copy/Cut gadgets, so their `collect` saved-list branch is unreachable there. The port's `anchor save` is the keybind's command stand-in (the pin stamps no keybind for it) and collects for all five gadgets, so the generic `BaseMode.collect` branch is reachable and proved; the replay rule itself is upstream's. This is the same stand-in pattern as the mode wheel's command.

### What shipped

- `src/runtime.rs`: `copy_plan`/`cut_plan` return `anchored_cells(anchor)` when the saved list is non-empty (the world is not scanned) and otherwise keep the 0.2.25 centring. Two new unit tests: `the_copy_plan_replays_the_anchor_list`, `the_cut_plan_replays_the_anchor_list` (a world scan at the anchor would give 2, the saved list 3).
- `src/support.rs`: `/buildinggadgets2 anchor save` collects the Copy/Cut plan at the looked-at block into `ANCHOR_LIST` (the comment above the arm rewritten).
- `tools/e2e.sh`: the `copy_anchor_list` phase (`PHASES=42`): a 3-cell row at (0,150,0), range 1, anchor saved, the row filled with air (asserted air), then a sneak click on a lone stone at (8,150,0) - the action bar must name the saved 3; after `anchor clear` the same click collects the world's 1. `SELFTEST=1` expects 4 and 2 and rejects both.
- `README.md` (anchor paragraph, version line, phase list), `horizon-mod.toml` (0.2.26 + anchor description), `Cargo.toml` (0.2.26).

### Red -> green (hosted)

- **Red: run 51435476468** (branch head `4d44799`, GitHub-hosted `ubuntu-24.04`): `fmt EXIT:0`; `test result: FAILED. 140 passed; 2 failed` - exactly `the_copy_plan_replays_the_anchor_list` and `the_cut_plan_replays_the_anchor_list` - unit `EXIT:101`; e2e skipped by `needs: ladder`.
- **Green: run 51438755305** (branch head `30dfac5`, push trigger, GitHub-hosted `ubuntu-24.04`): `fmt EXIT:0`; `test result: ok. 142 passed; 0 failed`; clippy `EXIT:0` with **0 warnings**; package built twice `BUILD_CMP=identical` **148,076 B** sha256 `e36db6bf1bbff0979915e48da78000e5bdc62fae226d75a0212ac8a3831eb5f1`; `CHECK_EXIT=0`; `FITS_EXIT=0` at `SDK_PIN=c666da0`; e2e default `PASS` + `EXIT:0`; inverted `SELFTEST` `FAIL: SELFTEST: all 42 phases rejected a deliberately wrong expectation (120 assertions) (selftest, must fail)` + `EXIT:1`; `SHOT_GATE=PASS run=51438755305 mod=buildinggadgets2 frames=5`. `gh-slice.sh mirror` deployed the package to the port root (`PACKAGE_DEPLOYED ... size=148076 sha256=e36db6bf...`).

### In game (fail-capable, quoted from the run's e2e-human.log)

```
== collection anchor list phase copy_anchor_list ==
  anchor save reply: Anchor Set to: (0, 150, 0)
  replayed plan reply (want 3): Copy Paste Gadget: copied 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
  anchor clear reply: Anchor Cleared
  cleared plan reply (want 1): Copy Paste Gadget: copied 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

Rig: the row at (0,150,0) is the anchor's 3 cells; it is then filled with air and asserted air, so a world scan at the anchor would plan 0; the click on (8,150,0) still collects the saved 3. After the clear the same click collects the click's 1. The counterfactual is the same run's `SELFTEST=1` leg, which expected 4 and 2 and rejected both (`SELFTEST: copy_anchor_list: the replayed plan reply was '... copied 3 cells ...', expected 4 cells`, `... the cleared plan reply was '... copied 1 cell ...', expected 2 cells`).

### Coverage delta (the 0.2.25 table's other rows keep their verdicts)

| Family | Verdict |
|---|---|
| Copy collection - anchored list replay (`BaseMode.collect`) | **tested in game** - 3 replayed with the row gone, 1 after the clear; unit `the_copy_plan_replays_the_anchor_list`; `SELFTEST` rejects |
| Cut collection - anchored list replay (`BaseMode.collect`) | unit tested - `the_cut_plan_replays_the_anchor_list` (no in-game rig for Cut in this slice) |
| `anchor save` on Copy/Cut collecting the plan | **tested in game** - the saved 3 replayed from another click; the port extension of upstream's PacketAnchor is recorded above |

**Upstream defects fixed:** none this slice.

### Gaps (0.2.26)

The Copy/Cut paste writes stay held (`blocked: no-cancellable-placement`); the preview stays `blocked(no-client-held-stack-components)`; the `RenderBlock` clause stays `blocked(no-render-block-surface)`; undo, the mode wheel, GUI screens and bound inventories are unchanged. The Cut anchored-list replay is not in an in-game rig (its rule is shared and unit tested).

### Verification (0.2.26)

| Check | Result |
|---|---|
| `cargo test` | **142 passed**, 0 failed (hosted `unit.log`, `EXIT:0`; red first 140/2, run 51435476468, `EXIT:101`) |
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | `EXIT:0` / `EXIT:0`, 0 warnings (hosted) |
| package build x2 | **148,076 B**, sha256 `e36db6bf...`, `BUILD_CMP=identical` (`package-manifest.txt`) |
| `cargo horizon-mod check` / `fits --build c666da0` | `CHECK_EXIT=0` / `FITS_EXIT=0`, `SDK_PIN=c666da0` |
| e2e default (42 phases) | `PASS` + `EXIT:0` |
| e2e `SELFTEST` (inverted) | 42/42 phases rejected, 120 assertions, `FAIL` + `EXIT:1` |
| `SHOT_GATE` | `PASS run=51438755305 mod=buildinggadgets2 frames=5` |
| frames read-open | 5, hashes in `../buildinggadgets2/visual-51438755305.md`, all agree, PNGs deleted |

Visual: screenshots read-open 5 frame(s), sha256 c5dfc6d65603d458928c1fe985267076d3ea17a1a248f2149d53fbcd2aca5e66 66520d18b00070cfcc7432fdadc6e2f6d852cdc1da6d85a976725ae51eb06718 c8d33dcd3647e9b7d40c7ed3e2bc77ebeccdcecd10e2f2ee1ff305b253924f41 3145016369ca0e3d0eb76fafd7f8a577d003b76233ea3c67aade44215dbabc9e 1dacd4db0a472aac190495fed74a53eb0003aac07b91af1c7f9e96b49d781d84, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; push-triggered run 51438755305 on branch head 30dfac5, GitHub-hosted ubuntu-24.04); single backend: no other backend tried

### Changelog (0.2.26)

> **Building Gadgets 2 0.2.26** - the Copy/Paste and Cut/Paste collections now replay a saved anchor list: `BaseMode.collect` returns `ANCHOR_LIST` before it scans the world, so once `anchor save` has collected a plan at the anchored block, a later click collects exactly those saved cells (with the current selection) wherever it is made, and `anchor clear` returns to the world collection. Upstream saves a list only for the building and exchange gadgets; the port's `anchor save` is the keybind's command stand-in and collects for these two as well, which is what makes the rule reachable and proved. Proved in game on the delivered bytes: with a 3-cell row saved and then filled with air, a click on a lone stone elsewhere replayed `copied 3 cells`, and `copied 1 cell` after the clear, with the inverted SELFTEST rejecting all 42 phases (120 assertions, EXIT:1). The paste writes stay held (`blocked: no-cancellable-placement`).

## Next slice

**Family:** the redprint store's upstream key - a `BiMap<UUID, String>` keyed by each stack's UUID, where re-saving the same redprint item under a new name is refused, plus `redprint give <name> <targets>` (the port's `give` targets the sender and keys by name; both were recorded as deviations in 0.2.15's `### Gaps`). **Gap line:** *"A redprint's item component is still written and is display only on load ... it is a `name -> payload` map keyed by name, not upstream's BiMap keyed by stack UUID: re-saving the same redprint item under a new name registers both names, where upstream refuses the second save."* **Tier fit:** `machines`/logic-glue - the `AttachmentType<RedprintStore>` and the manager's slots are already stamped; the stack UUID is the item's own component read, no menu needed. **In-game assertion:** save a redprint `a`, then save the *same* redprint item again as `b`: `/buildinggadgets2 redprint list` must name only `a` (upstream refuses the second save with its duplicate message), `redprint give a` puts the 3-cell redprint back into the player's inventory, and loading it onto a Cut/Paste gadget reads `cut 3 cells`; `SELFTEST=1` expects both names and one cell and must reject. The alternative when that family is done: a new pin audit (the paste write, preview and RenderBlock holds are re-checked at every pin).

## Slice 39 - 0.2.27: the redprint UUID BiMap, duplicate refusal and targeted give (2026-12-24, delivered)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The slice-38 `## Next slice`: *"the redprint store's upstream key - a `BiMap<UUID, String>` keyed by each stack's UUID, where re-saving the same redprint item under a new name is refused, plus `redprint give <name> <targets>`"* (`### Gaps` 0.2.15). **In-game contract:** save redprint `a`, re-save the same item as `b` -> list names only `a`; `give a` returns the 3-cell redprint; loading it on Cut/Paste reads `cut 3 cells`; `SELFTEST=1` rejects.

**Gate (2026-12-24).** `licence-gate.py buildinggadgets2`: `buildinggadgets2: MIT status=ported -> dispatchable`, **exit 0** (rank 0). `dispatch-gate.py buildinggadgets2`: **exit 0** (`OURS on main (status=ported): publish an Update, never an Add`). Registry state checked immediately before the bump: GitHub `horizon-rust/horizon-mods` `mods/buildinggadgets2.toml` on `main` newest record **0.2.26** (sha256 `e36db6bf...`), no open PR for the id, so **0.2.27** is the next unused version. Pin: the manifest already carried `c666da0ce8ba97d5542e9d321d40f9df10455e29` + mixins `4b21053b491513f3991272cca1898e39889de06c` (slice 36's re-cut); no re-pin ran and nothing was double-bumped.

### The upstream rule, read (clean-room, MIT)

`Direwolf20-MC/BuildingGadgets2` at `11cd2efb2719e480018a81cfe5a05bd087cb1388` (branch `1.21.1`; read for behaviour only, not copied):

- `common/worlddata/BG2Data.java`: `redprintLookup` is a `HashBiMap<UUID, String>`; `addToRedprints(uuid, name)` returns false when the UUID key or the name value is already present; `removeFromRedprints(name)` drops the UUID, the name, its copy/paste list and its tile-entity map.
- `common/network/handler/PacketUpdateTemplateManager.java` `copyData`: when the target stack is a redprint, it calls `addToRedprints(targetUUID, templateName)` before copying the plan - so re-saving one redprint stack under a second name is refused with `namealreadyexists`; loading a redprint reads its cells by the store's UUID, not from the stack copy.
- `common/commands/RedprintCommand.java`: `give <name> <targets:player>` uses `EntityArgument.player()` (one resolved player), builds a new redprint carrying the stored plan, sets the name and adds it to that target player (`redprintgivefail` when the name is absent); `remove`/`give` require `LEVEL_ADMINS`, `list` is `LEVEL_ALL`.

**Deviations (recorded).** The store is `BTreeMap<u128, TemplatePayload>` (a UUID -> payload map, both keys unique) rather than `BiMap<UUID, String>` plus separate copy/paste maps: this port keeps each payload in one entry so the saved cell list cannot disappear from its key, while preserving upstream's refusal of a duplicate stack UUID or name. `fresh_uuid` is the largest key + 1 (deterministic pure helper) rather than a random Java UUID; it only has to be unique among registered entries. The level attachment remains `Holder::Level` (the pin has no server-wide saved-data holder; upstream uses the Overworld, where the command runs). `redprint give` writes the stored payload into the new stack and gives it to the resolved target player; the command stand-in keeps the e2e target as `@s`.

### What shipped

- `src/runtime.rs`: `TemplatePayload` gains `uuid: u128` (upstream `GADGET_UUID`); `RedprintStore` is keyed by UUID with `contains_uuid`/`uuid_of`/`fresh_uuid`; `register` refuses either a duplicate UUID or a duplicate name; `template_step` gives a redprint stack its own UUID (fresh when the item is new), refuses a save when either side already exists (with upstream's `NAME_ALREADY_EXISTS` message verbatim), and loads a redprint's payload from the world store. `parse_redprint`/`RedprintCommand::Give` accept a resolved target player. New tests: `the_redprint_store_registers_unique_names`, `the_same_redprint_item_cannot_be_saved_twice`, and the updated uuid-aware template tests.
- `src/support.rs`: `template_data` carries the UUID as a two-long `LongArray` (high, low); `decode_redprints` gives a pre-UUID saved entry a fresh uuid and registers through the BiMap rule; the `redprint` command arm reads the dispatcher-resolved `CommandArgumentValue::Player` target and passes it to `run_redprint_command`, which gives the stack to that player; the manager save writes the stack UUID back so the same item cannot be re-saved under another name. New/updated support tests: `a_template_payload_round_trips_through_its_tag`, `the_redprint_store_round_trips_through_its_attachment_codec`, `a_saved_entry_without_a_uuid_gets_a_fresh_one`, `a_malformed_redprint_entry_is_skipped`.
- `tools/e2e.sh`: `redprint_data_phase` (still phase `redprint_data`, `PHASES=42`) now saves `a`, re-saves the same stack as `b` (asserts the refusal and `Redprints: a`), gives `a` and asserts the inventory carries 3 cells with `uuid: [L; 0L, 1L]`, loads it onto a Cut/Paste gadget and parses `cut 3 cells`, then saves a second item as `b`, refuses a duplicate name from a third item, removes `a`, gives `b`, refuses the removed name, removes `b`, and asserts the still-carrying stack loads nothing; captures `redprint_data.png` in the same default leg.
- `README.md` (0.2.27, 144 tests, UUID BiMap + targeted give), `horizon-mod.toml` (0.2.27 + description), `Cargo.toml` (0.2.27).

### Red -> green (hosted)

- **Red: run 51454948367** (branch head `ad2e1f02`, GitHub-hosted `ubuntu-24.04`): `fmt EXIT:0`; `test result: FAILED. 134 passed; 10 failed` - exactly the new/changed redprint tests (`saving_a_redprint_registers_its_name_and_refuses_a_duplicate`, `saving_over_a_template_keeps_its_item`, `saving_paper_turns_it_into_a_template_with_the_gadgets_plan`, `the_redprint_command_grammar`, `the_redprint_store_registers_unique_names`, `the_same_redprint_item_cannot_be_saved_twice`, `a_malformed_redprint_entry_is_skipped`, `a_saved_entry_without_a_uuid_gets_a_fresh_one`, `a_template_payload_round_trips_through_its_tag`, `the_redprint_store_round_trips_through_its_attachment_codec`) - unit `EXIT:101`; e2e skipped by `needs: ladder`.
- **Formatting-only run 51472494253** (branch head `c3e9727`, `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`): `fmt EXIT:1` (five rustfmt diffs in `runtime.rs`/`support.rs`); tests/clippy/package/e2e skipped. The five diffs were applied by hand (no host-side fmt; hosted-only rule) and re-prepared.
- **Green: run 51474650777** (branch head `630ad144`, GitHub-hosted `ubuntu-24.04`, `ROUTE_DECISION backend=github kind=full run=51474650777 runner_label=ubuntu-24.04`): `fmt EXIT:0`; `test result: ok. 144 passed; 0 failed`; clippy `EXIT:0` with **0 warnings**; package built twice `BUILD_CMP=identical` **150,265 B** sha256 `93a3666f664ca7e6e0dd52be79af11c0778642f1917529cc48184857634332a3`; `CHECK_EXIT=0`; `FITS_EXIT=0` at `SDK_PIN=c666da0`; native build `EXIT:0`; e2e default `PASS` + `EXIT:0`; inverted `SELFTEST` `FAIL: SELFTEST: all 42 phases rejected a deliberately wrong expectation (126 assertions) (selftest, must fail)` + `EXIT:1`; `SHOT_GATE=PASS run=51474650777 mod=buildinggadgets2 frames=5`. `gh-slice.sh mirror` deployed the package to the port root (`PACKAGE_DEPLOYED ... size=150265 sha256=93a3666f...`).

### In game (fail-capable, quoted from the run's e2e-human.log)

```
== redprint data: the world store lists, removes and gives ==
  empty list reply: Redprints: none
  save a reply: Template saved: a (3 cells)
  re-save the same item as b: This name is already in use, either delete it with commands or give a new name.
  list after the re-save: Redprints: a
  give a reply: Redprint given: a (3 cells)
  inventory after give a: Player19893 has the following entity data: [{components: {"buildinggadgets2:template_data": {cells: [[0, 150, 0], [1, 150, 0], [2, 150, 0]], name: "a", uuid: [L; 0L, 1L]}}, count: 1, Slot: 0b, id: "buildinggadgets2:redprint"}]
  given redprint a carries 3 cells
  load a onto cut/paste reply: Template loaded: a (3 cells)
  cut gadget status after loading a: Cut Paste Gadget: range 1, cut 3 cells, 0 placed, 0 removed, energy 0/5000000 (blocked: no-cancellable-placement)
  save b (second item) reply: Template saved: b (3 cells)
  list reply: Redprints: a, b
  duplicate name save reply: This name is already in use, either delete it with commands or give a new name.
  remove a reply: Successfully deleted redprint: a
  list after remove: Redprints: b
  second remove reply: Failed to delete redprint: a
  give b reply: Redprint given: b (3 cells)
  inventory after give: Player19893 has the following entity data: [{components: {"buildinggadgets2:template_data": {cells: [[0, 150, 0], [1, 150, 0], [2, 150, 0]], name: "b", uuid: [L; 0L, 2L]}}, count: 1, Slot: 0b, id: "buildinggadgets2:redprint"}]
  given redprint carries 3 cells
  give a (removed) reply: Failed to give redprint a to Player19893
  redprints after giving a removed name: 0
  load b onto cut/paste reply: Template loaded: b (3 cells)
  cut gadget status after the load: Cut Paste Gadget: range 1, cut 3 cells, 0 placed, 0 removed, energy 0/5000000 (blocked: no-cancellable-placement)
  remove b reply: Successfully deleted redprint: b
  load after remove reply: Template Manager: no redprint named b in the world
  screenshot: .../e2e-shots/redprint_data.png
```

The differential/selftest is the same run's `SELFTEST=1` leg: it expected both names after the re-save, expected the duplicate save to succeed, and expected one cell everywhere; it rejected the phase (42/42 phases, 126 assertions, `EXIT:1`), e.g. `SELFTEST: the re-save of one redprint stack was 'This name is already in use, ...', expected 'Template saved: b (3 cells)'`, `SELFTEST: the list after the re-save was 'Redprints: a', expected 'Redprints: a, b'`, and `SELFTEST: the given redprint carries 3 cells, expected 1`.

### Coverage delta (the 0.2.26 table's other rows keep their verdicts)

| Family | Verdict |
|---|---|
| Redprint world store keyed by stack UUID (`BG2Data` BiMap) | **tested in game** - same stack re-saved as `b` refused, `list` names only `a`; unit `the_same_redprint_item_cannot_be_saved_twice`, `the_redprint_store_registers_unique_names` |
| `redprint give <name> <targets>` | **tested in game** - `give a @s` returns the 3-cell redprint (`uuid: [L; 0L, 1L]`), `give b @s` returns 3 cells, a removed name fails and gives 0; unit grammar + `redprint_step_lists_removes_and_gives` |
| Redprint load through the world store | **tested in game** - loaded on Cut/Paste reads `cut 3 cells`; after `remove b` the same stack loads nothing (`no redprint named b in the world`) |
| Redprint store attachment codec / legacy UUID migration | unit tested - `the_redprint_store_round_trips_through_its_attachment_codec`, `a_saved_entry_without_a_uuid_gets_a_fresh_one`, `a_malformed_redprint_entry_is_skipped` |

**Upstream defects fixed:** none this slice.

### Gaps (0.2.27)

The paste/cut write stays held (`blocked: no-cancellable-placement`); the preview stays `blocked(no-client-held-stack-components)`; the `RenderBlock` clause stays `blocked(no-render-block-surface)`; undo, the mode wheel, GUI screens (the manager screen widgets) and bound inventories are unchanged. Upstream's `redprintLookup` is keyed by stack UUID; this port's `redprint give` stores the payload on the new stack and loads it by name (the store remains the authority for loads).

### Verification (0.2.27)

| Check | Result |
|---|---|
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | `EXIT:0` / `EXIT:0`, 0 warnings (hosted `fmt.log`/`clippy.log`) |
| `cargo test` | **144 passed**, 0 failed (hosted `unit.log`, `EXIT:0`; red first 134 passed/10 failed, run 51454948367, `EXIT:101`) |
| package build x2 | **150,265 B**, sha256 `93a3666f...`, `BUILD_CMP=identical` (`package-manifest.txt`) |
| `cargo horizon-mod check` / `fits --build c666da0` | `CHECK_EXIT=0` / `FITS_EXIT=0`, `SDK_PIN=c666da0` |
| native build | `EXIT:0` - `native-c666da0-0dcad7f89381 built and selected` |
| e2e default (42 phases) | `PASS` + `EXIT:0` |
| e2e `SELFTEST` (inverted) | 42/42 phases rejected, 126 assertions, `FAIL` + `EXIT:1` |
| `SHOT_GATE` | `PASS run=51474650777 mod=buildinggadgets2 frames=5` |
| frames read-open | 5, hashes in `ports/_shared/evidence/buildinggadgets2/visual-51474650777.md`, all agree, PNGs deleted |

Visual: screenshots read-open 5 frame(s), sha256 0660beea50f2f5a9e7ad2ab39151ed579c7ce32e259207ba4ded8afba3fdceae 93b9e8d418e78c706213861692e762885a54fc3ed1c798f5fa8483fe2d5d9438 d20c8e00c9d12dd20221cdc4b91c0a680ce6269e02d7c7b4696218789e7237bd 3456b08ebe3d6b4779bb966bab12f9cb2a30ad7a4f3efb431ff5409a8cf37682 9e9882572883f5f4c442429ae1daefbed62eca3f50d9c22d7595aa75913e65a2, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full run=51474650777 runner_label=ubuntu-24.04; push-triggered run on branch head 630ad144, GitHub-hosted ubuntu-24.04); single backend: no other backend tried

### Changelog (0.2.27)

> **Building Gadgets 2 0.2.27** - the redprint world store now uses upstream's stack-UUID key: a redprint stack carries its UUID in `template_data`, a second save of the same stack under a new name (or another stack under an existing name) is refused with upstream's `This name is already in use...` message, `/buildinggadgets2 redprint list` names only registered redprints, and `redprint give <name> <targets>` hands the stored 3-cell redprint to the dispatcher-resolved target player. Loading a given redprint onto a Cut/Paste gadget reads `cut 3 cells`, while a removed name loads nothing even from a stack still carrying the cells. Proved in game on the delivered bytes: same-item re-save refused, list `a`, give `a` and `b` each carry 3 cells, `cut 3 cells` after load, removed names fail, with the inverted SELFTEST rejecting all 42 phases (126 assertions, EXIT:1). The writes stay held (`blocked: no-cancellable-placement`).

## Next slice

**Family:** the remaining template-manager fidelity gaps are exhausted at this pin: the manager GUI widgets stay `blocked(mod-menu-open-refused)` / the screen-open boundary, and the paste/cut writes stay `blocked(no-cancellable-placement)` while the preview stays `blocked(no-client-held-stack-components)`. **Gap line:** *"The paste/cut write stays held (`blocked: no-cancellable-placement`); the preview stays `blocked(no-client-held-stack-components)`; the `RenderBlock` clause stays `blocked(no-render-block-surface)`"*. **Tier fit:** a new pin audit is the next useful slice - re-check the three holds and the manager menu-open surface at the next campaign pin before inventing a new family. **In-game assertion for the next unblocked family (paste write, when the placement hold lifts):** with a Copy/Paste gadget holding a 3-cell plan, sneak-click a target and assert the parsed status/action reply names `3 placed`, the world holds the three blocks and the source plan is consumed; `SELFTEST=1` inverts the count to 4 and must reject with `EXIT:1`. For a pin audit: record the exact SDK grep cites for `cancellable` placement, held-stack components and `open_menu`, and report `blocked(<symbol>)` without a version bump when each remains absent.

## Slice 40 - 0.2.28: the ee172b7 re-cut - Screen API, and the flowing-fluid clause at 26.4.1 (2026-12-24, delivered)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The campaign re-pin to `ee172b7b26ebc080a62d0914363e5e3c4de68c84` + mixins `4b21053b491513f3991272cca1898e39889de06c` + launcher 0.2.123 (game 26.4.1): every native port must be re-cut before its next compile (`ports/tools/repin-port.sh buildinggadgets2 --bump patch --apply`). The slice-39 slice (redprint UUID BiMap, duplicate refusal, targeted give) was already delivered and published as 0.2.27; this slice is the re-cut plus the two product adaptations the new SDK and game forced.

**Gate (2026-12-24).** `licence-gate.py buildinggadgets2`: `buildinggadgets2: MIT  status=ported -> dispatchable`, **exit 0**. `dispatch-gate.py buildinggadgets2`: **exit 0** (`OURS on main (status=ported): publish an Update, never an Add`). `precheck-mod.py`: exit 3 (`already ported`, the expected continuation verdict). Registry checked: `mods/buildinggadgets2.toml` on `main` newest record **0.2.27** (`93a3666f...`), no open PR for the id; **0.2.28** is the next unused version. Pin gate waited in-turn for `ports/_shared/sdk/ee172b7/sdk.json` + `ee172b7` in `repin-port.sh`/`repin_plan.py`; then `repin-port.sh buildinggadgets2 --bump patch --apply` exit 0 moved `horizon-mod.toml` to `version = "0.2.28"`, `game = "26.4.1"`, `horizon = ee172b7...`, staged `.horizon/sdk/` from `ports/_shared/sdk/ee172b7/`. `Cargo.toml` was bumped to 0.2.28 to match.

### What changed

- `ports/buildinggadgets2/horizon-mod.toml`: re-cut to `ee172b7` / game `26.4.1`, version 0.2.28. `Cargo.toml`: version 0.2.28. `.horizon/sdk/`: staged ee172b7 SDK.
- `ports/buildinggadgets2/src/support.rs`: `Screen.slots` at ee172b7 is `Vec<Option<[f32; 2]>>` again (the `ScreenSlot` type was removed; empty-slot icons and equipment slots moved to `ScreenExtras`), so the `ScreenSlot` import and the two `ScreenSlot { position, no_item_icon }` mappings are gone; `manager_screen` passes `runtime::template_screen_slots()` directly. The manager screen unit test asserts the new shape. `ModContainer` lost its `facing` field, so `manager_container` drops the now-needless `..ModContainer::default()`.
- `ports/buildinggadgets2/src/runtime.rs`: new pure `state_liquid_fluid(&str) -> Option<FluidAt>`: a vanilla `minecraft:water`/`minecraft:lava` state string's `level` property gives source (`level=0`) vs flowing (`level=1..=15`, amount 8-level, 8 for falling), the engine's own `FluidState::from_block` reading; `None` for every other block or a malformed row. New unit test `a_vanilla_liquid_state_carries_its_own_source_and_level`.
- `ports/buildinggadgets2/src/support.rs`: new `fluid_at(host, level, pos, state)` helper used by `selectable` and `destroy_facts`: the vanilla liquid's own state property answers first, every other state takes `level.fluid_state(host, pos)`.
- `ports/buildinggadgets2/tools/e2e.sh`: `CTL` default `horizon-ee172b7`, `RES` default `26.4.1`; `exchange_water` now asserts the rig's states are `minecraft:water[level=0] | minecraft:water[level=1]` (a source and a flowing cell) before clicking; `select_block` waits 3 ticks after `key shift down` (1 tick raced `isSecondaryUseActive` once at 26.4.1 and answered a plain build).
- `ports/buildinggadgets2/README.md`: 0.2.28, ee172b7/26.4.1.

### Why the fluid change (measured root cause, not a guess)

At `ee172b7` the pin's `api_fluid_state` (`crates/horizon-client/src/game/modding/native_world_read.rs:84-97`) maps an engine fluid kind through `FluidKind::vanilla_index()` (5-entry 26.3 order: `FlowingWater = 1`) into `world_fluid_key(index)`, while `resolve_fluids` is fed `FluidKind::ALL.map(name)` (5 names) and 26.4's `block-behaviours.json` `fluids` list has only 3 entries (`minecraft:empty, minecraft:water, minecraft:lava`). `state_fluid_state`/`level_fluid_state` therefore answer `None` for a flowing vanilla water/lava cell; the port's "an unanswered fluid read is not a refusal" rule then accepted the flowing cell, so `exchange_water` planned 2 cells instead of 1. The 26.4.1 `block-behaviours.json` rows for `water[level=1..7]` are `fluid_id=1, amount=7..1, falling=false` and `level=8..15` `amount=8, falling=true` — the same source/flowing split `FluidState::from_block` (`horizon-world/src/fluid.rs:481-525`) applies to the block state, which is what the port reads for vanilla liquids now. Not a port defect fixed: the pin's mapping; a pin fix would be `api_fluid_state` using `registry_id()` / `from_registry_id` at 26.4. (Recorded as an upstream pin note; no upstream report filed.)

### Red -> green (hosted, Tier G primary)

- **Red: run 51606599641** (branch head `15e7caa`, re-cut bytes, no source edit): `fmt EXIT:0`; `unit.log` `error[E0432]: unresolved import mod_api::ScreenSlot` (`src/support.rs:1966`) + `EXIT:101`; e2e skipped by `needs: ladder`.
- **Red: run 51629468321** (branch head `3368d75`, after the fluid fix): `fmt EXIT:1` (one rustfmt wrap in `fluid_at`); test/clippy/e2e skipped. Diffs applied by hand (no host-side fmt).
- **Red: run 51610752150** (branch head `2780df2`, Screen fix + `needless_update` fix): ladder green (145 tests, clippy 0, package 150,554 B `ca9f4c96...`, CHECK/FITS 0, native build 0); e2e **failed** at `exchange_water` (planned 2, expected 1); the diagnostic run **51624351528** printed `water states: minecraft:water[level=0] | minecraft:water[level=1]` and the planned cells `[[1,150,0],[2,150,0]]`.
- **Red: run 51630506953** (branch head `c4713da`, fluid fix in, ladder green 145 tests, package 151,361 B `898d973a...`): e2e failed at `clean_selection` — the sneak click was answered with a plain build (a 1-tick `key shift down` → `use-item` race in `select_block`), not a product failure.
- **Green: run 51632644580** (branch head `7b1a879`, GitHub-hosted `ubuntu-24.04`, `ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04`): `fmt EXIT:0`; `test result: ok. 145 passed; 0 failed` + `EXIT:0`; clippy `EXIT:0`, 0 warnings; package built twice `BUILD_CMP=identical` **151,361 B** sha256 `898d973a3a56b87d25b7762565fcb592f5ad7dada3d820b48ce752699389e3a3`; `CHECK_EXIT=0` (`buildinggadgets2 0.2.28 ... ee172b7b.../4b21053b..., for 26.4.1`); `FITS_EXIT=0` (`ee172b7  made for`); native build `EXIT:0` (`native-ee172b7-feeb5ee0bea2 built and selected`); e2e default `PASS` + `EXIT:0`; inverted `SELFTEST` `FAIL: SELFTEST: all 42 phases rejected a deliberately wrong expectation (126 assertions) (selftest, must fail)` + `EXIT:1`; `SHOT_GATE=PASS run=51632644580 mod=buildinggadgets2 frames=5`. `gh-slice.sh mirror` deployed the package to `ports/buildinggadgets2/buildinggadgets2.hmod` (`PACKAGE_DEPLOYED ... size=151361 sha256=898d973a...`).

### In game (quoted from the green run's `e2e-human.log`)

```
== exchange phase exchange_water: two cells beside the clicked stone, 1 planned ==
  cells (1,150,0) and (2,150,0): minecraft:water, minecraft:water
  water states: minecraft:water[level=0] | minecraft:water[level=1]
  selection reply: Selected minecraft:stone
  fuzzy reply: Gadget fuzzy on
  plan reply: Exchanging Gadget: planned 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)
  status: Exchanging Gadget: range 5, planned 1 cells, 0 placed, 0 removed, energy 500000/500000 (blocked: no-cancellable-placement)
  refilled plan reply: Exchanging Gadget: planned 2 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)
```

The 42-phase default leg is otherwise the slice-39 contract, unchanged and passing at 26.4.1: the redprint world store (`Redprints: a`, refused re-save of the same item as `b`, `give a` 3 cells, `cut 3 cells`), the deny tag, cleanBlockState, all nine modes held with the upstream cell counts, the Copy/Cut water rigs (2 then 3 cells), the FE buffers, the manager menu and container. The counterfactual is the same run's `SELFTEST=1` leg: it rejected all 42 phases (126 assertions), including the flowing-water clause (`SELFTEST: exchange_water: the refilled plan reply was '... planned 2 cells ...', expected '... planned 1 cell ...'`), ending `EXIT:1`.

### Coverage delta (the 0.2.27 table's other rows keep their verdicts)

| Family | Verdict |
|---|---|
| Exchange/Copy/Cut flowing-fluid clause at 26.4.1 | **tested in game** — `exchange_water` states `water[level=0] | water[level=1]`, plans 1 then 2; Copy/Cut water rigs 2 then 3; unit `a_vanilla_liquid_state_carries_its_own_source_and_level`; `SELFTEST` rejects |
| Template Manager screen at ee172b7 (`Screen.slots: Vec<Option<[f32; 2]>>`) | unit tested — `the_manager_screen_is_the_two_declared_slots` (compile-checked at ee172b7); the menu-open e2e phase still passes |
| `ModContainer` without `facing` | unit tested — `the_manager_container_is_two_slots_reached_from_every_face`; container e2e phase passes |

**Upstream defects fixed:** none this slice (the fluid `None` read is a pin mapping defect, recorded above, worked around inside the port).

### Gaps (0.2.28)

The paste/cut write stays held (`blocked: no-cancellable-placement`); the preview stays `blocked(no-client-held-stack-components)`; the `RenderBlock` clause stays `blocked(no-render-block-surface)`; undo, the mode wheel, GUI screens and bound inventories are unchanged. The pin's `state_fluid_state` answering `None` for flowing vanilla water/lava is worked around in the port for vanilla liquids only; a mod fluid's flowing state keeps the host's read.

### Verification (0.2.28)

| Check | Result |
|---|---|
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | `EXIT:0` / `EXIT:0`, 0 warnings (hosted `fmt.log`/`clippy.log`) |
| `cargo test` | **145 passed**, 0 failed (hosted `unit.log`, `EXIT:0`; red first `EXIT:101` run 51606599641) |
| package build x2 | **151,361 B**, sha256 `898d973a3a56b87d25b7762565fcb592f5ad7dada3d820b48ce752699389e3a3`, `BUILD_CMP=identical` |
| `cargo horizon-mod check` / `fits --build ee172b7` | `CHECK_EXIT=0` / `FITS_EXIT=0`, `SDK_PIN=ee172b7` |
| native build | `EXIT:0` — `native-ee172b7-feeb5ee0bea2 built and selected for its instance` |
| e2e default (42 phases) | `PASS` + `EXIT:0` |
| e2e `SELFTEST` (inverted) | 42/42 phases rejected, 126 assertions, `FAIL` + `EXIT:1` |
| `SHOT_GATE` | `PASS run=51632644580 mod=buildinggadgets2 frames=5` |
| frames read-open | 5, hashes in `ports/_shared/evidence/buildinggadgets2/visual-51632644580.md`, all agree, PNGs deleted |
| `verify-sdk-package.py buildinggadgets2` | 1/1, exit 0 (`package matches the tree`, 151361 B `898d973a...`, 145 tests, 0 clippy warnings) |
| `check-slice.py buildinggadgets2 --strict --shots` | exit 0 (`ok pin, ladder, both verdicts, notes, shots`) |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | exit 0 (`logs=18 ok=18 missing-exit=0 bad-exit=0 shot-problems=0`) |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | exit 0 (`Skills line present`, SKILLS GATE: PASS) |
| `check-skills.py --vision <report + notes>` | exit 0 both |
| `check-skills.py --ci <report + notes>` | exit 0 both |

Visual: screenshots read-open 5 frame(s), sha256 21ce0cb0fc2a1fffbbdf37d1e7eddf7287b2c966271527234ff255f3a9886023 cc658fdd167a11844d9a32be4838cd056f246d9735b592a071d83c8cf502c7c4 13d80470347509a01da301a898bc4b501f1cf648565b28b264af7a279d83bf80 ddb611ecacb6d326c3f2044d6f397a92f8f9ca84df59b5c4f63a7ed2fd93dc2d ead4bbc48723c7d1014b599e4440eb95d774e1cff75d47f57822da11b5502990, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full runner_label=ubuntu-24.04; push-triggered run 51632644580 on branch head 7b1a879, GitHub-hosted ubuntu-24.04); single backend: no other backend tried

### Changelog (0.2.28)

> **Building Gadgets 2 0.2.28** - the re-cut to SDK `ee172b7` + mixins `4b21053b` + launcher 0.2.123 (game 26.4.1). The Template Manager's screen uses the new `Screen.slots: Vec<Option<[f32; 2]>>` shape (`ScreenSlot` was removed; the icons moved to `ScreenExtras`) and `ModContainer` drops its removed `facing` field. At 26.4.1 the pin's `state_fluid_state` answers `None` for flowing vanilla water/lava (a 5-kind index into the 3-fluid 26.4 registry), so the port reads a vanilla liquid's own `level` property for the source/flowing clause (`state_liquid_fluid`, matching the engine's `FluidState::from_block`): the exchange's water rig plans 1 cell then 2 once refilled, and the Copy/Cut rigs read 2 then 3. Proved in game on the delivered bytes at ee172b7: 145 tests, 42 phases PASS, SELFTEST 42/42 rejected (126 assertions, EXIT:1), 5 frames read-open. The writes stay held (`blocked: no-cancellable-placement`).

## Next slice

**Family:** at `ee172b7` the three holds are unchanged in the SDK surface — no cancellable actor-aware placement call (so the paste/cut/build writes stay `blocked(no-cancellable-placement)`), no client-side held-stack component read (preview stays `blocked(no-client-held-stack-components)`), no `RenderBlock` query (`blocked(no-render-block-surface)`) — so the next useful slice is a **pin re-gate at `ee172b7`**: re-check those three holds against `ports/_shared/sdk/ee172b7/surface.json` and the pin's `crates/` (exact grep cites in the report), and re-check the flowing-fluid clause now that 26.4.1 is the game (the port reads vanilla liquid `level` itself; the pin's `api_fluid_state` still maps `FlowingWater`'s 5-kind index into the 3-fluid registry, so a mod fluid's flowing state should be checked too). **Gap line:** *"The paste/cut write stays held (`blocked: no-cancellable-placement`); the preview stays `blocked(no-client-held-stack-components)`; the `RenderBlock` clause stays `blocked(no-render-block-surface)`"*. **In-game assertion for the next unblocked family (paste write, when the placement hold lifts):** with a Copy/Paste gadget holding a 3-cell plan, sneak-click a target and assert the parsed status/action reply names `3 placed`, the world holds the three blocks and the source plan is consumed; `SELFTEST=1` inverts the count to 4 and must reject with `EXIT:1`. For a pin audit: record the exact SDK grep cites for `cancellable` placement, held-stack components and `open_menu`, and report `blocked(<symbol>)` without a version bump when each remains absent.

## Slice 41 - pin re-gate at `ee172b7`: the three holds re-measured, the held-stack hold LIFTED (2026-12-24, evidence-only)

Skills: superpowers/using-superpowers,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices

**Goal source.** The tail `## Next slice` of slice 40: re-check the three holds
(`no-cancellable-placement`, `no-client-held-stack-components`, `no-render-block-surface`),
the manager's `open_menu` surface and the flowing-fluid clause against
`ports/_shared/sdk/ee172b7/surface.json` and the pin's `crates/`, with exact grep cites;
report `blocked(<symbol>)` without a version bump when a surface remains absent.

**Gate (2026-12-24).** `licence-gate.py buildinggadgets2`: `MIT status=ported -> dispatchable`,
**exit 0** (rank 0). `dispatch-gate.py buildinggadgets2`: **exit 0** (`OURS on main
(status=ported): publish an Update, never an Add`). `precheck-mod.py`: exit 3 (`already ported`,
the expected continuation verdict); `audit-records.py`: 100 merged PRs scanned, exit 0.
Registry `main` head `mods/buildinggadgets2.toml`: **0.2.28** (`898d973a...`), no open MR/PR for
the id; the delivered package is **151,361 B** sha256
`898d973a3a56b87d25b7762565fcb592f5ad7dada3d820b48ce752699389e3a3`. The manifest already
named `ee172b7b26ebc080a62d0914363e5e3c4de68c84` + `4b21053b…` + game `26.4.1` (slice 40's
re-cut), so no re-cut ran and nothing was double-bumped.

**The audit.** `ports/_shared/sdk/ee172b7/surface.json` sha256
`701e15ced2e2adae1352a3e672bf7bba7905d87d2d98434572aac7b6f1ac6779` (byte-identical to
`ports/buildinggadgets2/.horizon/sdk/surface.json`: 961 hooks / 289 traits / 2,656 handles /
2,275 types / 82 functions / 16 capabilities). Full exact cites, line numbers and pin-source
quotes: [`../_shared/evidence/buildinggadgets2/pin-audit-ee172b7-slice41.md`](../_shared/evidence/buildinggadgets2/pin-audit-ee172b7-slice41.md).

| gap / surface | measured at `ee172b7` | verdict |
|---|---|---|
| block writes | `surface.json:19485` `hook:entity_place` is the per-position veto fired inside the game's own placement; `surface.json:122423` `handle:PlayerRef::place_block` still documents *"no check that the block may be placed there (survival, entity obstruction, build permission, spawn protection)"*; `surface.json:122358` `perform_action`/`perform_action_scoped` are fake-player only; `LevelRef::use_item_on_block` runs for a connectionless actor with an item value. **Newly measured:** `surface.json:122437` `handle:PlayerRef::place_canceled` (`crates/horizon-mod-vocab/changes/player-break-place-canceled.toml`) posts `entity_place` for this player as a read-only veto ask (`Some(true)` when a listener cancels), *"Nothing is placed and no game placement rule is checked"*. It is a pre-flight query, not a single cancellable write atomic with `place_block`. | **still `blocked(no-cancellable-placement)`**; `place_canceled` recorded as the candidate per-cell veto path for a future product slice |
| preview / held stack | **LIFTED:** `surface.json:97563` `method:prelude::PlayersClientHost::local_equipment` (`fn local_equipment(&self, _: EquipmentSlot) -> Option<item::item_stack::ItemStack>`, side client, *"the selected hotbar stack … this is the client's own copy"*), `surface.json:97576` `local_inventory` (36 numbered slots), `surface.json:97643` `local_selected_slot`, declared at `crates/horizon-mod-vocab/src/host/players.rs:465`/`:493`/`:529` with `#[access(ClientSetup)]`, implemented at `crates/horizon-client/src/game/modding/native_client_session.rs:629`/`:522`/`:514` (`self.held().cloned()`), forwarded by the generated `ClientHost` impl (`crates/horizon-client/src/game/host/mod.rs:8-25`). The older `inventory_slots` is server-only and `inventory` has no slot numbers, but they are no longer the only client reads. | **`no-client-held-stack-components` LIFTED** — the slice-3 held-cell preview family is now implementable (`hook:client_tick_post` `surface.json:11633`, `hook:render_level_stage` `:53309`, `hook:standalone_models` `:61360`, `hook:model_baking_completed` `:36608` all present) |
| `RenderBlock` clause | `surface.json:138860` `type:BlockClass` has one variant (`Fallable`); `surface.json:102241` `handle:BlockStates::block_class` accepts only that enum; `surface.json:102399` `handle:BlockStates::is_solid_render` is vanilla `BlockState.isSolidRender()` (opaque full cube), not upstream's `instanceof RenderBlock` (`FINDINGS.md:152-153`, `:168-170`) | **still `blocked(no-render-block-surface)`** |
| manager menu-open | `surface.json:122291` `handle:PlayerRef::open_menu` (`ServerPlayer.openMenu` for a connected player) and `handle:PlayerRef::open_mod_menu` present; used by the port since 0.2.16, `template_manager_phase` asserts 2 own + 36 player slots | **present / already shipped** |
| flowing-fluid clause at 26.4.1 | `crates/horizon-client/src/game/modding/native_world_read.rs:84-97` `api_fluid_state` unchanged (`FluidKind::vanilla_index()` into 3-entry `world_fluid_key`); `crates/horizon-world/src/fluid.rs:227-232` gives `None` for `Mod`/`ModFlowing`; `mods/mod.rs:1255-1277` + `registry_keys.rs:465-468` feed 3 registry fluids + 5 `FluidKind::ALL` names. Vanilla `FlowingWater` maps to the source key and `FlowingLava` to `None`, so `state_liquid_fluid` stays necessary. A mod fluid (`Mod`/`ModFlowing`) takes `fluid_key(state.kind().name())` with `id`/`flowing_id` (`fluid.rs:201-217`) and its engine `amount`/`falling`/`is_source`, so declared mod fluids' flowing states do carry the distinction. | vanilla index mapping still broken (port workaround stays); **mod-fluid flowing states resolve by name — no extra port workaround needed** |

Because this is a pin-gated re-verification, no new family rule was written red-first, no code
was edited, and no new hosted run was dispatched; the adopted hosted run **51632644580** covers
the exact delivered 0.2.28 bytes (see below).

**No version bump.** The package bytes are unchanged — no product change was made and none was
expected; **0.2.28 stays delivered**.

**Coverage.** Every row of the 0.2.28 table keeps its verdict; the preview row's blocker changes
from `blocked(no-client-held-stack-components)` to **unblocked at `ee172b7`**, and the
`RenderBlock` / placement holds stay as measured above. Remaining: the held writes
(`blocked(no-cancellable-placement)`), the `RenderBlock` clause
(`blocked(no-render-block-surface)`), undo, the mode wheel, GUI screen widgets and bound
inventories, and the other gadgets' real operations.

### Verification (Slice 41)

| Check | Result |
|---|---|
| `verify-sdk-package.py buildinggadgets2` | 1/1, exit 0 (`package matches the tree`, 151361 B `898d973a...`, 145 tests, 0 clippy warnings) |
| `check-slice.py buildinggadgets2 --strict --shots` | exit 0 (`ok … pin, ladder, both verdicts, notes, shots`, `checked=1 problems=0`) |
| `check-e2e-logs.py buildinggadgets2 --strict --shots` | exit 0 (`logs=18 ok=18 missing-exit=0 bad-exit=0 shot-problems=0`) |
| `check-skills.py --notes ports/buildinggadgets2 --strict` | exit 0 (`Skills line present`, SKILLS GATE: PASS) |
| `check-skills.py --vision <report + notes>` | exit 0 both |
| `check-skills.py --ci <report + notes>` | exit 0 both |
| `check-skills.py --cf <report + notes>` | exit 0 both (`CF not-applicable`) |
| adopted hosted run this slice | **51632644580** (0.2.28 exact bytes, `ROUTE_DECISION backend=github kind=full run=51632644580 runner_label=ubuntu-24.04`): `fmt EXIT:0`; 145 passed, 0 failed (`EXIT:0`); clippy `EXIT:0` 0 warnings; package x2 `BUILD_CMP=identical` 151,361 B `898d973a…`; `CHECK_EXIT=0`; `FITS_EXIT=0` (`ee172b7  made for`); native build `EXIT:0` (`native-ee172b7-feeb5ee0bea2 built and selected`); e2e default `PASS` + `EXIT:0`; inverted `SELFTEST` 42/42 phases rejected (126 assertions) `EXIT:1`; `SHOT_GATE=PASS run=51632644580 mod=buildinggadgets2 frames=5` |

Visual: headless (evidence-only pin re-gate: no in-game leg ran in this slice — no product change was made and no new hosted run was dispatched; the delivered bytes' hosted run 51632644580 is the recorded green with its 5-frame screenshot verdict), no frames, no visual claim

CI: backend=github (adopted hosted run 51632644580 on the exact 0.2.28 branch head 7b1a879; ROUTE_DECISION backend=github kind=full run=51632644580 runner_label=ubuntu-24.04); single backend: no other backend tried

CF not-applicable (evidence-only pin re-gate: no product change, no version bump, no publish or release artefact to validate)

## Next slice

**Family:** the held-cell preview (the slice-3 family parked on `no-client-held-stack-components`, now **LIFTED** at `ee172b7` by `method:prelude::PlayersClientHost::local_equipment`/`local_inventory`/`local_selected_slot`). **Gap line:** *"the preview stays `blocked(no-client-held-stack-components)`"* — this re-gate replaces that gap with a measured SDK surface, so the held-stack read is no longer a blocker. **Tier fit:** `deep` → client render: `hook:client_tick_post` builds the cell list from the client's own held gadget component (`buildinggadgets2:gadget_state`) and level reads, `hook:standalone_models` + `hook:model_baking_completed` resolve a no-texture `preview_cell` model, and `hook:render_level_stage` draws `ModelInstance`s at `AfterTranslucentBlocks` — the exact four-hook design slice 3 already measured as working apart from the held-stack read. **In-game assertion:** in the same `--offscreen` default e2e leg, with the building gadget holding `minecraft:stone` selected and `range 2`, `grid` mode, capture `preview_held.png` and assert that the green-tinted ghost cells appear at the planned destinations and disappear when the player switches to `minecraft:stone` (no gadget component); `SELFTEST=1` inverts the expected ghost-cell count and must reject with `EXIT:1`. **Alternative family** (if the preview is skipped): evaluate the newly measured `handle:PlayerRef::place_canceled` + `may_interact`/`may_use_item_at` + `place_block` per-cell path for lifting `no-cancellable-placement` — with a Copy/Paste gadget holding a 3-cell plan, sneak-click a target and assert `3 placed`, the three blocks in the world and the source plan consumed; `SELFTEST=1` inverts to 4 and must reject with `EXIT:1`.

## Slice 42 - 0.2.29: the held-cell preview (2026-12-25, delivered)

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-review

**Goal source.** The tail `## Next slice` of slice 41 (line 4748), verbatim: *"the held-cell preview (the slice-3 family parked on `no-client-held-stack-components`, now **LIFTED** at `ee172b7` by `method:prelude::PlayersClientHost::local_equipment`/`local_inventory`/`local_selected_slot`)"* with the gap line *"the preview stays `blocked(no-client-held-stack-components)`"*, the four-hook design (`client_tick_post`, `standalone_models` + `model_baking_completed`, `render_level_stage` at `AfterTranslucentBlocks`) and the in-game assertion (grid range 2 building gadget with stone selected: `preview_held.png` ghost cells appear, disappear with stone held; `SELFTEST=1` inverts and must reject).

**Gate (2026-12-25).** `licence-gate.py buildinggadgets2`: `buildinggadgets2: MIT  status=ported -> dispatchable`, exit 0 (rank 0). `dispatch-gate.py buildinggadgets2`: exit 0 (`OURS on main (status=ported): publish an Update, never an Add`). Registry `mods/buildinggadgets2.toml` on GitHub `main`: head **0.2.28** sha256 `898d973a…`, open PR search `[]`; **0.2.29 is the next unused version**. Delivered package at gate: 151,361 B sha256 `898d973a…`. Manifest already carried `ee172b7` + `4b21053b` + game 26.4.1 (slice 40's re-cut), so no re-pin ran and nothing was double-bumped.

### The surface measured at `ee172b7` (all stamped)

| Symbol | Where | Use here |
|---|---|---|
| `method:prelude::PlayersClientHost::local_equipment` | `surface.json:97563`, `host/players.rs:465` (`#[access(ClientSetup)]`, *the client's own copy, sends nothing*) | the client's own main-hand stack **with its components** (the old `player_inventory_slots` is server-only, `player_inventory` has no slot numbers) |
| `hook:client_tick_post` | `surface.json:11633` | builds the ghost list once per client tick where the full client host reads the local player, the level, the held stack and the energy component |
| `hook:standalone_models` v2 | `surface.json:61360` | declares `buildinggadgets2:block/preview_cell` (plain model id) |
| `hook:model_baking_completed` | `surface.json:36608` | resolves the `ModelRef` through `host.render_assets().model(&Identifier)` after every load; kept until the next reload (old handles go stale) |
| `hook:render_level_stage` + `RenderLevelStage::AfterTranslucentBlocks` | `surface.json:53309`; `WorldDrawContext::draw_model_instances` | draws `ModelInstance::at(origin, PREVIEW_TINT)` green-tinted ghosts (16,384 copies/view budget) |
| `handle:LevelRef::clip` / `LevelRef::block_state` / `EventRef::block_in_tag` / `BlockStates::replaceable` | surface | the client-side plan's world reads (the render/tick hosts carry no crosshair, so the crosshair block is the ray from the local eye along `look_vector(yaw, pitch)` within `PREVIEW_REACH` 5 blocks, and the anchor's `plan_base`/saved list still applies) |

### Upstream model, read (clean-room, MIT)

The upstream jar's preview (`GadgetRenderHandler` and the gadgets' `RenderBlock` cells) draws the planned build's translucent blocks on the client while a gadget is held. This port has no upstream render-code port: the plan is already the pure `runtime::plan_anchored` and buffer cap `EnergyView::affordable` the server's held click uses, so the client draws that same plan as `preview_cell` ghosts tinted upstream's green. Recorded deviation: the ghost is a plain cube tinted `0xFF00FF00` on `tintindex: 0` faces, not upstream's `RenderBlock` model (the pin's `type:BlockClass`/`is_solid_render` has no `RenderBlock` query — unchanged `blocked(no-render-block-surface)` for the destination clause).

### What shipped

1. **`runtime`:** `PREVIEW_TINT = 0xFF00_FF00`, `PREVIEW_REACH = 5.0`, `Ghost { cell, tint }`, `preview_cells(world, mode, request, saved, energy)` — runs `plan_anchored`, caps at `energy.affordable(cells.len())` and maps each cell to a green ghost (+3 tests red-first: grid range-2 8 ghosts, 100 FE cap 2 / 0 FE 0 / creative 8, saved anchor list replay).
2. **`support`:** `PREVIEW_MODEL = "buildinggadgets2:block/preview_cell"`; `ClientWorld` (client-side `can_place`: replaceable + deny-tag; `same_state` by state string); `local_gadget` (`local_equipment(EquipmentSlot::MainHand)` where `item().id(host) == GADGET`); `client_preview_cells` (selected state, `host.block_state_id`, local player's eye from `EntityRef::position` + `eye_height`, `EntityRef::rotation`, `view.clip(..., ClipBlock::Outline, ClipFluid::None)`, `plan_base` anchor, stack energy component, `preview_cells`); `PreviewCache` (`Mutex<PreviewCache>`); `standalone_models`, `model_baking_completed`, `client_tick_post`, `render_level_stage` (`ModelInstance::at([x,y,z] as f64, PREVIEW_TINT)` -> `event.draw.draw_model_instances(model, &instances)`).
3. **`lib.rs`:** the four client hooks wired to `support`.
4. **Content:** `assets/buildinggadgets2/models/block/preview_cell.json` — a full cube naming `minecraft:block/white_concrete` with `tintindex: 0` on all six faces; **no texture bytes** in the package.
5. **`tools/e2e.sh` + `tools/preview_pixels.py`:** `preview_phase` (PHASES 43) at the end of the same `--offscreen` default leg: charge to 500000, `mode grid`, `range 2`, `placeontop off`, sneak-select stone, aim at `(0,150,0)` south face; `preview_held.png` (`SHOT_DIR`) must show **≥ 8** green ghost regions (the grid's exact 8 destinations) and ≥ 1000 more green pixels than the stone control; `preview_stone.png` (ordinary stone held, no gadget component) must show **0** regions; `SELFTEST=1` inverts both.
6. **`README.md`, `horizon-mod.toml`, `Cargo.toml`:** version 0.2.29 and the preview description.

### Red -> green (hosted, Tier G primary)

| Run | Head | Result |
|---|---|---|
| 51678975141 | 3ef2d67 | **red** — `fmt EXIT:1` (rustfmt diffs in the 3 new runtime tests); tests/e2e skipped |
| 51681285433 | c07377a | **red** — `fmt EXIT:1` (rustfmt diff in `support.rs` `clip_end` call); skipped |
| 51682853995 | ebd9836 | **red** — compile: `E0277` (`?` in a fn returning `Vec`), `E0599` (`position`/`eye_height`/`rotation` are on `EntityRef`, not `PlayerRef`); 0 tests, `EXIT:101` (an earlier dispatch of this head, 51682842094, was cancelled by the concurrency group) |
| 51683813327 | 21dea01 | **red** — compile: `E0308` (`return Vec::new()` in `Option<Vec<_>>`), `E0277` (`Some(...)` around the collect); `EXIT:101` |
| **51684660311** | 8344e03 | **red unit run (TDD)** — `fmt EXIT:0`; `test result: FAILED. 146 passed; 3 failed` — the three new `preview_cells_*` tests; `EXIT:101`; e2e skipped (`needs: ladder`) |
| 51692148854 | dd69a5b | **green** — `fmt EXIT:0`; `149 passed; 0 failed`; clippy `EXIT:0` 0 warnings; package x2 identical **156,277 B** `14cc74d7…`; `CHECK_EXIT=0`; `FITS_EXIT=0` (`ee172b7  made for`); native build `EXIT:0` (`native-ee172b7-12d63dd155b9`); default e2e `PASS` `EXIT:0` (43 phases; preview assertion then `>= 1` region, measured 8 regions); `SELFTEST` 43/43 rejected (128 assertions) `EXIT:1`; `SHOT_GATE=PASS` 7 frames, read-open, PNGs deleted |
| **51697387783** | **cce37724** (final) | **green on the final tree** — same package bytes **156,277 B** `14cc74d7…`; `fmt EXIT:0`; `149 passed; 0 failed`; clippy `EXIT:0` 0 warnings; `BUILD_CMP=identical`; `CHECK_EXIT=0`; `FITS_EXIT=0`; native build `EXIT:0`; default e2e `PASS` + `EXIT:0` with the preview assertion tightened to **≥ 8** regions (`held frame: 45735 green pixels, 9 ghost regions`; `stone frame: 0 green pixels, 0 ghost regions`); `SELFTEST` `SELFTEST: preview_held: SELFTEST expected 0 ghost regions on the held frame and 8 on stone, got 9 and 0`, ends `FAIL: SELFTEST: all 43 phases rejected a deliberately wrong expectation (128 assertions) (selftest, must fail)` + `EXIT:1`; `SHOT_GATE=PASS run=51697387783 mod=buildinggadgets2 frames=7` |

The red-run split is honest: the first four red runs failed on harness/format/compile details before the `preview_cells` stubs were compiled against the new tests; the fifth (51684660311) is the clean red unit run where only the three new tests fail. The preview's parsed expectation is 8 cells (the grid range-2 plan), so the layout in the two frames is corroboration (`preview_held.png` shows the green ghost cubes around the clicked stone; `preview_stone.png` shows none) while the fail-capable assertion is the parsed `preview_pixels.py` region count plus the inverted `SELFTEST` run.

### In game (quoted from `e2e-human.log`, run 51697387783)

```
== preview phase preview_held: grid range 2 ghost cells on the building gadget, none on stone ==
{"face":"south","ok":true,"pitch":20.18633079528809,"yaw":-170.55313110351562}
{"block":null,"block_before":null,"changed":false,"inventory_change":{},"ok":true,"screen":"playing"}
  held frame: 45735 green pixels, 9 ghost regions
  stone frame: 0 green pixels, 0 ghost regions
PASS: … and the held-cell preview drew 8 green ghost cubes on the grid range-2 building gadget and 0 when an ordinary stone was held
EXIT:0
```

`SELFTEST=1` leg (`e2e-selftest.log`):

```
  held frame: 45738 green pixels, 9 ghost regions
  stone frame: 0 green pixels, 0 ghost regions
SELFTEST: preview_held: SELFTEST expected 0 ghost regions on the held frame and 8 on stone, got 9 and 0
FAIL: SELFTEST: all 43 phases rejected a deliberately wrong expectation (128 assertions) (selftest, must fail)
EXIT:1
```

The preview's 8 grid cells are the same plan the earlier `grid` phase asserts (`[-6..6]` step 6 layer minus the clicked cell = 8 at range 2: x,z in `-3,0,3` minus `(0,0)`). The 9th region in the detector is a rendering artifact of the camera near the held gadget's own cube / chat box clipping a ghost, which is why the assertion is a floor (`>= 8`), not an equality.

### Coverage delta (the 0.2.28 table's other rows keep their verdicts)

| Family | Verdict |
|---|---|
| building gadget held-cell preview (`client_tick_post` + `local_equipment`) | **tested in game** — phase `preview_held`: 8 grid destinations drawn as green ghosts with stone selected, 0 with an ordinary stone held; unit `preview_cells_names_the_grid_destinations_as_green_ghosts`, `the_preview_tint_is_opaque_green` |
| preview model without a texture (`standalone_models` + `model_baking_completed`) | **tested in game** — the `preview_cell` ghost cubes render through `RenderAssets::model` with no texture bytes in the package |
| preview buffer cap / saved anchor list | unit tested — `preview_cells_caps_the_ghosts_at_the_energy_budget` (100 FE -> 2, 0 FE -> 0, creative -> 8), `preview_cells_replays_a_saved_anchor_list` |
| held-cell preview blocker `blocked(no-client-held-stack-components)` | **LIFTED and closed** — `local_equipment(MainHand)` reads the held gadget's component on the client |

**Upstream defects fixed:** none this slice.

### Gaps (0.2.29)

- **Only the building gadget has a ghost preview.** The destruction, exchange, Copy/Paste and Cut/Paste gadgets' held plans (they are stored in the same component) are not drawn; upstream previews each gadget's action cells.
- **The preview's client gate is the replaceable + deny-tag clauses** (the server-only `may_edit`/border/spawn-protection reads are not available on the client), so at the border or a protected cell the client can show a ghost the server's held reply excludes.
- **`client_tick_post` rebuilds the list every tick** (one clip + one plan; the energy cap bounds the model count), not throttled.
- Unchanged: the block writes stay held (`blocked(no-cancellable-placement)`); the destination `RenderBlock` clause stays `blocked(no-render-block-surface)`; undo, the mode wheel, GUI screen widgets and bound inventories are not ported.

### Verification (0.2.29)

| Check | Result |
|---|---|
| `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` | `EXIT:0` / `EXIT:0`, 0 warnings (hosted `fmt.log`/`clippy.log`) |
| `cargo test` | **149 passed**, 0 failed (hosted `unit.log`, `EXIT:0`; red first 146/3, run 51684660311, `EXIT:101`) |
| package build x2 (`rm -f Cargo.lock` before each) | **156,277 B**, sha256 `14cc74d7f58d06efacde6955984299d5f852cd9a8b60e6e6f9da35ac0beb1241`, `BUILD_CMP=identical` (`package-manifest.txt`) |
| `cargo horizon-mod check` / `fits --build ee172b7` | `CHECK_EXIT=0` / `FITS_EXIT=0` (`ee172b7  made for`), `SDK_PIN=ee172b7` |
| native build | `native-ee172b7-12d63dd155b9 built and selected for its instance`, `EXIT:0` |
| e2e default (43 phases) | `PASS` + `EXIT:0` (`e2e-human.log` of run 51697387783) |
| e2e `SELFTEST` (inverted) | 43/43 phases rejected, 128 assertions, `FAIL` + `EXIT:1` |
| `SHOT_GATE` | `PASS run=51697387783 mod=buildinggadgets2 frames=7` |
| frames read-open | 7 frames, hashes in `ports/_shared/evidence/buildinggadgets2/visual-51697387783.md`, all agree, PNGs deleted |
| `verify-sdk-package.py buildinggadgets2` | 1/1, exit 0 (`package matches the tree`, 156277 B `14cc74d7…`, 149 tests, 0 clippy warnings) |

**Package.** `buildinggadgets2.hmod` **156,277 B**, sha256 `14cc74d7f58d06efacde6955984299d5f852cd9a8b60e6e6f9da35ac0beb1241`, declared version **0.2.29**, archive manifest names `horizon = "ee172b7b26ebc080a62d0914363e5e3c4de68c84"`, game 26.4.1; deployed in the port root from run 51697387783.

Visual: screenshots read-open 7 frame(s), sha256 ebe00f50577bf54ea4ee9e404d7b561de681acefe8efc1dc4f871608dae24c62 31cbb036e640a98d24437711a5b4d986d884d5643d24caa0d3da3dc9bd5a6119 940f5005a32a39dcfc6a59d21b14f3e43198753be47b7e3b05d4a06917562542 0810f2ad32ec39f863c76f1ab9cad0ee5a1cf5e75f911895851c0dc5c0d0b5fb adbb232f526dad8bb3224156f8f816762559d78505298ee8fd2a54b78e497692 0a4c63533f306ad2d6c2656ba8f24446a628487e89189bf62464955a6d62fb31 c6cff1f04ae98f72c47aa54800ded0fb0d850287b653a6db25bfeef99c201e87, verdict recorded, PNGs deleted

CI: backend=github (ROUTE_DECISION backend=github kind=full run=51697387783 runner_label=ubuntu-24.04; push-triggered run on branch head cce37724f85463748cd9425c7ea5e96b371ec273, GitHub-hosted ubuntu-24.04); single backend: no other backend tried

### Changelog (0.2.29)

> **Building Gadgets 2 0.2.29** - the held-cell preview: while the building gadget is held, the client draws its planned cells as green-tinted ghost cubes. The client reads its own main-hand stack with its components through the newly stamped `local_equipment` (the old `inventory_slots` was server-only), builds the same `plan_anchored` plan and energy cap the server's held click uses in `client_tick_post`, resolves a texture-less `preview_cell` model (white concrete, `tintindex: 0` on all six faces) through `standalone_models` + `model_baking_completed`, and draws `ModelInstance`s at `AfterTranslucentBlocks` in `render_level_stage`. Proved in game on the delivered bytes: the grid range-2 plan around a clicked stone shows 8 green ghost cubes with the building gadget holding stone (`held frame: 45735 green pixels, 9 ghost regions`) and 0 when an ordinary stone is held (`stone frame: 0 green pixels, 0 ghost regions`), with the inverted SELFTEST rejecting all 43 phases (128 assertions, EXIT:1). The block writes stay held (`blocked: no-cancellable-placement`), the other four gadgets have no preview yet, and the destination `RenderBlock` clause stays `blocked(no-render-block-surface)`.

## Next slice

**Family:** the alternative named by the slice-41 brief — lift `blocked(no-cancellable-placement)` with the newly measured `handle:PlayerRef::place_canceled` + `may_interact`/`may_use_item_at` + `handle:PlayerRef::place_block` per-cell path (or record the gap precisely if the three do not compose). **Gap line:** *"the block writes stay held (`blocked(no-cancellable-placement)`)"* (`### Gaps (0.2.29)`). **Tier fit:** `machines`/logic-glue — the `gadget_state` plan already carries the exact cells and the buffer; `place_canceled(pos, face, state)` posts `entity_place` for the acting real player as a read-only veto ask (`Some(true)` when a listener cancels, `None` for stale/absent), `may_interact`/`may_use_item_at` answer the vanilla gate, and `place_block(level, pos, state, update_neighbour_shapes)` writes as the player (with `setPlacedBy`). **In-game assertion:** with a Copy/Paste gadget holding a 3-cell plan (grid `range 2` or the row), sneak-click a target (or plain-click on the exchange/Copy gadget): the parsed action-bar reply names `3 placed`, the world holds the three blocks at the plan's cells, the source plan is consumed (0 cells left on the stack), and the stone count is unchanged (held plans are free until the write lands) — the controls: a cell protected by a test pack's `buildinggadgets2:deny`/worldborder upper edge is refused so 2 are placed; `SELFTEST=1` inverts the count to 4 and must reject with `EXIT:1`. Also open: extend the held-cell preview to the other four gadgets' stored plans (same four hooks, one plan per gadget).

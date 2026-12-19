#!/usr/bin/env bash
# In-game check for Building Gadgets 2 — the held build, the `buildinggadgets2:deny` tag and the
# world-border edges.
#
# One launch: the carried gadget recipe is crafted in a real crafting table (with
# a missing-ingredient control), then one phase per mode the building gadget
# registers. Every phase clicks the south face of a stone block from inside the
# stage with the range set by `/buildinggadgets2 range` and the mode by
# `/buildinggadgets2 mode`, and asserts that the click:
#
#   * wrote **no** block (the world scan shows only the clicked block), because
#     this pin has no placement call a protection mod can cancel per position
#     (`runtime::placement_hold`, `blocked: no-cancellable-placement`);
#   * spent **no** item (the stone count is unchanged before and after);
#   * answered the parsed action bar with the exact number of cells the gate
#     would have allowed — the cell count the upstream mode produces, derived
#     from `util/modes/*.java`, not from the port's own planner.
#
# Two border phases then set a world border whose upper x edge falls exactly on a
# destination cell and one cell further out, and assert the count the gate
# reports: the cell on the upper bound is refused (the engine's upper edges are
# exclusive), the same cell one line inside is allowed.
#
# Three deny-tag phases close the tag family:
#
#   * `deny_selection` — the carried `buildinggadgets2:deny` refuses a sneak click on a member
#     (`minecraft:piston_head`: destroy speed 1.5, no fluid, so only the tag can refuse it) with
#     upstream's `Invalid Block`, and leaves the previous selection in the component;
#   * `deny_destination_control` — two `minecraft:snow` cells at grid destinations are ordinary
#     replaceable cells under the carried tag: 8 cells would be allowed;
#   * `deny_destination` — the same two cells after a world data pack re-declares the tag with
#     `minecraft:snow` and the server reloads: 6 cells would be allowed. The pair is the proof:
#     a read that always answers `false` reports 8 in the tagged run, one that always answers
#     `true` reports 0 in the control run (and in every mode phase).
#
# Two clean-state phases close the selection family (upstream's `GadgetUtils.cleanBlockState`):
#
#   * `clean_selection` — a lit furnace's transient `lit=true` is stored at the block's default
#     (`lit=false`) while `facing=west` survives; the status reply names the stored state string;
#   * `clean_transient` — a ripe `minecraft:wheat[age=7]` is stored as `age=0`.
#
# Two destruction-gadget phases close the destination-plan family (slice 0.2.7):
#
#   * `destroy_refusals` — a sneak click beside the clicked stone plans only the stone:
#     a `minecraft:piston_head` (carried deny tag member) and a `minecraft:bedrock`
#     (`destroy_speed -1`) in the planned layer are both excluded;
#   * `destroy_control` — the same rig with two ordinary stones plans all three.
#
#   The pair makes an always-false and an always-true tag/speed read fail. The parsed
#   `/buildinggadgets2` reply names the count, and neither rig removes a block. `SELFTEST`
#   inverts the count in both directions (1->3 and 3->1).
#
# Two exchange-gadget phases close the other consumer of the deny tag (slice 0.2.8):
#
#   * `exchange_refusals` — the same rig with a `minecraft:piston_head` (tag member) and a
#     `minecraft:bedrock` (−1 destroy speed) beside the clicked stone plans only the stone;
#   * `exchange_control` — two ordinary stones there plan all three.
#
#   The action bar and the parsed `/buildinggadgets2` status both name the plan count with
#   `0 placed, 0 removed`; `SELFTEST` swaps 1<->3 in both directions. No block is swapped.
#
# Two Copy/Paste-gadget phases close the last tool family in the coarse gap line (0.2.9):
#
#   * `copy_refusals` — a sneak click beside the clicked stone collects only the stone:
#     a `minecraft:piston_head` (deny tag member) and `minecraft:bedrock` (−1 destroy
#     speed) in the layer are excluded (upstream writes AIR for those positions);
#   * `copy_control` — two ordinary stones there collect all three.
#
#   The action bar and the parsed `/buildinggadgets2` status both name the collected
#   count with `0 placed, 0 removed` (Paste's real write stays held); `SELFTEST` swaps
#   1<->3 in both directions. No block is placed, removed or swapped.
#
# Two Cut/Paste-gadget phases close the rest of the coarse gap line (0.2.10):
#
#   * `cut_refusals` — a sneak click beside the clicked stone collects only the stone:
#     a `minecraft:piston_head` (deny tag member) and `minecraft:bedrock` (−1 destroy
#     speed) in the layer are excluded (upstream writes AIR for those positions);
#   * `cut_control` — two ordinary stones there collect all three.
#
#   The action bar and the parsed `/buildinggadgets2` status both name the collected
#   count with `0 placed, 0 removed` (the Cut removal and Paste write stay held);
#   `SELFTEST` swaps 1<->3 in both directions. No block is placed, removed or swapped.
#
# One redprint-world-store phase closes the first half of the template family's
# remaining gap line (0.2.15):
#
#   * `redprint_data` - two redprints saved through the manager register their
#     names in the level's saved data; `redprint list` reads it (empty first, then
#     both names), a duplicate name is refused with upstream's message,
#     `redprint remove a` drops one (a second remove fails), `redprint give b`
#     hands the stored payload back as an item, and after `remove b` the same
#     redprint item loads nothing: the world store, not the stack, is a redprint's
#     payload. `SELFTEST` expects one name / one cell everywhere and must reject.
#
# One energy phase closes the FE family (0.2.17): the building gadget's buffer is charged
# through its item energy capability and read back from `/buildinggadgets2`
# (`energy <n>/500000`); at 0 FE a grid click allows 0 cells and the reply names
# `not enough energy`, at 100 FE 2, at 250 FE 5, and a full buffer all 8; creative is free
# from an empty buffer. Every case reads the buffer back unchanged (a held click writes
# and spends nothing), and `SELFTEST=1` expects one cell more and must reject.
#
#   GAME=<launcher-built horizon-client> tools/e2e.sh
#   GAME=$CONTROL_GAME tools/e2e.sh          # same Nightly, no package: the gadget
#                                            # id is unknown -> FAIL, EXIT:1
#   GAME=… SELFTEST=1 tools/e2e.sh           # every phase expects one cell placed
#                                            # and one cell too many in the reply,
#                                            # and must reject it -> FAIL, EXIT:1
#
# The SDK package is one flat `.hmod` that carries both halves, so the game must be
# built by the launcher with this package installed:
#
#   ports/tools/gh-slice.sh prepare (hosted) buildinggadgets2
#   eval "$(ports/tools/hosted workflow env (gh-slice.sh) buildinggadgets2)"
#   ports/tools/build-slot.sh run --job W1-buildinggadgets2 --port ports/buildinggadgets2 \
#       --step e2e -- bash ports/buildinggadgets2/tools/e2e.sh
set -euo pipefail

CLONE=${CLONE:-$PWD}
PORT=${PORT:-$CLONE}
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-11cd443/horizon-ctl}
GAME=${GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
# `/tmp` is a 7.5 GB tmpfs: the launcher exports E2E_TMP on real disk, so honour it.
TMP=${E2E_TMP:-/tmp/opencode}
SOCK=${SOCK:-$TMP/buildinggadgets2-modes.sock}
# The hosted template's inverted leg exports REGFILTER_SELFTEST=1 (pocketstorage's flip
# name, renamed by gh-slice); alias it so the hosted SELFTEST leg actually inverts.
SELFTEST=${SELFTEST:-${REGFILTER_SELFTEST:-0}}
WORLD=${WORLD:-BuildingGadgets2Modes}
TOOL=buildinggadgets2:gadget_building
DESTROY_TOOL=buildinggadgets2:gadget_destruction
# The jar's item id is `gadget_exchanging` (`GadgetExchanger` is the Java class).
EXCHANGE_TOOL=buildinggadgets2:gadget_exchanging
# Slice 0.2.9: the jar ships `gadget_copy_paste` (`GadgetCopyPaste` is the Java class;
# the brief's `gadget_paste` is an id no file in the jar carries).
COPY_TOOL=buildinggadgets2:gadget_copy_paste
# Slice 0.2.10: the jar ships `gadget_cut_paste` (`GadgetCutPaste` is the Java class).
CUT_TOOL=buildinggadgets2:gadget_cut_paste
# Constants for the Template Manager phase (the machines slice).
MANAGER=buildinggadgets2:template_manager
TEMPLATE_ITEM=buildinggadgets2:template
REDPRINT_ITEM=buildinggadgets2:redprint
PHASES=28
HELD="Building Gadget: held (blocked: no-cancellable-placement)"
# A carried `buildinggadgets2:deny` member whose other selection clauses all pass, so only the
# tag can refuse it: destroy speed 1.5 (> 0), no fluid, block item air.
TAG_BLOCK=minecraft:piston_head
# The plate faces the player (west), so its west face is a full 1x1 target
# (26.3 outline [0,0,0 ... 0.25,1,1] for this facing); a north-facing head's west
# face is open space and the click would hit nothing.
TAG_BLOCK_STATE='minecraft:piston_head[facing=west,short=false,type=normal]'
# A replaceable block, so the destination rule is the only thing that can refuse it once the
# test world's data pack names it in the tag.
DENYABLE_BLOCK=minecraft:snow

[ -n "$GAME" ] || {
    echo "GAME must name a launcher-built horizon-client carrying buildinggadgets2.hmod" >&2
    echo "  ports/tools/gh-slice.sh prepare (hosted) buildinggadgets2" >&2
    exit 1
}
[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

mkdir -p "$TMP" "$(dirname "$SOCK")"
SCRATCH=$(mktemp -d "$TMP/buildinggadgets2-home.XXXXXX")
GAME_DIR=$SCRATCH/game
export HORIZON_HOME=$GAME_DIR
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
rm -f "$SOCK"
cd "$SCRATCH"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
count_stone() { ctl inventory | jq -r '[.counts["minecraft:stone"] // 0] | add'; }
sneaking() { ctl state | jq -r '.player.sneaking'; }
actionbar() { ctl messages 4 | jq -r '.actionbar // ""'; }

# The stone cells the gadget placed in a box, minus the clicked block, sorted.
placed_in() { # x1 y1 z1 x2 y2 z2 clicked-x clicked-y clicked-z
    ctl blocks "$1" "$2" "$3" "$4" "$5" "$6" \
        | jq -c --argjson cx "$7" --argjson cy "$8" --argjson cz "$9" \
            '[.blocks[] | select(.[3] == "minecraft:stone")
              | [.[0], .[1], .[2]]
              | select(. != [$cx, $cy, $cz])] | sort'
}
placed() { placed_in -8 147 -8 8 166 8 0 150 0; }

SELFTEST_FAILURES=0
# How many of the `PHASES` phases rejected the deliberately wrong expectation in a
# SELFTEST run: each phase counts once, however many of its assertions reject, so the
# final check proves every phase's assertion is fail-capable, not just one of them.
REJECTED_PHASES=0
PHASE_REJECTED=1
# A phase assertion. A SELFTEST run records the rejection and carries on, so one
# run proves every phase's assertion can fail; the normal run stops at the first.
phase_fail() {
    if [ "$SELFTEST" = 1 ]; then
        echo "SELFTEST: $*"
        SELFTEST_FAILURES=$((SELFTEST_FAILURES + 1))
        if [ "$PHASE_REJECTED" = 0 ]; then
            PHASE_REJECTED=1
            REJECTED_PHASES=$((REJECTED_PHASES + 1))
        fi
    else
        fail "$*"
    fi
}

cleanup() {
    local status=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    rm -rf "$SCRATCH" || true
    # Last line of every run: `check-e2e-logs.py` reads it as the verdict.
    echo "EXIT:$status"
}
trap cleanup EXIT

launch() {
    rm -f "$SOCK"
    # `--offscreen`, not `--headless`: the recipe phase opens a crafting-table
    # menu and clicks its slots, and a headless client never opens a screen.
    # `--creative` only to get the world's cheats on: the pin's create-world
    # default is "allow cheats follows creative", and the owner's permission
    # level (what the op-level redprint usages need) is 4 only with cheats.
    # The run switches to survival right after the launch.
    "$CTL" --socket "$SOCK" launch --game "$GAME" --world "$WORLD" --seed 20261105 \
        --offscreen --wait --game-dir "$GAME_DIR" --resources "$RES" --creative
}

# Clear every cell a phase may build in, keeping the plank platform at y=149
# (z=1..7) and re-placing the clicked stone block at (0,150,0).
reset_stage() {
    ctl fill -8 147 -8 8 166 0 minecraft:air
    ctl fill -8 150 1 8 166 8 minecraft:air
    ctl fill 0 150 0 0 150 0 minecraft:stone
    ctl tp 0 150 4
    ctl wait 1
    ctl look-at-block 0 150 0 south || fail "cannot aim at the clicked block's south face"
    ctl wait 1
}

select_block() {
    ctl key shift down
    ctl wait 1
    [ "$(sneaking)" = "true" ] || fail "the player is not sneaking after 'key shift down'"
    ctl use-item
    ctl wait 4
    ctl key shift up
    ctl wait 1
    [ "$(sneaking)" = "false" ] || fail "the player is still sneaking after 'key shift up'"
}

# Aim at a block's face and sneak right click it, as a player selecting a block does.
select_at() { # x y z face
    ctl look-at-block "$1" "$2" "$3" "$4" >/dev/null || fail "cannot aim at $1 $2 $3 $4"
    ctl wait 1
    select_block
}

# What block is at a single cell, as a block id (`minecraft:air` when empty): `ctl blocks`
# reports the state string, so its property list is cut off.
block_at() { # x y z
    ctl blocks "$1" "$2" "$3" "$1" "$2" "$3" \
        | jq -r '(.blocks[0][3] // "minecraft:air") | split("[")[0]'
}

# The full state string at a cell (`minecraft:oak_door[facing=west,half=upper,…]`), as the engine
# serializes it: a phase asserts the state it is about to click, not one it hopes is there.
state_at() { # x y z
    ctl blocks "$1" "$2" "$3" "$1" "$2" "$3" | jq -r '.blocks[0][3]? // "?"'
}

# The open menu's slot holding `$1`: its slot number, or empty.
menu_slot_of() { # item
    ctl screen | jq -r --arg i "$1" '[(.slots // [])[] | select(.item == $i)][0].slot // empty'
}
# The open menu's item at slot `$1` ("empty" when the slot holds nothing).
menu_item_at() { # slot
    ctl screen | jq -r --argjson s "$1" '[(.slots // [])[] | select(.slot == $s)][0].item // "empty"'
}
# The open menu's stack count at slot `$1`.
menu_count_at() { # slot
    ctl screen | jq -r --argjson s "$1" '[(.slots // [])[] | select(.slot == $s)][0].count // 0'
}
# The open menu's slots, compactly, for the log.
menu_slots() { ctl screen | jq -c '[(.slots // [])[] | {slot, item, count}]'; }
# A slot click that reports a refusal instead of ending the run: the assertions after it
# decide, so one failed click still prints the whole phase's state.
click() { ctl click-slot "$@" >/dev/null 2>&1 || echo "  click-slot $* refused"; ctl wait 1; }

# One property's value out of a state string, without depending on the engine's property order.
state_property() { # state name
    local list=${1#*[} pair
    list=${list%]}
    local IFS=,
    for pair in $list; do
        case "$pair" in
            "$2="*) echo "${pair#*=}"; return 0 ;;
        esac
    done
    echo "?"
}

command_reply() { # the action bar the command just printed
    ctl chat "$1" >/dev/null
    ctl wait 2 >/dev/null
    actionbar
}

set_mode() { # name
    command_reply "/buildinggadgets2 mode $1"
}

set_place_on_top() { # on|off
    command_reply "/buildinggadgets2 placeontop $1"
}

# assert_held <name> <expected allowed cells> <placed cells json> <stone spent> <reply>
assert_held() {
    local name=$1 want=$2 actual=$3 spent=$4 reply=$5 want_reply want_placed cells
    want_placed='[]'
    if [ "$SELFTEST" = 1 ]; then
        # Invert the expectation: one more allowed cell and one placed block.
        want=$((want + 1))
        want_placed='[[99,99,99]]'
    fi
    cells=cells
    if [ "$want" -eq 1 ]; then cells=cell; fi
    want_reply="$HELD - $want $cells would be allowed, 0 placed, 0 spent, energy 500000/500000"
    echo "  placed: $actual"
    echo "  consumed: $spent stone"
    echo "  reply: $reply"
    [ "$actual" = "$want_placed" ] \
        || phase_fail "$name: the click wrote $actual, expected $want_placed (the build is held: no cell may be written)"
    [ "$spent" = 0 ] \
        || phase_fail "$name: the click spent $spent stone on cells it did not fill, expected 0"
    [ "$reply" = "$want_reply" ] \
        || phase_fail "$name: the held reply was '$reply', expected '$want_reply'"
}

# phase <name> <mode|default> <range> <on|off> <upstream cells>
phase() {
    local name=$1 mode=$2 range=$3 on_top=$4 expected=$5
    local want before after spent actual reply

    echo "== phase $name: mode $mode, range $range, place-on-top $on_top =="
    PHASE_REJECTED=0
    reset_stage
    if [ "$mode" != "default" ]; then
        reply=$(set_mode "$mode")
        [ "$reply" = "Building Gadget mode set to $mode" ] \
            || phase_fail "$name: the mode reply was '$reply'"
    fi
    reply=$(command_reply "/buildinggadgets2 range $range")
    [ "$reply" = "Building Gadget range set to $range" ] \
        || phase_fail "$name: the range reply was '$reply'"
    if [ "$on_top" = "on" ]; then
        reply=$(set_place_on_top on)
        [ "$reply" = "Building Gadget place-on-top on" ] \
            || phase_fail "$name: the place-on-top reply was '$reply'"
    fi

    select_block
    ctl give minecraft:stone 40 >/dev/null
    ctl wait 2
    ctl select "$TOOL" >/dev/null

    want=$(printf '%s' "$expected" | jq 'length')
    before=$(count_stone)
    ctl use-item >/dev/null
    ctl wait 4
    reply=$(actionbar)
    after=$(count_stone)
    spent=$((before - after))
    actual=$(placed)
    assert_held "$name" "$want" "$actual" "$spent" "$reply"
}

# border_phase <name> <worldborder size> <expected allowed cells>
# The wall is `vertical_wall` around the clicked block at (0,150,0) with range 5, so
# its cells are x -2..2, y 148..152 at z=0 (the clicked cell is solid and skipped).
# A border centred at (0,0) of size 4 ends at x=2: the cells at -2..1 pass and the
# column at exactly 2 is out (4 columns x 5 rows, minus the clicked block = 19).
# Size 6 ends at x=3, so the column at 2 is one cell inside and passes (5 x 5 - 1 = 24).
border_phase() {
    local name=$1 size=$2 want=$3
    local before after spent actual reply edge

    edge=$((size / 2))
    echo "== border phase $name: worldborder size $size, upper x edge at $edge =="
    PHASE_REJECTED=0
    reset_stage
    ctl command "worldborder center 0 0" >/dev/null
    ctl command "worldborder set $size" >/dev/null
    ctl wait 2
    reply=$(ctl command "worldborder get" | jq -r '.chat[0] // ""')
    echo "  worldborder get: $reply"
    # The gate is per destination, so the border cuts the wall's columns wherever the
    # builder stands; the player's own position is printed so the log says where.
    echo "  player: $(ctl state | jq -c '.player.position')"

    reply=$(set_mode vertical_wall)
    [ "$reply" = "Building Gadget mode set to vertical_wall" ] \
        || phase_fail "$name: the mode reply was '$reply'"
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"

    select_block
    ctl give minecraft:stone 40 >/dev/null
    ctl wait 2
    ctl select "$TOOL" >/dev/null

    before=$(count_stone)
    ctl use-item >/dev/null
    ctl wait 4
    reply=$(actionbar)
    after=$(count_stone)
    spent=$((before - after))
    actual=$(placed)
    assert_held "$name" "$want" "$actual" "$spent" "$reply"
}

# The deny tag's selection rule (upstream's `GadgetBuilding.onShiftAction` →
# `GadgetUtils.isValidBlockState`): a sneak click on a carried member answers
# `Invalid Block` and leaves the previous selection alone; stone still selects. The two
# expectations swap in a SELFTEST run, so each rejects.
deny_selection_phase() {
    local name=deny_selection
    local reply at want_stone="Selected minecraft:stone" want_tagged="Invalid Block"
    local want_status before after spent actual

    echo "== deny tag phase $name: a $TAG_BLOCK cannot be selected, stone can =="
    PHASE_REJECTED=0
    reset_stage
    ctl select "$TOOL" >/dev/null
    # At eye level, two blocks east of the player: the west face is what the crosshair
    # reaches, with nothing between it and the eye.
    ctl setblock 2 151 4 "$TAG_BLOCK_STATE" >/dev/null
    ctl wait 2
    at=$(block_at 2 151 4)
    echo "  deny-tagged block at 2 151 4: $at"
    [ "$at" = "$TAG_BLOCK" ] \
        || phase_fail "$name: the deny-tagged block is '$at', expected $TAG_BLOCK (a state that breaks cannot test the tag)"

    reply=$(set_mode grid)
    [ "$reply" = "Building Gadget mode set to grid" ] \
        || phase_fail "$name: the mode reply was '$reply'"
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"
    reply=$(set_place_on_top off)
    [ "$reply" = "Building Gadget place-on-top off" ] \
        || phase_fail "$name: the place-on-top reply was '$reply'"

    if [ "$SELFTEST" = 1 ]; then
        local swap=$want_stone
        want_stone=$want_tagged
        want_tagged=$swap
    fi

    select_at 0 150 0 south
    reply=$(actionbar)
    echo "  selection reply (stone): $reply"
    [ "$reply" = "$want_stone" ] \
        || phase_fail "$name: selecting stone answered '$reply', expected '$want_stone'"

    select_at 2 151 4 west
    reply=$(actionbar)
    echo "  selection reply ($TAG_BLOCK): $reply"
    [ "$reply" = "$want_tagged" ] \
        || phase_fail "$name: selecting $TAG_BLOCK answered '$reply', expected '$want_tagged'"

    reply=$(command_reply "/buildinggadgets2")
    echo "  status: $reply"
    want_status="Building Gadget: mode grid, range 5, block minecraft:stone, place-on-top off, energy 500000/500000, placement held (blocked: no-cancellable-placement)"
    [ "$reply" = "$want_status" ] \
        || phase_fail "$name: the status reply was '$reply', expected '$want_status' (the refused click must not change the selection)"

    ctl look-at-block 0 150 0 south >/dev/null || fail "cannot aim at the clicked block"
    ctl wait 1
    ctl give minecraft:stone 40 >/dev/null
    ctl wait 2
    ctl select "$TOOL" >/dev/null
    before=$(count_stone)
    ctl use-item >/dev/null
    ctl wait 4
    reply=$(actionbar)
    after=$(count_stone)
    spent=$((before - after))
    actual=$(placed)
    assert_held "$name" 8 "$actual" "$spent" "$reply"
}

# The deny tag's destination rule: the grid's eight destinations are air except two cells that
# hold `minecraft:snow`, a replaceable block. Under the carried tag snow is ordinary (8); once
# the test world's data pack names it in the tag, those two cells are refused (6).
deny_destination_phase() {
    local name=$1 want=$2
    local reply before after spent actual snow_a snow_b

    echo "== deny tag phase $name: snow at 2 of the grid's 8 destinations, $want would be allowed =="
    PHASE_REJECTED=0
    reset_stage
    ctl setblock 6 150 6 "$DENYABLE_BLOCK" >/dev/null
    ctl setblock -6 150 -6 "$DENYABLE_BLOCK" >/dev/null
    ctl wait 2
    snow_a=$(block_at 6 150 6)
    snow_b=$(block_at -6 150 -6)
    echo "  destinations (6,150,6) and (-6,150,-6): $snow_a, $snow_b"
    [ "$snow_a" = "$DENYABLE_BLOCK" ] && [ "$snow_b" = "$DENYABLE_BLOCK" ] \
        || phase_fail "$name: the two destination cells are '$snow_a' and '$snow_b', expected $DENYABLE_BLOCK"

    reply=$(set_mode grid)
    [ "$reply" = "Building Gadget mode set to grid" ] \
        || phase_fail "$name: the mode reply was '$reply'"
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"
    reply=$(set_place_on_top off)
    [ "$reply" = "Building Gadget place-on-top off" ] \
        || phase_fail "$name: the place-on-top reply was '$reply'"

    select_at 0 150 0 south
    ctl give minecraft:stone 40 >/dev/null
    ctl wait 2
    ctl select "$TOOL" >/dev/null
    before=$(count_stone)
    ctl use-item >/dev/null
    ctl wait 4
    reply=$(actionbar)
    after=$(count_stone)
    spent=$((before - after))
    actual=$(placed)
    assert_held "$name" "$want" "$actual" "$spent" "$reply"
}

# A world data pack that re-declares `buildinggadgets2:deny` with `minecraft:snow`, so the destination
# rule is the only thing that can decide the two snow cells. A pack *adds* to a tag (the world's files
# and the mod's are a union — the 0.2.6 probe measured that an empty `{"values":[]}` leaves the
# carried members in place), which is why this leg extends the tag rather than replacing it.
# `/reload` rebuilds the world's tables from its packs (`Game::reload_world_tables`), which is what
# a `TagsUpdatedEvent` does upstream.
install_deny_extension() {
    local pack=$GAME_DIR/saves/$WORLD/datapacks/denyextension
    mkdir -p "$pack/data/buildinggadgets2/tags/block"
    cat > "$pack/pack.mcmeta" <<'JSON'
{"pack":{"pack_format":121,"description":"buildinggadgets2 e2e: the deny tag with a replaceable member"}}
JSON
    cat > "$pack/data/buildinggadgets2/tags/block/deny.json" <<JSON
{"values":["$DENYABLE_BLOCK"]}
JSON
    echo "== the test world declares $DENYABLE_BLOCK in the deny tag, then /reload =="
    echo "  data pack: $pack"
    ctl command "reload" >/dev/null
    ctl wait 6
}

# The selection's `GadgetUtils.cleanBlockState`: a sneak click stores the block's default state with
# only the properties upstream's `DENY_PROPERTIES` does not name. A lit furnace carries both kinds —
# `lit` is denied, `facing` is kept — so one click proves both sides of the split. The clicked state
# is read and asserted first, so the expectation cannot hold vacuously.
#
# The gap line's door example cannot be selected at all since 0.2.5: the carried
# `buildinggadgets2:deny` tag names `#minecraft:doors`, and a world data pack can only *add* to a
# tag (a pack that re-declares the tag as `{"values":[]}` left the doors refused, measured in the
# probe run). The door's own `half`/`open`/`hinge`/`powered` cleaning is pinned by the unit test
# `cleaning_a_door_drops_half_and_open_and_keeps_facing_and_hinge`; the game assertion uses a block
# the tag lets through.
clean_selection_phase() {
    local name=clean_selection reply at want
    local tail='place-on-top off, energy 500000/500000, placement held (blocked: no-cancellable-placement)'
    local raw clean

    echo "== clean phase $name: a lit furnace's lit=true is dropped, facing=west survives =="
    PHASE_REJECTED=0
    reset_stage
    ctl select "$TOOL" >/dev/null
    reply=$(set_mode grid)
    [ "$reply" = "Building Gadget mode set to grid" ] \
        || phase_fail "$name: the mode reply was '$reply'"
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"
    reply=$(set_place_on_top off)
    [ "$reply" = "Building Gadget place-on-top off" ] \
        || phase_fail "$name: the place-on-top reply was '$reply'"

    # A full cube (the crosshair target is unambiguous) with one denied and one kept property, both
    # off their defaults, and no tick or neighbour rule that would rewrite `lit` before the click.
    ctl setblock 2 151 4 'minecraft:furnace[facing=west,lit=true]' >/dev/null
    ctl wait 3
    at=$(state_at 2 151 4)
    echo "  furnace at 2 151 4: $at"
    [ "$(state_property "$at" lit)" = true ] \
        || phase_fail "$name: the furnace is '$at', expected lit=true (an unlit furnace proves nothing)"
    [ "$(state_property "$at" facing)" = west ] \
        || phase_fail "$name: the furnace is '$at', expected facing=west"

    select_at 2 151 4 west
    reply=$(actionbar)
    echo "  selection reply: $reply"
    [ "$reply" = "Selected minecraft:furnace" ] \
        || phase_fail "$name: selecting the furnace answered '$reply'"
    reply=$(command_reply "/buildinggadgets2")
    echo "  status: $reply"

    # 0.2.5 stored the clicked state as it was read (the differential); upstream's cleanBlockState
    # stores `lit` at the block's default and carries `facing` over.
    raw="Building Gadget: mode grid, range 5, block $at, $tail"
    clean="Building Gadget: mode grid, range 5, block minecraft:furnace[facing=west,lit=false], $tail"
    want=$clean
    if [ "$SELFTEST" = 1 ]; then want=$raw; fi
    [ "$reply" = "$want" ] \
        || phase_fail "$name: the status reply was '$reply', expected '$want'"
}

# A crop's `age` is one of the eight denied `IntegerProperty` instances (`AGE_7`, eight values), so
# the stored state is the block's default. The raw state is the 0.2.5 differential.
clean_transient_phase() {
    local name=clean_transient reply at want
    local tail='place-on-top off, energy 500000/500000, placement held (blocked: no-cancellable-placement)'
    local raw clean

    echo "== clean phase $name: a ripe wheat's age=7 is transient, the default age=0 is stored =="
    PHASE_REJECTED=0
    reset_stage
    ctl select "$TOOL" >/dev/null
    reply=$(set_mode grid)
    [ "$reply" = "Building Gadget mode set to grid" ] \
        || phase_fail "$name: the mode reply was '$reply'"
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"
    reply=$(set_place_on_top off)
    [ "$reply" = "Building Gadget place-on-top off" ] \
        || phase_fail "$name: the place-on-top reply was '$reply'"

    ctl setblock 2 150 4 minecraft:farmland >/dev/null
    ctl setblock 2 151 4 'minecraft:wheat[age=7]' >/dev/null
    ctl wait 3
    at=$(state_at 2 151 4)
    echo "  wheat at 2 151 4: $at"
    [ "$(state_property "$at" age)" = 7 ] \
        || phase_fail "$name: the wheat is '$at', expected age=7 (a plant that never ripened proves nothing)"

    select_at 2 151 4 west
    reply=$(actionbar)
    echo "  selection reply: $reply"
    [ "$reply" = "Selected minecraft:wheat" ] \
        || phase_fail "$name: selecting the wheat answered '$reply'"
    reply=$(command_reply "/buildinggadgets2")
    echo "  status: $reply"

    raw="Building Gadget: mode grid, range 5, block $at, $tail"
    clean="Building Gadget: mode grid, range 5, block minecraft:wheat[age=0], $tail"
    want=$clean
    if [ "$SELFTEST" = 1 ]; then want=$raw; fi
    [ "$reply" = "$want" ] \
        || phase_fail "$name: the status reply was '$reply', expected '$want'"
}

# The destruction gadget's destination plan. `rejected` puts a deny-tag member and an
# unbreakable block beside the clicked stone; `control` puts two ordinary stones there.
# The parsed status count is the assertion, and the rig blocks are read back afterwards so
# the slice cannot pass by quietly removing them.
destroy_phase() {
    local name=$1 want=$2
    local reply cell_a cell_b plan_want status_want held
    local material_a=minecraft:piston_head material_b=minecraft:bedrock

    echo "== destruction phase $name: two cells beside the clicked stone, $want planned =="
    PHASE_REJECTED=0
    reset_stage
    # The plan is one whole y=150 layer: clear it first so the count cannot include a
    # block another phase left behind.
    ctl fill -8 150 -8 8 150 8 minecraft:air >/dev/null
    ctl fill 0 150 0 0 150 0 minecraft:stone >/dev/null
    if [ "$name" = "destroy_control" ]; then
        material_a=minecraft:stone
        material_b=minecraft:stone
    fi
    ctl setblock 1 150 0 "$material_a" >/dev/null
    ctl setblock 2 150 0 "$material_b" >/dev/null
    ctl wait 3
    cell_a=$(block_at 1 150 0)
    cell_b=$(block_at 2 150 0)
    echo "  cells (1,150,0) and (2,150,0): $cell_a, $cell_b"
    [ "$cell_a" = "$material_a" ] && [ "$cell_b" = "$material_b" ] \
        || phase_fail "$name: the rig cells are '$cell_a' and '$cell_b', expected $material_a and $material_b"

    # A give lands in the first free slot of the whole inventory; earlier phases can leave
    # the hotbar full, so clear it first — `ctl select` only accepts a hotbar slot.
    ctl command "clear @s" >/dev/null
    ctl wait 2
    ctl give "$DESTROY_TOOL" 1 >/dev/null || fail "the package did not provide $DESTROY_TOOL"
    ctl wait 2
    ctl select "$DESTROY_TOOL" >/dev/null || fail "cannot select $DESTROY_TOOL"
    ctl wait 2
    held=$(ctl inventory | jq -r '.held.item // "none"')
    [ "$held" = "$DESTROY_TOOL" ] \
        || phase_fail "$name: the held item is $held, expected $DESTROY_TOOL"

    # The destruction buffer (Config.powerConfig: maxPower 2000000) is registered for this
    # item; a fresh gadget is empty, so charge it before the plan so the full count is visible.
    reply=$(command_reply "/buildinggadgets2 energy 2000000")
    [ "$reply" = "Destruction Gadget energy set to 2000000/2000000" ] \
        || phase_fail "$name: the charge reply was '$reply'"

    # The range belongs to the destruction gadget's own component, so set it while it is held.
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"

    select_at 0 150 0 south
    reply=$(actionbar)
    echo "  plan reply: $reply"
    plan_want="Destruction Gadget: planned $want cells, 0 removed (blocked: no-cancellable-placement)"
    if [ "$want" -eq 1 ]; then
        plan_want="Destruction Gadget: planned 1 cell, 0 removed (blocked: no-cancellable-placement)"
    fi
    [ "$reply" = "$plan_want" ] \
        || phase_fail "$name: the plan reply was '$reply', expected '$plan_want'"

    reply=$(command_reply "/buildinggadgets2")
    echo "  status: $reply"
    status_want="Destruction Gadget: range 5, planned $want cells, 0 removed, energy 2000000/2000000 (blocked: no-cancellable-placement)"
    if [ "$SELFTEST" = 1 ]; then
        # Invert the count in both directions: the refused rig claims 3, the control rig 1.
        if [ "$name" = "destroy_control" ]; then
            status_want="Destruction Gadget: range 5, planned 1 cells, 0 removed, energy 2000000/2000000 (blocked: no-cancellable-placement)"
        else
            status_want="Destruction Gadget: range 5, planned 3 cells, 0 removed, energy 2000000/2000000 (blocked: no-cancellable-placement)"
        fi
    fi
    [ "$reply" = "$status_want" ] \
        || phase_fail "$name: the status reply was '$reply', expected '$status_want'"

    # The plan is a plan only: neither rig lost a block.
    cell_a=$(block_at 1 150 0)
    cell_b=$(block_at 2 150 0)
    [ "$cell_a" = "$material_a" ] && [ "$cell_b" = "$material_b" ] \
        || phase_fail "$name: the plan removed a block ($cell_a, $cell_b)"
}

# The exchange gadget's destination plan (`BaseMode.isExchangingValid` +
# `GadgetUtils.isValidBlockState`, restricted to the three stamped queries). The same rig
# as the destruction phase: a deny-tag member and an unbreakable block beside the click
# are excluded, two ordinary stones are included. Both the click's action bar and the
# parsed `/buildinggadgets2` reply are asserted, with the 0 placed / 0 removed hold.
exchange_phase() {
    local name=$1 want=$2
    local reply cell_a cell_b plan_want status_want held
    local material_a=minecraft:piston_head material_b=minecraft:bedrock

    echo "== exchange phase $name: two cells beside the clicked stone, $want planned =="
    PHASE_REJECTED=0
    reset_stage
    # Clear the whole y=150 layer so a previous phase's block cannot leak into the count.
    ctl fill -8 150 -8 8 150 8 minecraft:air >/dev/null
    ctl fill 0 150 0 0 150 0 minecraft:stone >/dev/null
    if [ "$name" = "exchange_control" ]; then
        material_a=minecraft:stone
        material_b=minecraft:stone
    fi
    ctl setblock 1 150 0 "$material_a" >/dev/null
    ctl setblock 2 150 0 "$material_b" >/dev/null
    ctl wait 3
    cell_a=$(block_at 1 150 0)
    cell_b=$(block_at 2 150 0)
    echo "  cells (1,150,0) and (2,150,0): $cell_a, $cell_b"
    [ "$cell_a" = "$material_a" ] && [ "$cell_b" = "$material_b" ] \
        || phase_fail "$name: the rig cells are '$cell_a' and '$cell_b', expected $material_a and $material_b"

    ctl command "clear @s" >/dev/null
    ctl wait 2
    ctl give "$EXCHANGE_TOOL" 1 >/dev/null || fail "the package did not provide $EXCHANGE_TOOL"
    ctl wait 2
    ctl select "$EXCHANGE_TOOL" >/dev/null || fail "cannot select $EXCHANGE_TOOL"
    ctl wait 2
    held=$(ctl inventory | jq -r '.held.item // "none"')
    [ "$held" = "$EXCHANGE_TOOL" ] \
        || phase_fail "$name: the held item is $held, expected $EXCHANGE_TOOL"

    # The exchange buffer (Config.powerConfig: maxPower 500000) is registered for this item;
    # a fresh gadget is empty, so charge it before the plan so the full count is visible.
    reply=$(command_reply "/buildinggadgets2 energy 500000")
    [ "$reply" = "Exchanging Gadget energy set to 500000/500000" ] \
        || phase_fail "$name: the charge reply was '$reply'"

    # The range lives on the exchange gadget's own component, so set it while it is held.
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"

    select_at 0 150 0 south
    reply=$(actionbar)
    echo "  plan reply: $reply"
    plan_want="Exchanging Gadget: planned $want cells, 0 placed, 0 removed (blocked: no-cancellable-placement)"
    if [ "$want" -eq 1 ]; then
        plan_want="Exchanging Gadget: planned 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)"
    fi
    [ "$reply" = "$plan_want" ] \
        || phase_fail "$name: the plan reply was '$reply', expected '$plan_want'"

    reply=$(command_reply "/buildinggadgets2")
    echo "  status: $reply"
    status_want="Exchanging Gadget: range 5, planned $want cells, 0 placed, 0 removed, energy 500000/500000 (blocked: no-cancellable-placement)"
    if [ "$SELFTEST" = 1 ]; then
        # Invert the count in both directions: the refused rig claims 3, the control rig 1.
        if [ "$name" = "exchange_control" ]; then
            status_want="Exchanging Gadget: range 5, planned 1 cells, 0 placed, 0 removed, energy 500000/500000 (blocked: no-cancellable-placement)"
        else
            status_want="Exchanging Gadget: range 5, planned 3 cells, 0 placed, 0 removed, energy 500000/500000 (blocked: no-cancellable-placement)"
        fi
    fi
    [ "$reply" = "$status_want" ] \
        || phase_fail "$name: the status reply was '$reply', expected '$status_want'"

    # The plan is a plan only: neither rig lost a block and nothing was placed.
    cell_a=$(block_at 1 150 0)
    cell_b=$(block_at 2 150 0)
    [ "$cell_a" = "$material_a" ] && [ "$cell_b" = "$material_b" ] \
        || phase_fail "$name: the plan swapped a block ($cell_a, $cell_b)"
}


# The Copy/Paste gadget's Copy-mode destination collection (`Copy.collectWorld`'s valid
# cells, restricted to the three stamped queries). The same rig as the destruction and
# exchange pairs: a deny-tag member and an unbreakable block beside the click are
# excluded, two ordinary stones are included. Both the click's action bar and the parsed
# `/buildinggadgets2` reply are asserted, with the 0 placed / 0 removed hold.
copy_phase() {
    local name=$1 want=$2
    local reply cell_a cell_b plan_want status_want held
    local material_a=minecraft:piston_head material_b=minecraft:bedrock

    echo "== copy phase $name: two cells beside the clicked stone, $want collected =="
    PHASE_REJECTED=0
    reset_stage
    # Clear the whole y=150 layer so a previous phase's block cannot leak into the count.
    ctl fill -8 150 -8 8 150 8 minecraft:air >/dev/null
    ctl fill 0 150 0 0 150 0 minecraft:stone >/dev/null
    if [ "$name" = "copy_control" ]; then
        material_a=minecraft:stone
        material_b=minecraft:stone
    fi
    ctl setblock 1 150 0 "$material_a" >/dev/null
    ctl setblock 2 150 0 "$material_b" >/dev/null
    ctl wait 3
    cell_a=$(block_at 1 150 0)
    cell_b=$(block_at 2 150 0)
    echo "  cells (1,150,0) and (2,150,0): $cell_a, $cell_b"
    [ "$cell_a" = "$material_a" ] && [ "$cell_b" = "$material_b" ] \
        || phase_fail "$name: the rig cells are '$cell_a' and '$cell_b', expected $material_a and $material_b"

    ctl command "clear @s" >/dev/null
    ctl wait 2
    ctl give "$COPY_TOOL" 1 >/dev/null || fail "the package did not provide $COPY_TOOL"
    ctl wait 2
    ctl select "$COPY_TOOL" >/dev/null || fail "cannot select $COPY_TOOL"
    ctl wait 2
    held=$(ctl inventory | jq -r '.held.item // "none"')
    [ "$held" = "$COPY_TOOL" ] \
        || phase_fail "$name: the held item is $held, expected $COPY_TOOL"

    # The Copy/Paste buffer (Config.powerConfig: maxPower 1000000) is registered for this
    # item; the Copy collection itself is free upstream, but its status names the buffer.
    reply=$(command_reply "/buildinggadgets2 energy 1000000")
    [ "$reply" = "Copy Paste Gadget energy set to 1000000/1000000" ] \
        || phase_fail "$name: the charge reply was '$reply'"

    # The range lives on the copy gadget's own component, so set it while it is held.
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"

    select_at 0 150 0 south
    reply=$(actionbar)
    echo "  plan reply: $reply"
    plan_want="Copy Paste Gadget: copied $want cells, 0 placed, 0 removed (blocked: no-cancellable-placement)"
    if [ "$want" -eq 1 ]; then
        plan_want="Copy Paste Gadget: copied 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)"
    fi
    [ "$reply" = "$plan_want" ] \
        || phase_fail "$name: the plan reply was '$reply', expected '$plan_want'"

    reply=$(command_reply "/buildinggadgets2")
    echo "  status: $reply"
    status_want="Copy Paste Gadget: range 5, copied $want cells, 0 placed, 0 removed, energy 1000000/1000000 (blocked: no-cancellable-placement)"
    if [ "$SELFTEST" = 1 ]; then
        # Invert the count in both directions: the refused rig claims 3, the control rig 1.
        if [ "$name" = "copy_control" ]; then
            status_want="Copy Paste Gadget: range 5, copied 1 cells, 0 placed, 0 removed, energy 1000000/1000000 (blocked: no-cancellable-placement)"
        else
            status_want="Copy Paste Gadget: range 5, copied 3 cells, 0 placed, 0 removed, energy 1000000/1000000 (blocked: no-cancellable-placement)"
        fi
    fi
    [ "$reply" = "$status_want" ] \
        || phase_fail "$name: the status reply was '$reply', expected '$status_want'"

    # The plan is a plan only: neither rig lost a block and nothing was placed.
    cell_a=$(block_at 1 150 0)
    cell_b=$(block_at 2 150 0)
    [ "$cell_a" = "$material_a" ] && [ "$cell_b" = "$material_b" ] \
        || phase_fail "$name: the plan changed a block ($cell_a, $cell_b)"
}


# The Cut/Paste gadget's Cut-mode collection (`GadgetCutPaste.cutAndStore`'s valid cells,
# restricted to the three stamped queries). The same rig as the destruction/exchange/copy
# pairs: a deny-tag member and an unbreakable block beside the click are excluded, two
# ordinary stones are included. Both the click's action bar and the parsed
# `/buildinggadgets2` reply are asserted, with the 0 placed / 0 removed hold.
cut_phase() {
    local name=$1 want=$2
    local reply cell_a cell_b plan_want status_want held
    local material_a=minecraft:piston_head material_b=minecraft:bedrock

    echo "== cut phase $name: two cells beside the clicked stone, $want collected =="
    PHASE_REJECTED=0
    reset_stage
    # Clear the whole y=150 layer so a previous phase's block cannot leak into the count.
    ctl fill -8 150 -8 8 150 8 minecraft:air >/dev/null
    ctl fill 0 150 0 0 150 0 minecraft:stone >/dev/null
    if [ "$name" = "cut_control" ]; then
        material_a=minecraft:stone
        material_b=minecraft:stone
    fi
    ctl setblock 1 150 0 "$material_a" >/dev/null
    ctl setblock 2 150 0 "$material_b" >/dev/null
    ctl wait 3
    cell_a=$(block_at 1 150 0)
    cell_b=$(block_at 2 150 0)
    echo "  cells (1,150,0) and (2,150,0): $cell_a, $cell_b"
    [ "$cell_a" = "$material_a" ] && [ "$cell_b" = "$material_b" ] \
        || phase_fail "$name: the rig cells are '$cell_a' and '$cell_b', expected $material_a and $material_b"

    ctl command "clear @s" >/dev/null
    ctl wait 2
    ctl give "$CUT_TOOL" 1 >/dev/null || fail "the package did not provide $CUT_TOOL"
    ctl wait 2
    ctl select "$CUT_TOOL" >/dev/null || fail "cannot select $CUT_TOOL"
    ctl wait 2
    held=$(ctl inventory | jq -r '.held.item // "none"')
    [ "$held" = "$CUT_TOOL" ] \
        || phase_fail "$name: the held item is $held, expected $CUT_TOOL"

    # The Cut/Paste buffer (Config.powerConfig: maxPower 5000000) is registered for this
    # item; a fresh gadget is empty, so charge it before the cut so the full count is visible.
    reply=$(command_reply "/buildinggadgets2 energy 5000000")
    [ "$reply" = "Cut Paste Gadget energy set to 5000000/5000000" ] \
        || phase_fail "$name: the charge reply was '$reply'"

    # The range lives on the cut gadget's own component, so set it while it is held.
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"

    select_at 0 150 0 south
    reply=$(actionbar)
    echo "  plan reply: $reply"
    plan_want="Cut Paste Gadget: cut $want cells, 0 placed, 0 removed (blocked: no-cancellable-placement)"
    if [ "$want" -eq 1 ]; then
        plan_want="Cut Paste Gadget: cut 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)"
    fi
    [ "$reply" = "$plan_want" ] \
        || phase_fail "$name: the plan reply was '$reply', expected '$plan_want'"

    reply=$(command_reply "/buildinggadgets2")
    echo "  status: $reply"
    status_want="Cut Paste Gadget: range 5, cut $want cells, 0 placed, 0 removed, energy 5000000/5000000 (blocked: no-cancellable-placement)"
    if [ "$SELFTEST" = 1 ]; then
        # Invert the count in both directions: the refused rig claims 3, the control rig 1.
        if [ "$name" = "cut_control" ]; then
            status_want="Cut Paste Gadget: range 5, cut 1 cells, 0 placed, 0 removed, energy 5000000/5000000 (blocked: no-cancellable-placement)"
        else
            status_want="Cut Paste Gadget: range 5, cut 3 cells, 0 placed, 0 removed, energy 5000000/5000000 (blocked: no-cancellable-placement)"
        fi
    fi
    [ "$reply" = "$status_want" ] \
        || phase_fail "$name: the status reply was '$reply', expected '$status_want'"

    # The plan is a plan only: neither rig lost a block and nothing was placed.
    cell_a=$(block_at 1 150 0)
    cell_b=$(block_at 2 150 0)
    [ "$cell_a" = "$material_a" ] && [ "$cell_b" = "$material_b" ] \
        || phase_fail "$name: the plan changed a block ($cell_a, $cell_b)"
}


# The other four gadgets' FE buffers (0.2.18): each gadget's buffer is registered with its own
# capacity and per-cell cost from Config.powerConfig, and a plan is capped by it.
# `stored:planned:short` triples are the budgets: at `stored` FE the plan allows `planned`
# cells and the reply names the shortfall when `short` is yes. The rig plans exactly three.
cells_word() { if [ "$1" -eq 1 ]; then echo cell; else echo cells; fi; }

gadget_energy_phase() { # tool name capacity cost verb stored:planned:short...
    local tool=$1 name=$2 capacity=$3 cost=$4 verb=$5
    shift 5
    local reply status want stored planned short budget rest cells shortfall

    echo "== $name energy: buffer $capacity, $cost FE per cell =="
    PHASE_REJECTED=0
    reset_stage
    ctl fill -8 150 -8 8 150 8 minecraft:air >/dev/null
    ctl fill 0 150 0 0 150 0 minecraft:stone >/dev/null
    ctl setblock 1 150 0 minecraft:stone >/dev/null
    ctl setblock 2 150 0 minecraft:stone >/dev/null
    ctl wait 3
    [ "$(block_at 1 150 0)" = minecraft:stone ] && [ "$(block_at 2 150 0)" = minecraft:stone ] \
        || phase_fail "$name: the three-cell rig is not in place"
    ctl command "clear @s" >/dev/null
    ctl wait 2
    ctl give "$tool" 1 >/dev/null || fail "the package did not provide $tool"
    ctl wait 2
    ctl select "$tool" >/dev/null || fail "cannot select $tool"
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] || phase_fail "$name: the range reply was '$reply'"

    # energy_case <stored> <planned> <short: yes|no>
    energy_case() {
        local stored=$1 planned=$2 short=$3
        echo "== $name $stored FE: $planned cells paid for, short=$short =="
        reply=$(command_reply "/buildinggadgets2 energy $stored")
        [ "$reply" = "$name energy set to $stored/$capacity" ] \
            || phase_fail "$name: the energy $stored reply was '$reply'"
        select_at 0 150 0 south
        reply=$(actionbar)
        echo "  plan reply: $reply"
        want=$planned
        if [ "$SELFTEST" = 1 ]; then want=$((want + 1)); fi
        cells=$(cells_word "$want")
        shortfall=""
        if [ "$short" = yes ]; then shortfall=", not enough energy"; fi
        [ "$reply" = "$name: $verb $want $cells, 0 placed, 0 removed (blocked: no-cancellable-placement$shortfall)" ] \
            || phase_fail "$name: the $stored FE plan reply was '$reply'"
        status=$(command_reply "/buildinggadgets2")
        echo "  status: $status"
        [ "$status" = "$name: range 5, $verb $want cells, 0 placed, 0 removed, energy $stored/$capacity (blocked: no-cancellable-placement)" ] \
            || phase_fail "$name: the $stored FE status was '$status'"
    }

    for budget in "$@"; do
        stored=${budget%%:*}
        rest=${budget#*:}
        planned=${rest%%:*}
        short=${rest#*:}
        energy_case "$stored" "$planned" "$short"
    done

    # Creative pays no energy: the same empty buffer allows the whole three-cell rig.
    echo "== $name creative: free from an empty buffer =="
    reply=$(command_reply "/buildinggadgets2 energy 0")
    [ "$reply" = "$name energy set to 0/$capacity" ] \
        || phase_fail "$name: the energy 0 reply was '$reply'"
    ctl command "gamemode creative @s" >/dev/null
    ctl wait 2
    select_at 0 150 0 south
    reply=$(actionbar)
    echo "  plan reply: $reply"
    want=3
    if [ "$SELFTEST" = 1 ]; then want=4; fi
    cells=$(cells_word "$want")
    [ "$reply" = "$name: $verb $want $cells, 0 placed, 0 removed (blocked: no-cancellable-placement)" ] \
        || phase_fail "$name: the creative plan reply was '$reply'"
    ctl command "gamemode survival @s" >/dev/null
    ctl wait 2
}


# The Template Manager (the machines slice): its placement facing, its two-slot menu
# and its container. The block is placed twice from opposite sides with the real
# placement path, so the `facing` property is the hook's answer, not a setblock; the
# menu is opened by right-clicking the placed block and read back (two own slots
# over the container, the player's 36 below, the stored stacks through the menu);
# the two own slots are also exercised on the automation path (a hopper's admission
# per slot and the one-item limit) and the block is broken with its contents in it.
#
# Every assertion can fail: SELFTEST inverts each expectation (the two facings swap,
# the menu's slot and item counts are deliberately wrong) and the run must reject
# them.
template_manager_phase() {
    local state_a state_b want_a want_b got
    local data_want data_control_want
    local dropped_manager_want=1 kept_want=1

    echo "== template manager: placement facing and the two-slot container =="
    PHASE_REJECTED=0
    reset_stage
    # A clear stage for the two placements, two blocks apart on the z axis.
    ctl fill 3 150 1 5 150 7 minecraft:air >/dev/null
    ctl command "clear @s" >/dev/null
    ctl wait 2
    ctl give "$MANAGER" 2 >/dev/null || fail "the package did not provide $MANAGER"
    ctl wait 2

    # Placement A: the player stands south of the cell and looks north, so the block's
    # front turns south (upstream: the opposite of the placer's horizontal direction).
    # The tp carries the rotation so the SERVER entity has it too, and the look keeps
    # the client in sync (a client that disagrees resends its own yaw on the next
    # movement packet, which raced a placement on hosted runners).
    ctl command "tp @s 4 150 7 180 0" >/dev/null
    ctl look 180 0 >/dev/null
    ctl wait 20
    echo "  player at $(ctl state | jq -c '.player.position') yaw $(ctl state | jq -r '.yaw') for A"
    out=$(ctl place 4 150 5 --item "$MANAGER" 2>&1) || echo "  place A refused: $out"
    ctl wait 10
    state_a=$(state_at 4 150 5)
    echo "  placed from the south: $state_a"
    # Placement B: from the north, looking south.
    ctl command "tp @s 4 150 1 0 0" >/dev/null
    ctl look 0 0 >/dev/null
    ctl wait 20
    echo "  player at $(ctl state | jq -c '.player.position') yaw $(ctl state | jq -r '.yaw') for B"
    out=$(ctl place 4 150 3 --item "$MANAGER" 2>&1) || echo "  place B refused: $out"
    ctl wait 10
    state_b=$(state_at 4 150 3)
    echo "  placed from the north: $state_b"
    want_a="buildinggadgets2:template_manager[facing=south]"
    want_b="buildinggadgets2:template_manager[facing=north]"
    if [ "$SELFTEST" = 1 ]; then
        want_a="buildinggadgets2:template_manager[facing=north]"
        want_b="buildinggadgets2:template_manager[facing=south]"
    fi
    [ "$state_a" = "$want_a" ] \
        || phase_fail "the block placed from the south is '$state_a', expected '$want_a'"
    [ "$state_b" = "$want_b" ] \
        || phase_fail "the block placed from the north is '$state_b', expected '$want_b'"

    # The block entity exists, its two container slots hold what a command puts
    # there, and a hopper above it is the admission path: an invalid item (stone in
    # slot 0) stays in the hopper, a valid one moves in, and an occupied slot takes
    # nothing.
    ctl command "clear @s" >/dev/null
    ctl wait 2
    echo "  block entity: $(ctl command "data get block 4 150 5" 2>&1 | jq -r '.chat[0] // .error // ""' | head -c 200)"
    ctl command "item replace block 4 150 5 container.1 with minecraft:paper" >/dev/null 2>&1 \
        || echo "  container.1 refused paper"
    ctl wait 3
    got=$(ctl command "data get block 4 150 5 Items" 2>&1)
    echo "  slot 1 after the insert: $(printf '%s' "$got" | jq -r '.chat[0] // .error // ""' | head -c 300)"
    data_want=minecraft:paper
    if [ "$SELFTEST" = 1 ]; then data_want=minecraft:stone; fi
    printf '%s' "$got" | grep -q "$data_want" \
        || phase_fail "the stored item is not $data_want: $(printf '%s' "$got" | head -c 200)"

    # The hopper above pushes down into the manager: an invalid item is refused
    # (stays in the hopper), the valid one moves, and the filled slot refuses more.
    ctl setblock 4 151 5 'minecraft:hopper[facing=down,enabled=true]' >/dev/null
    ctl wait 3
    ctl command "item replace block 4 151 5 container.0 with minecraft:stone" >/dev/null 2>&1
    ctl wait 12
    got=$(ctl command "data get block 4 150 5 Items" 2>&1)
    echo "  manager after a hopper of stone: $(printf '%s' "$got" | jq -r '.chat[0] // .error // ""' | head -c 300)"
    data_control_want=does_not_hold_stone
    if [ "$SELFTEST" = 1 ]; then data_control_want=minecraft:stone; fi
    if [ "$data_control_want" = does_not_hold_stone ]; then
        printf '%s' "$got" | grep -q "minecraft:stone" && \
            phase_fail "the hopper pushed stone into slot 0, which must refuse it: $(printf '%s' "$got" | head -c 200)"
    else
        printf '%s' "$got" | grep -q "minecraft:stone" \
            || phase_fail "SELFTEST: expected slot 0 to name minecraft:stone"
    fi
    ctl command "item replace block 4 151 5 container.0 with $COPY_TOOL" >/dev/null 2>&1
    ctl wait 12
    got=$(ctl command "data get block 4 150 5 Items" 2>&1)
    echo "  manager after a hopper of the copy gadget: $(printf '%s' "$got" | jq -r '.chat[0] // .error // ""' | head -c 300)"
    local gadget_want=$COPY_TOOL
    if [ "$SELFTEST" = 1 ]; then gadget_want=minecraft:stone; fi
    printf '%s' "$got" | grep -q "$gadget_want" \
        || phase_fail "the hopper did not move the copy gadget into slot 0: $(printf '%s' "$got" | head -c 200)"

    # The menu: the block declares a menu part and a screen, so the click opens
    # it for the world's owner - two own slots over the container (the hopper's
    # copy gadget and paper are read back through the menu, not the block
    # entity) and the player's 36 below. Asserted, not recorded: a refusal fails
    # the run, and SELFTEST inverts the counts it must reject.
    ctl select 9 >/dev/null
    ctl command "tp @s 4 150 7" >/dev/null
    ctl wait 3
    ctl look-at-block 4 150 5 south >/dev/null 2>&1 || fail "cannot aim at the placed template manager"
    ctl wait 1
    ctl interact 4 150 5 south >/dev/null 2>&1 || echo "  interact refused"
    ctl wait 5
    echo "  action bar after the interact: $(actionbar)"
    local menu_json slots own player_slots menu_want menu_own own_items own_want
    menu_json=$(ctl screen | jq -c '[(.slots // [])[] | {slot, item, count}]' 2>/dev/null || echo '[]')
    slots=$(printf '%s' "$menu_json" | jq 'length')
    own=$(printf '%s' "$menu_json" | jq '[.[] | select(.slot >= 300)] | length')
    player_slots=$(printf '%s' "$menu_json" | jq '[.[] | select(.slot < 300)] | length')
    echo "  menu slots: $slots own $own player $player_slots ($(printf '%s' "$menu_json" | head -c 500))"
    menu_want=38; menu_own=2
    if [ "$SELFTEST" = 1 ]; then menu_want=39; menu_own=3; fi
    [ "$slots" = "$menu_want" ] \
        || phase_fail "the menu has $slots slots, expected $menu_want (two own and the player's 36)"
    [ "$own" = "$menu_own" ] \
        || phase_fail "the menu has $own own slots, expected $menu_own"
    [ "$player_slots" = 36 ] \
        || phase_fail "the menu has $player_slots player slots, expected 36"
    own_items=$(printf '%s' "$menu_json" | jq -c '[.[] | select(.slot >= 300) | .item]')
    own_want='["buildinggadgets2:gadget_copy_paste","minecraft:paper"]'
    if [ "$SELFTEST" = 1 ]; then own_want='["minecraft:paper","buildinggadgets2:gadget_copy_paste"]'; fi
    [ "$own_items" = "$own_want" ] \
        || phase_fail "the menu's own slots read $own_items, expected $own_want"
    ctl close >/dev/null 2>&1 || true
    ctl wait 3

    # The block's own loot table, asked directly, then the block broken with a
    # pickaxe (it is declared on the stone template, whose harvest rule needs one)
    # with both stacks inside: the block item and the contents come back.
    ctl command "tp @s 4 150 7" >/dev/null
    ctl wait 2
    ctl close >/dev/null 2>&1 || true
    ctl command "clear @s" >/dev/null
    ctl wait 2
    local loot_reply
    loot_reply=$(ctl command "loot give @s loot buildinggadgets2:blocks/template_manager" 2>&1)
    echo "  loot reply: $(printf '%s' "$loot_reply" | head -c 300)"
    ctl collect 8 >/dev/null 2>&1 || true
    ctl wait 3
    local looted loot_want=1
    looted=$(ctl inventory | jq -r '.counts["'"$MANAGER"'"] // 0')
    echo "  the loot table gave $looted template_manager"
    if [ "$SELFTEST" = 1 ]; then loot_want=0; fi
    [ "$looted" = "$loot_want" ] \
        || phase_fail "the loot table gave $looted template_manager, expected $loot_want"
    ctl command "clear @s" >/dev/null
    ctl wait 2
    ctl give minecraft:diamond_pickaxe 1 >/dev/null
    ctl wait 2
    ctl select minecraft:diamond_pickaxe >/dev/null
    ctl wait 2
    # The hopper above served its admission test. Read it, then remove it: a hopper
    # directly above the block being broken can capture the spilled contents (a
    # gadget has vanished between runs and the hopper is the only nearby
    # inventory), so the break is counted with nothing above it.
    echo "  hopper before the break: $(ctl command "data get block 4 151 5 Items" 2>&1 | jq -r '.chat[0] // .error // ""' | head -c 300)"
    ctl setblock 4 151 5 minecraft:air >/dev/null
    ctl wait 3
    ctl break 4 150 5 --timeout 60 >/dev/null 2>&1 || echo "  break refused"
    # A broken container's contents are item entities with vanilla's pickup delay
    # and the client learns of them a tick or more late; collect over a window so a
    # runner's timing cannot decide the count.
    ctl wait 30
    for _ in 1 2 3; do
        ctl collect 8 >/dev/null 2>&1 || true
        ctl wait 15
    done
    echo "  dropped items after the break: $(ctl entities 8 2>&1 | head -c 400)"
    echo "  inventory after the break: $(ctl inventory | jq -c '.counts')"
    if [ "$SELFTEST" = 1 ]; then dropped_manager_want=0 kept_want=0; fi
    local dropped kept
    dropped=$(ctl inventory | jq -r '.counts["'"$MANAGER"'"] // 0')
    echo "  template_manager after the break: $dropped"
    [ "$dropped" = "$dropped_manager_want" ] \
        || phase_fail "the broken manager gave $dropped items, expected $dropped_manager_want"
    kept=$(ctl inventory | jq -r '.counts["'"$COPY_TOOL"'"] // 0')
    echo "  $COPY_TOOL after the break: $kept"
    [ "$kept" = "$kept_want" ] \
        || phase_fail "the broken manager's gadget gave $kept, expected $kept_want"
}


# The manager's template save/load through its two slots (0.2.14): the command
# stand-in for the blocked GUI. A Copy/Paste gadget with a 3-cell plan is moved
# into slot 0 and paper into slot 1; `/buildinggadgets2 template save rig` turns
# the paper into a template carrying the name and 3 cells (read back from the
# block's own Items, not from the reply); `template list` names it; a Cut/Paste
# gadget refuses a template while a Copy/Paste gadget loads it; a redprint takes
# a save and loads onto the Cut/Paste gadget; and a stone in slot 1 refuses a save.
# SELFTEST expects one cell everywhere and must reject every count.
template_data_phase() {
    local reply got want cells stored

    echo "== template data: save rig, list it, load it, redprint rules, a refused slot =="
    PHASE_REJECTED=0
    reset_stage
    ctl command "clear @s" >/dev/null
    ctl fill -8 150 -8 8 150 8 minecraft:air >/dev/null
    ctl fill 0 150 0 0 150 0 minecraft:stone >/dev/null
    ctl setblock 1 150 0 minecraft:stone >/dev/null
    ctl setblock 2 150 0 minecraft:stone >/dev/null
    ctl wait 3

    # A Copy/Paste gadget with a 3-cell plan, collected BEFORE the manager exists:
    # the manager is a destroyable block in the same y=150 layer and would be a
    # fourth cell of the Copy-mode collection (measured: 4 cells when placed first).
    ctl tp 0 150 4 >/dev/null
    ctl give "$COPY_TOOL" 1 >/dev/null || fail "the package did not provide $COPY_TOOL"
    ctl wait 2
    ctl select "$COPY_TOOL" >/dev/null || fail "cannot select $COPY_TOOL"
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] || phase_fail "the range reply was '$reply'"
    select_at 0 150 0 south

    # One manager, placed and aimed at; every command below goes through the
    # crosshair ray the command uses to find it. Aim at its south face from
    # (4.5, 151.62, 7.5): yaw 180, pitch 37 puts the ray on the face centre. The tp
    # carries the rotation so the SERVER entity has it too (a client-only look raced
    # the command on hosted runners, as it did the placement phase); the look keeps
    # the client in sync.
    ctl give "$MANAGER" 1 >/dev/null || fail "the package did not provide $MANAGER"
    ctl wait 2
    ctl command "tp @s 4 150 7 180 37" >/dev/null
    ctl look 180 37 >/dev/null
    ctl wait 20
    ctl place 4 150 5 --item "$MANAGER" >/dev/null || fail "cannot place the template manager"
    ctl wait 10
    echo "  crosshair: $(ctl looking-at 2>&1 | head -c 200)"

    # The gadget (with its plan) into slot 0 as a real stack, and paper into slot 1.
    ctl select "$COPY_TOOL" >/dev/null || fail "cannot reselect $COPY_TOOL"
    ctl wait 2
    ctl command "item replace block 4 150 5 container.0 from entity @s weapon.mainhand" >/dev/null
    ctl command "item replace block 4 150 5 container.1 with minecraft:paper" >/dev/null
    ctl wait 3
    cells=3
    if [ "$SELFTEST" = 1 ]; then cells=1; fi

    # Save the plan onto the paper: it becomes a template named rig with 3 cells.
    reply=$(command_reply "/buildinggadgets2 template save rig")
    echo "  save reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Template saved: rig (1 cell)"; else want="Template saved: rig (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the save reply was '$reply', expected '$want'"

    # The block's own Items: slot 1 is a template named rig carrying the cells.
    ctl command "item replace block 4 150 5 container.0 with minecraft:air" >/dev/null
    ctl wait 2
    got=$(ctl command "data get block 4 150 5 Items" 2>&1 | jq -r '.chat[0] // .error // ""')
    echo "  slot 1 after the save: $(printf '%s' "$got" | head -c 500)"
    printf '%s' "$got" | grep -q 'buildinggadgets2:template' \
        || phase_fail "slot 1 is not a template item: $(printf '%s' "$got" | head -c 200)"
    printf '%s' "$got" | grep -q 'rig' \
        || phase_fail "slot 1 carries no name rig: $(printf '%s' "$got" | head -c 200)"
    stored=$(printf '%s' "$got" | tr -d ' ' | grep -o '150,0]' | wc -l)
    echo "  slot 1 carries $stored cells"
    [ "$stored" = "$cells" ] || phase_fail "slot 1 carries $stored cells, expected $cells"

    # List names the template in slot 1.
    reply=$(command_reply "/buildinggadgets2 template list")
    echo "  list reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Template: rig (1 cell)"; else want="Template: rig (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the list reply was '$reply', expected '$want'"

    # A Cut/Paste gadget may not load a template (upstream: only a redprint).
    ctl command "item replace block 4 150 5 container.0 with $CUT_TOOL" >/dev/null
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 template load rig")
    echo "  load onto cut/paste reply: $reply"
    printf '%s' "$reply" | grep -q 'Cut Paste gadget loads only from a redprint' \
        || phase_fail "a template loaded onto a Cut/Paste gadget: '$reply'"

    # A Copy/Paste gadget loads it, and its own status names the plan.
    ctl command "item replace block 4 150 5 container.0 with $COPY_TOOL" >/dev/null
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 template load rig")
    echo "  load reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Template loaded: rig (1 cell)"; else want="Template loaded: rig (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the load reply was '$reply', expected '$want'"
    ctl command "item replace entity @s weapon.mainhand from block 4 150 5 container.0" >/dev/null
    ctl wait 3
    reply=$(command_reply "/buildinggadgets2")
    echo "  copy gadget status after the load: $reply"
    printf '%s' "$reply" | grep -q "copied $cells" \
        || phase_fail "the loaded gadget's status does not name $cells copied cells: '$reply'"

    # Put it back and save a redprint: a redprint loads onto the Cut/Paste gadget.
    ctl command "item replace block 4 150 5 container.0 from entity @s weapon.mainhand" >/dev/null
    ctl command "item replace block 4 150 5 container.1 with buildinggadgets2:redprint" >/dev/null
    ctl wait 3
    reply=$(command_reply "/buildinggadgets2 template save red")
    echo "  redprint save reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Template saved: red (1 cell)"; else want="Template saved: red (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the redprint save reply was '$reply', expected '$want'"

    ctl command "item replace block 4 150 5 container.0 with $CUT_TOOL" >/dev/null
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 template load red")
    echo "  redprint load onto cut/paste reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Template loaded: red (1 cell)"; else want="Template loaded: red (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the redprint load reply was '$reply', expected '$want'"
    ctl command "item replace entity @s weapon.mainhand from block 4 150 5 container.0" >/dev/null
    ctl wait 3
    reply=$(command_reply "/buildinggadgets2")
    echo "  cut gadget status after the load: $reply"
    printf '%s' "$reply" | grep -q "cut $cells" \
        || phase_fail "the loaded cut gadget's status does not name $cells cut cells: '$reply'"

    # A stone in slot 1 is refused: nothing is saved and the slot is unchanged.
    ctl command "item replace block 4 150 5 container.1 with minecraft:stone" >/dev/null
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 template save rig")
    echo "  save with stone in slot 1: $reply"
    printf '%s' "$reply" | grep -q 'slot 1' \
        || phase_fail "a stone in slot 1 did not refuse the save: '$reply'"
    got=$(ctl command "data get block 4 150 5 Items" 2>&1 | jq -r '.chat[0] // .error // ""')
    printf '%s' "$got" | grep -q 'minecraft:stone' \
        || phase_fail "slot 1 no longer holds the stone after the refused save"

    # The frame for the visual-evidence gate, inside this same e2e leg (the
    # harness is --offscreen, so a frame is possible). Hosted runs upload
    # e2e-shots/ as the 1-day artifact the agent mirrors and read-opens.
    if [ -n "${SHOT_DIR:-}" ]; then
        mkdir -p "$SHOT_DIR"
        ctl command "tp @s 4 150 7 180 20" >/dev/null
        ctl look 180 20 >/dev/null
        ctl wait 10
        if ctl screenshot "$SHOT_DIR/template_data.png" >/dev/null 2>&1; then
            echo "  screenshot: $SHOT_DIR/template_data.png"
        else
            echo "  screenshot refused"
        fi
    fi
}


# The redprint world store (0.2.15): two redprints saved through the manager
# register their names in the level's world store; `redprint list` reads it,
# `remove` drops one (the second remove is the differential failure), `give`
# hands the stored payload back as an item, and a removed name stops loading.
# Runs before the template phase so the store starts empty. SELFTEST expects
# one name / one cell everywhere and must reject.
redprint_data_phase() {
    local reply got want stored cells=3

    echo "== redprint data: the world store lists, removes and gives =="
    PHASE_REJECTED=0
    reset_stage
    ctl command "clear @s" >/dev/null
    ctl fill -8 150 -8 8 150 8 minecraft:air >/dev/null
    ctl fill 0 150 0 0 150 0 minecraft:stone >/dev/null
    ctl setblock 1 150 0 minecraft:stone >/dev/null
    ctl setblock 2 150 0 minecraft:stone >/dev/null
    ctl wait 3
    if [ "$SELFTEST" = 1 ]; then cells=1; fi

    # A Copy/Paste gadget with a 3-cell plan, collected before the manager exists.
    ctl tp 0 150 4 >/dev/null
    ctl give "$COPY_TOOL" 1 >/dev/null || fail "the package did not provide $COPY_TOOL"
    ctl wait 2
    ctl select "$COPY_TOOL" >/dev/null || fail "cannot select $COPY_TOOL"
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] || phase_fail "the range reply was '$reply'"
    select_at 0 150 0 south

    # The manager, aimed at from its south face.
    ctl give "$MANAGER" 1 >/dev/null || fail "the package did not provide $MANAGER"
    ctl wait 2
    ctl command "tp @s 4 150 7 180 37" >/dev/null
    ctl look 180 37 >/dev/null
    ctl wait 20
    ctl place 4 150 5 --item "$MANAGER" >/dev/null || fail "cannot place the template manager"
    ctl wait 10
    echo "  crosshair: $(ctl looking-at 2>&1 | head -c 200)"

    # The gadget with its plan into slot 0.
    ctl select "$COPY_TOOL" >/dev/null || fail "cannot reselect $COPY_TOOL"
    ctl wait 2
    ctl command "item replace block 4 150 5 container.0 from entity @s weapon.mainhand" >/dev/null
    ctl wait 3

    # The baseline: the store is empty, so the list assertions below are exact.
    reply=$(command_reply "/buildinggadgets2 redprint list")
    echo "  empty list reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Redprints: a"; else want="Redprints: none"; fi
    [ "$reply" = "$want" ] || phase_fail "the empty list reply was '$reply', expected '$want'"

    # Two redprints saved from the manager: each save registers its name.
    ctl command "item replace block 4 150 5 container.1 with $REDPRINT_ITEM" >/dev/null
    ctl wait 3
    reply=$(command_reply "/buildinggadgets2 template save a")
    echo "  save a reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Template saved: a (1 cell)"; else want="Template saved: a (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the save a reply was '$reply', expected '$want'"
    ctl command "item replace block 4 150 5 container.1 with $REDPRINT_ITEM" >/dev/null
    ctl wait 3
    reply=$(command_reply "/buildinggadgets2 template save b")
    echo "  save b reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Template saved: b (1 cell)"; else want="Template saved: b (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the save b reply was '$reply', expected '$want'"

    reply=$(command_reply "/buildinggadgets2 redprint list")
    echo "  list reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Redprints: a"; else want="Redprints: a, b"; fi
    [ "$reply" = "$want" ] || phase_fail "the list reply was '$reply', expected '$want'"

    # A duplicate name is refused with upstream's message and changes nothing.
    ctl command "item replace block 4 150 5 container.1 with $REDPRINT_ITEM" >/dev/null
    ctl wait 3
    reply=$(command_reply "/buildinggadgets2 template save b")
    echo "  duplicate save reply: $reply"
    printf '%s' "$reply" | grep -q 'already in use' \
        || phase_fail "a duplicate redprint name was not refused: '$reply'"

    # remove a: the list loses it; a second remove fails.
    reply=$(command_reply "/buildinggadgets2 redprint remove a")
    echo "  remove a reply: $reply"
    echo "  chat after remove: $(ctl messages 6 | jq -c '.chat[-2:]')"
    [ "$reply" = "Successfully deleted redprint: a" ] || phase_fail "the remove reply was '$reply'"
    reply=$(command_reply "/buildinggadgets2 redprint list")
    echo "  list after remove: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Redprints: a, b"; else want="Redprints: b"; fi
    [ "$reply" = "$want" ] || phase_fail "the list after remove was '$reply', expected '$want'"
    reply=$(command_reply "/buildinggadgets2 redprint remove a")
    echo "  second remove reply: $reply"
    [ "$reply" = "Failed to delete redprint: a" ] || phase_fail "the second remove reply was '$reply'"

    # give b: a redprint carrying the 3 cells lands in the player's inventory.
    ctl command "clear @s" >/dev/null
    ctl wait 2
    ctl select 1 >/dev/null
    ctl wait 1
    reply=$(command_reply "/buildinggadgets2 redprint give b")
    echo "  give b reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Redprint given: b (1 cell)"; else want="Redprint given: b (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the give reply was '$reply', expected '$want'"
    got=$(ctl command "data get entity @s Inventory" 2>&1 | jq -r '.chat[0] // .error // ""')
    echo "  inventory after give: $(printf '%s' "$got" | head -c 400)"
    printf '%s' "$got" | grep -q "$REDPRINT_ITEM" || phase_fail "no redprint was given: $(printf '%s' "$got" | head -c 200)"
    printf '%s' "$got" | grep -q 'name: "b"' || phase_fail "the given redprint carries no name b"
    stored=$(printf '%s' "$got" | tr -d ' ' | grep -o '150,0]' | wc -l)
    echo "  given redprint carries $stored cells"
    [ "$stored" = "$cells" ] || phase_fail "the given redprint carries $stored cells, expected $cells"
    # Keep it in slot 1 for the load below.
    ctl command "item replace block 4 150 5 container.1 from entity @s weapon.mainhand" >/dev/null
    ctl wait 2

    # give a (removed): the differential failure, and nothing is given.
    ctl command "clear @s" >/dev/null
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 redprint give a")
    echo "  give a (removed) reply: $reply"
    printf '%s' "$reply" | grep -q 'Failed to give redprint a' \
        || phase_fail "a removed name was still given: '$reply'"
    got=$(ctl inventory | jq -r '[.counts["'"$REDPRINT_ITEM"'"] // 0] | add')
    echo "  redprints after giving a removed name: $got"
    [ "$got" = 0 ] || phase_fail "a removed name still gave $got redprints"

    # The store is the redprint's payload: the given redprint loads onto Cut/Paste…
    ctl command "item replace block 4 150 5 container.0 with $CUT_TOOL" >/dev/null
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 template load b")
    echo "  load b onto cut/paste reply: $reply"
    if [ "$SELFTEST" = 1 ]; then want="Template loaded: b (1 cell)"; else want="Template loaded: b (3 cells)"; fi
    [ "$reply" = "$want" ] || phase_fail "the load reply was '$reply', expected '$want'"
    ctl command "item replace entity @s weapon.mainhand from block 4 150 5 container.0" >/dev/null
    ctl wait 3
    reply=$(command_reply "/buildinggadgets2")
    echo "  cut gadget status after the load: $reply"
    printf '%s' "$reply" | grep -q "cut $cells" \
        || phase_fail "the loaded cut gadget's status does not name $cells cut cells: '$reply'"

    # …and after its name is removed, the same redprint item (still carrying the
    # cells) loads nothing: the world store is the authority, not the stack.
    reply=$(command_reply "/buildinggadgets2 redprint remove b")
    echo "  remove b reply: $reply"
    [ "$reply" = "Successfully deleted redprint: b" ] || phase_fail "the remove b reply was '$reply'"
    ctl command "item replace block 4 150 5 container.0 with $CUT_TOOL" >/dev/null
    ctl wait 2
    reply=$(command_reply "/buildinggadgets2 template load b")
    echo "  load after remove reply: $reply"
    printf '%s' "$reply" | grep -q 'no redprint named b' \
        || phase_fail "a removed redprint still loaded: '$reply'"

    # The frame for the visual-evidence gate, inside this same e2e leg.
    if [ -n "${SHOT_DIR:-}" ]; then
        mkdir -p "$SHOT_DIR"
        ctl command "tp @s 4 150 7 180 20" >/dev/null
        ctl look 180 20 >/dev/null
        ctl wait 10
        if ctl screenshot "$SHOT_DIR/redprint_data.png" >/dev/null 2>&1; then
            echo "  screenshot: $SHOT_DIR/redprint_data.png"
        else
            echo "  screenshot refused"
        fi
    fi
}

# The energy family (0.2.17): the gadget's FE buffer (500000, upstream's maxPower) pays 50 FE
# per cell (baseCost), creative pays nothing, and a click the buffer cannot fully pay for names
# `not enough energy`. Every case reads the parsed action bar and the buffer back after the
# held click: a held click writes and spends nothing, so the FE is unchanged (the deduction
# itself belongs to the held write, blocked(no-cancellable-placement)).
allowed_cells() { sed -n 's/.*- \([0-9][0-9]*\) cells* would be allowed.*/\1/p' <<<"$1"; }
reply_energy() { sed -n 's/.*energy \([0-9][0-9]*\/[0-9][0-9]*\).*/\1/p' <<<"$1"; }

energy_phase() {
    local name=energy_gate reply status want

    echo "== energy phase $name: the buffer caps the cells and the reply names it =="
    PHASE_REJECTED=0
    reset_stage
    ctl command "clear @s" >/dev/null
    ctl give "$TOOL" 1 >/dev/null || fail "the package did not provide $TOOL"
    ctl wait 2
    ctl select "$TOOL" >/dev/null || fail "cannot select $TOOL"
    ctl wait 2
    reply=$(set_mode grid)
    [ "$reply" = "Building Gadget mode set to grid" ] \
        || phase_fail "$name: the mode reply was '$reply'"
    reply=$(command_reply "/buildinggadgets2 range 5")
    [ "$reply" = "Building Gadget range set to 5" ] \
        || phase_fail "$name: the range reply was '$reply'"
    reply=$(set_place_on_top off)
    [ "$reply" = "Building Gadget place-on-top off" ] \
        || phase_fail "$name: the place-on-top reply was '$reply'"
    select_at 0 150 0 south

    # energy_case <stored FE> <cells the buffer pays for> <short: yes|no>
    energy_case() {
        local stored=$1 want=$2 short=$3

        echo "== energy $stored FE: $want cells paid for, short=$short =="
        reply=$(command_reply "/buildinggadgets2 energy $stored")
        [ "$reply" = "Building Gadget energy set to $stored/500000" ] \
            || phase_fail "$name: the energy $stored reply was '$reply'"
        status=$(command_reply "/buildinggadgets2")
        echo "  status: $status"
        printf '%s' "$status" | grep -q "energy $stored/500000" \
            || phase_fail "$name: the status does not name energy $stored/500000: '$status'"
        if [ "$SELFTEST" = 1 ]; then want=$((want + 1)); fi
        ctl use-item >/dev/null
        ctl wait 4
        reply=$(actionbar)
        echo "  reply: $reply"
        [ "$(allowed_cells "$reply")" = "$want" ] \
            || phase_fail "$name: $stored FE allowed '$(allowed_cells "$reply")' cells, expected $want"
        [ "$(reply_energy "$reply")" = "$stored/500000" ] \
            || phase_fail "$name: the reply read back '$(reply_energy "$reply")', expected $stored/500000 (a held click spends nothing)"
        if printf '%s' "$reply" | grep -q 'not enough energy'; then
            [ "$short" = yes ] || phase_fail "$name: a fully paid plan named a shortfall: '$reply'"
        else
            [ "$short" = no ] || phase_fail "$name: the shortfall was not named: '$reply'"
        fi
    }

    # Upstream's baseCost is 50 FE a cell: 0 pays for none, 100 for two, 250 for five, and the
    # whole 8-cell grid plan needs 400.
    energy_case 0 0 yes
    energy_case 100 2 yes
    energy_case 250 5 yes
    energy_case 500000 8 no

    # Creative pays no energy: the same empty buffer allows the whole plan.
    echo "== energy creative: free from an empty buffer =="
    reply=$(command_reply "/buildinggadgets2 energy 0")
    [ "$reply" = "Building Gadget energy set to 0/500000" ] \
        || phase_fail "$name: the energy 0 reply was '$reply'"
    ctl command "gamemode creative @s" >/dev/null
    ctl wait 2
    ctl use-item >/dev/null
    ctl wait 4
    reply=$(actionbar)
    echo "  reply: $reply"
    want=8
    if [ "$SELFTEST" = 1 ]; then want=9; fi
    [ "$(allowed_cells "$reply")" = "$want" ] \
        || phase_fail "$name: creative allowed '$(allowed_cells "$reply")' cells, expected $want"
    ctl command "gamemode survival @s" >/dev/null
    ctl wait 2
}

echo "== launch (survival world $WORLD; the package is installed in the instance) =="

launch "$WORLD"
ctl wait-ready 120
# The world was created creative, so its cheats are on and the owner runs at
# permission level 4 (the op-level redprint usages need it); every phase below
# then runs in survival, as an ordinary player's world does.
ctl command "gamemode survival @a" >/dev/null
ctl wait 3
echo "== a plank platform under the player at y=149; the clicked block floats at (0,150,0) =="
ctl command "time set noon"
ctl command "difficulty peaceful"
ctl command "worldborder set 59999968"
ctl command "kill @e[type=!minecraft:player,type=!minecraft:item]"
ctl command "clear @s"
ctl fill -8 140 -8 8 166 8 minecraft:air
ctl fill -4 149 1 4 149 7 minecraft:oak_planks
ctl fill 0 150 0 0 150 0 minecraft:stone
ctl tp 0 150 4
ctl wait 2

echo "== the destruction gadget id resolves only with the package =="
if ctl give "$DESTROY_TOOL" 1 >/dev/null 2>&1; then
    ctl wait 2
    got=$(ctl inventory | jq -r '[.counts["'"$DESTROY_TOOL"'"] // 0] | add')
    if [ "$got" -ge 1 ]; then
        echo "  $DESTROY_TOOL resolved (packaged game), count $got"
    else
        fail "the destruction gadget id $DESTROY_TOOL was not added to the inventory"
    fi
    ctl command "clear @s" >/dev/null
    ctl wait 2
else
    fail "the destruction gadget id $DESTROY_TOOL is unknown (control game without the package)"
fi

echo "== the exchange gadget id resolves only with the package =="
if ctl give "$EXCHANGE_TOOL" 1 >/dev/null 2>&1; then
    ctl wait 2
    got=$(ctl inventory | jq -r '[.counts["'"$EXCHANGE_TOOL"'"] // 0] | add')
    if [ "$got" -ge 1 ]; then
        echo "  $EXCHANGE_TOOL resolved (packaged game), count $got"
    else
        fail "the exchange gadget id $EXCHANGE_TOOL was not added to the inventory"
    fi
    ctl command "clear @s" >/dev/null
    ctl wait 2
else
    fail "the exchange gadget id $EXCHANGE_TOOL is unknown (control game without the package)"
fi

echo "== the copy/paste gadget id resolves only with the package =="
if ctl give "$COPY_TOOL" 1 >/dev/null 2>&1; then
    ctl wait 2
    got=$(ctl inventory | jq -r '[.counts["'"$COPY_TOOL"'"] // 0] | add')
    if [ "$got" -ge 1 ]; then
        echo "  $COPY_TOOL resolved (packaged game), count $got"
    else
        fail "the copy/paste gadget id $COPY_TOOL was not added to the inventory"
    fi
    ctl command "clear @s" >/dev/null
    ctl wait 2
else
    fail "the copy/paste gadget id $COPY_TOOL is unknown (control game without the package)"
fi

echo "== the cut/paste gadget id resolves only with the package =="
if ctl give "$CUT_TOOL" 1 >/dev/null 2>&1; then
    ctl wait 2
    got=$(ctl inventory | jq -r '[.counts["'"$CUT_TOOL"'"] // 0] | add')
    if [ "$got" -ge 1 ]; then
        echo "  $CUT_TOOL resolved (packaged game), count $got"
    else
        fail "the cut/paste gadget id $CUT_TOOL was not added to the inventory"
    fi
    ctl command "clear @s" >/dev/null
    ctl wait 2
else
    fail "the cut/paste gadget id $CUT_TOOL is unknown (control game without the package)"
fi

echo "== the carried gadget recipe crafts in a real crafting table =="
ctl setblock 3 150 4 minecraft:crafting_table
ctl wait 2
python3 "$PORT/tools/craft_gadget.py" "$SOCK" "$CTL" 3 150 4 \
    || fail "the carried gadget recipe did not craft (or its control matched)"

echo "== the carried destruction gadget recipe crafts in a real crafting table =="
ctl setblock 3 150 4 minecraft:crafting_table
ctl wait 2
python3 "$PORT/tools/craft_destruction.py" "$SOCK" "$CTL" 3 150 4 \
    || fail "the carried destruction gadget recipe did not craft (or its control matched)"

echo "== the carried exchange gadget recipe crafts in a real crafting table =="
ctl setblock 3 150 4 minecraft:crafting_table
ctl wait 2
python3 "$PORT/tools/craft_exchanging.py" "$SOCK" "$CTL" 3 150 4 \
    || fail "the carried exchange gadget recipe did not craft (or its control matched)"

echo "== the carried copy/paste gadget recipe crafts in a real crafting table =="
ctl setblock 3 150 4 minecraft:crafting_table
ctl wait 2
python3 "$PORT/tools/craft_copy.py" "$SOCK" "$CTL" 3 150 4 \
    || fail "the carried copy/paste gadget recipe did not craft (or its control matched)"

echo "== the carried cut/paste gadget recipe crafts in a real crafting table =="
ctl setblock 3 150 4 minecraft:crafting_table
ctl wait 2
python3 "$PORT/tools/craft_cut.py" "$SOCK" "$CTL" 3 150 4 \
    || fail "the carried cut/paste gadget recipe did not craft (or its control matched)"

echo "== the carried template manager recipe crafts in a real crafting table =="
ctl setblock 3 150 4 minecraft:crafting_table
ctl wait 2
python3 "$PORT/tools/craft_template.py" "$SOCK" "$CTL" 3 150 4 \
    || fail "the carried template manager recipe did not craft (or its control matched)"
ctl command "clear @s"
ctl wait 2
ctl tp 0 150 4
ctl wait 2

ctl give "$TOOL" 1 >/dev/null || fail "the package did not provide $TOOL"
ctl wait 2
[ "$(ctl inventory | jq -r '[.counts["'"$TOOL"'"] // 0] | add')" -ge 1 ] \
    || fail "$TOOL is missing from the inventory"
ctl select "$TOOL" >/dev/null || fail "cannot select $TOOL"
ctl wait 2
held=$(ctl inventory | jq -r '.held.item // "none"')
echo "held: $held"
[ "$held" = "$TOOL" ] || fail "the held item is $held, expected $TOOL"

# The energy family (0.2.17): charge the gadget through its item energy capability, so the
# earlier phases keep their full upstream cell counts (a fresh buffer is empty and would cap
# every one of them at 0). The energy phase at the end drains it deliberately.
echo "== charge the gadget's buffer through its item energy capability =="
reply=$(command_reply "/buildinggadgets2 energy 500000")
echo "  reply: $reply"
[ "$reply" = "Building Gadget energy set to 500000/500000" ] || fail "the charge reply was '$reply'"

echo "== the status reply says the build is held and why (mode is still the fresh default) =="
reply=$(command_reply "/buildinggadgets2 range 5")
[ "$reply" = "Building Gadget range set to 5" ] || fail "the range reply was '$reply'"
reply=$(command_reply "/buildinggadgets2")
echo "  reply: $reply"
[ "$reply" = "Building Gadget: mode build_to_me, range 5, block none, place-on-top off, energy 500000/500000, placement held (blocked: no-cancellable-placement)" ] \
    || phase_fail "the status reply was '$reply'"

# The default mode is a fresh gadget's `build_to_me`: no mode command has run yet.
phase build_to_me default 5 off '[[0,150,1],[0,150,2],[0,150,3]]'
phase horizontal_row horizontal_row 5 off '[[0,150,-1],[0,150,-2],[0,150,-3],[0,150,-4]]'
phase vertical_column vertical_column 5 off '[[0,148,0],[0,149,0],[0,151,0],[0,152,0]]'
phase vertical_wall vertical_wall 5 off "$(jq -cn '[range(-2;3) as $x | range(148;153) as $y | select($x != 0 or $y != 150) | [$x,$y,0]]')"
phase horizontal_wall horizontal_wall 3 off "$(jq -cn '[range(-1;2) as $x | range(1;4) as $z | [$x,150,$z]]')"
phase surface surface 5 off '[[0,150,1]]'
phase stairs stairs 5 off '[[0,151,-1],[0,152,-2],[0,153,-3],[0,154,-4]]'
phase grid grid 5 off "$(jq -cn '[range(-6;7;6) as $x | range(-6;7;6) as $z | select($x != 0 or $z != 0) | [$x,150,$z]]')"
phase grid_on_top grid 5 on "$(jq -cn '[range(-6;7;6) as $x | range(-6;7;6) as $z | [$x,151,$z]]')"

echo "== the status reply names the grid mode, the place-on-top setting and the hold =="
reply=$(command_reply "/buildinggadgets2")
echo "  reply: $reply"
[ "$reply" = "Building Gadget: mode grid, range 5, block minecraft:stone, place-on-top on, energy 500000/500000, placement held (blocked: no-cancellable-placement)" ] \
    || phase_fail "the final status reply was '$reply'"

# The world border's upper edges are exclusive: with the edge at x=19 the column at
# exactly 19 is refused (3 columns x 5 rows, minus the clicked block = 14), and with
# the edge at x=20 the same column is one cell inside and allowed (4 x 5 - 1 = 19).
border_phase edge_at_the_upper_bound 4 19
border_phase one_cell_inside_the_bound 6 24
ctl command "worldborder set 59999968" >/dev/null

deny_selection_phase
deny_destination_phase deny_destination_control 8
install_deny_extension
deny_destination_phase deny_destination 6

# The selection's cleaned state, on blocks the carried deny tag lets through.
clean_selection_phase
clean_transient_phase

# The destruction gadget's destination plan: two rigs whose counts differ by exactly the
# refused pair (the deny-tag piston head and the unbreakable bedrock).
destroy_phase destroy_refusals 1
destroy_phase destroy_control 3

# The exchange gadget's destination plan: the same rig, with the deny-tag member and
# the unbreakable block excluded and two ordinary stones included.
exchange_phase exchange_refusals 1
exchange_phase exchange_control 3

# The Copy/Paste gadget's Copy-mode collection: the same rig, with the deny-tag member
# and the unbreakable block excluded and two ordinary stones included.
copy_phase copy_refusals 1
copy_phase copy_control 3

# The Cut/Paste gadget's Cut-mode collection: the same rig, with the deny-tag member
# and the unbreakable block excluded and two ordinary stones included.
cut_phase cut_refusals 1
cut_phase cut_control 3

# The other four gadgets' FE buffers: the exchange buffer pays 100 FE a cell (0 -> none of
# the three rig cells, 200 -> two, full -> three) and the Cut/Paste buffer 50 (100 -> two);
# creative is free from empty, and SELFTEST expects one cell more everywhere.
gadget_energy_phase "$EXCHANGE_TOOL" "Exchanging Gadget" 500000 100 planned 0:0:yes 200:2:yes 500000:3:no
gadget_energy_phase "$CUT_TOOL" "Cut Paste Gadget" 5000000 50 cut 100:2:yes

# The Template Manager: placement facing, its two-slot menu and its container.
template_manager_phase

# The redprint world store: saved names, list, remove and give (0.2.15), before
# the template phase so the level's store starts empty.
redprint_data_phase

# The manager's template save/load through its two slots, as the command stand-in
# for the blocked GUI (0.2.14).
template_data_phase

# The gadgets' FE energy: the buffer, the 50 FE per cell and the item energy capability.
energy_phase


if [ "$SELFTEST" = 1 ]; then
    [ "$REJECTED_PHASES" -ge "$PHASES" ] \
        || fail "SELFTEST: only $REJECTED_PHASES of $PHASES phases rejected the wrong expectation ($SELFTEST_FAILURES assertions)"
    echo "FAIL: SELFTEST: all $PHASES phases rejected a deliberately wrong expectation ($SELFTEST_FAILURES assertions) (selftest, must fail)"
    exit 1
fi

echo "PASS: all five carried recipes crafted one gadget each with their ingredients consumed (a missing lapis matched nothing in each); all 9 modes held the build with the exact upstream cell count, 0 blocks written and 0 stone spent; the world border's upper edge refused the cell exactly on it while allowing it one cell inside; the carried buildinggadgets2:deny tag refused a sneak click on minecraft:piston_head (leaving minecraft:stone selected) while its destination rule counted 8 cells with ordinary snow and 6 once the test world named snow in the tag; the selection stored upstream's cleaned state: a lit furnace kept facing=west and dropped lit=true, and a ripe wheat was stored as age=0; the destruction gadget's parsed status named 1 planned cell with a deny-tag piston head and a -1-destroy-speed bedrock beside the click, 3 with two ordinary stones there, 0 removed in both, with the RenderBlock line recorded blocked(no-render-block-surface); the exchange gadget's action bar and parsed status named the same 1-with-refusals / 3-with-stones pair with 0 placed and 0 removed; the copy/paste gadget (the jar's gadget_copy_paste id) collected 1 cell with a deny-tag piston head and a -1-destroy-speed bedrock beside the click, 3 with two ordinary stones there, both replies showing 0 placed and 0 removed; and the cut/paste gadget (the jar's gadget_cut_paste id) collected the same 1-with-refusals / 3-with-stones pair, both replies showing 0 placed and 0 removed; the other four gadgets' buffers were registered with their own Config.powerConfig capacities: the exchange buffer allowed 0, 2 and 3 of the three-cell rig at 0, 200 and 500000 FE (100 FE a cell) and the Cut/Paste buffer 2 at 100 FE (50 a cell), both planning the whole rig from an empty buffer in creative; and the template manager's carried recipe crafted it, the block placed from opposite sides faced south and north, its two-slot container took the Copy/Paste gadget from a hopper while refusing stone and kept slot 1's paper, the loot table gave its block item, and breaking it returned the block and its contents (its menu opened: two own slots over the container read the hopper's copy gadget and paper, and the player's 36 below); and the manager's template command saved a Copy/Paste gadget's 3-cell plan onto paper as a template named rig (read back from the block's own Items), listed it, refused that template on a Cut/Paste gadget while a saved redprint loaded there, and refused a stone in slot 1"

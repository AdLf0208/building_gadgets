// Building Gadgets 2 for Horizon — the horizontal-row planner (pure).
//
// Ported from Building Gadgets 2 (Direwolf20-MC/BuildingGadgets2, MIT) for
// Minecraft 1.21.1 NeoForge. The upstream source was read for behaviour only;
// this is a clean-room Rust rewrite.
//
// Slice 1 (building gadget, horizontal row): a right click with the gadget
// builds a row of the selected block away from the player, starting at the
// clicked block and running along the clicked face's horizontal axis, bounded
// by the tool range and the player's supply. Each placed block consumes one
// item of that block's kind. Modes other than the row, the anchor, undo,
// energy and the GUI are later slices (see notes.md).
//
// This file is pure logic so it compiles and unit-tests as the crate's
// standalone library; the game-side glue lives in the bundle's support module.

pub const GADGET: &str = "buildinggadgets2:gadget_building";

/// The destruction gadget (slice 0.2.7): a second item that plans the cells a sneak
/// click would clear, using the deny tag's other documented consumer.
pub const DESTROY_GADGET: &str = "buildinggadgets2:gadget_destruction";

/// `GadgetUtils.isValidDestroyBlockState` has four clauses; this pin can query three. There is no
/// stamped block-class or `RenderBlock` query (and this port places no render block: the build is
/// held), so that one line is `blocked(no-render-block-surface)` and the other three are carried.
pub const NO_RENDER_BLOCK_SURFACE: &str = "no-render-block-surface";

/// Upstream's `GadgetNBT.getToolRange` default: one block.
pub const DEFAULT_RANGE: u32 = 1;
/// Upstream's range slider (`ModeRadialMenu`) allows 1..=15.
pub const MAX_RANGE: u32 = 15;

/// Upstream's `Config.powerConfig` for the building gadget: `maxPower`, the FE its buffer holds.
pub const MAX_ENERGY: u32 = 500_000;

/// Upstream's `baseCost`: the FE one placed cell costs.
pub const ENERGY_PER_CELL: u32 = 50;

/// The token a held reply names when the buffer cannot pay for the whole plan.
pub const NOT_ENOUGH_ENERGY: &str = "not enough energy";

/// One gadget's FE buffer, from upstream's `Config.powerConfig`: the capacity its `maxPower`
/// option sets and the FE its `baseCost` charges per cell of its operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnergySpec {
    /// The buffer's capacity (`maxPower`).
    pub capacity: u32,
    /// The FE one cell of the gadget's operation costs (`baseCost`).
    pub per_cell: u32,
}

impl EnergySpec {
    /// The building gadget: 500,000 FE, 50 per placed cell.
    pub const BUILDING: Self = Self {
        capacity: MAX_ENERGY,
        per_cell: ENERGY_PER_CELL,
    };
    /// The exchanging gadget: 500,000 FE, 100 per exchanged cell.
    pub const EXCHANGING: Self = Self {
        capacity: 500_000,
        per_cell: 100,
    };
    /// The Cut/Paste gadget: 5,000,000 FE, 50 per cell (checked during Cut, charged during Paste).
    pub const CUT_PASTE: Self = Self {
        capacity: 5_000_000,
        per_cell: 50,
    };
    /// The Copy/Paste gadget: 1,000,000 FE, 50 per pasted cell (Copy itself is free).
    pub const COPY_PASTE: Self = Self {
        capacity: 1_000_000,
        per_cell: 50,
    };
    /// The destruction gadget: 2,000,000 FE, 50 per destroyed cell.
    pub const DESTRUCTION: Self = Self {
        capacity: 2_000_000,
        per_cell: 50,
    };

    /// `receiveEnergy` never overfills: the value clamped to the capacity.
    #[must_use]
    pub fn clamp(self, value: u32) -> u32 {
        value.min(self.capacity)
    }

    /// The FE `cells` of this gadget's operation cost.
    #[must_use]
    pub fn cost(self, cells: usize) -> u32 {
        self.per_cell
            .saturating_mul(u32::try_from(cells).unwrap_or(u32::MAX))
    }
}

/// Every gadget the package registers, with the display name its replies use and its FE
/// buffer: upstream overrides `getEnergyMax`/`getEnergyCost` per gadget class and
/// `BaseGadget` registers `Capabilities.EnergyStorage.ITEM` with them.
pub const GADGETS: [(&str, &str, EnergySpec); 5] = [
    (GADGET, "Building Gadget", EnergySpec::BUILDING),
    (EXCHANGE_GADGET, "Exchanging Gadget", EnergySpec::EXCHANGING),
    (CUT_GADGET, "Cut Paste Gadget", EnergySpec::CUT_PASTE),
    (COPY_GADGET, "Copy Paste Gadget", EnergySpec::COPY_PASTE),
    (
        DESTROY_GADGET,
        "Destruction Gadget",
        EnergySpec::DESTRUCTION,
    ),
];

/// The buffer of the gadget `id` names; `None` for an item that is not one of the five.
#[must_use]
pub fn gadget_energy(id: &str) -> Option<EnergySpec> {
    let row = GADGETS.iter().find(|(gadget, ..)| *gadget == id);
    row.map(|(.., spec)| *spec)
}

/// The display name of the gadget `id` names, as its replies say it.
#[must_use]
pub fn gadget_name(id: &str) -> Option<&'static str> {
    let row = GADGETS.iter().find(|(gadget, ..)| *gadget == id);
    row.map(|(_, name, _)| *name)
}

/// Vanilla's `server.properties` default for `spawn-protection` (blocks around the shared
/// spawn): the value the server uses when its file does not carry the key.
pub const VANILLA_SPAWN_PROTECTION: i32 = 16;

/// `Commands.LEVEL_ADMINS`: an operator bypasses spawn protection
/// (`DedicatedServer.isSpawnProtected`'s `player.hasPermissions(2)`).
pub const LEVEL_ADMINS: u8 = 2;

/// What the game answers about one player's right to build a gadget cell: the same gate
/// vanilla's `ServerLevel.mayInteract` applies to the player's own placement, which the
/// actor-free `Level.setBlock` write does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditRights {
    /// `Player.mayBuild`: survival and creative may; a spectator may not; an adventure player
    /// depends on the stack (`may_use_at`).
    pub may_build: bool,
    /// `Player.mayUseItemAt`: the game's own "may this player use this stack here" check.
    pub may_use_at: bool,
    /// The level's world border as `[min_x, min_z, max_x, max_z]`, checked per cell.
    pub border: Option<[f64; 4]>,
    /// A dedicated server process (`Dist::DedicatedServer`); an integrated server never
    /// applies spawn protection.
    pub dedicated: bool,
    /// The player's permission level is at least [`LEVEL_ADMINS`].
    pub op: bool,
    /// The server's `spawn-protection` radius, 0 when it is off.
    pub spawn_protection: i32,
    /// The world's shared spawn (`LevelData.getRespawnData`).
    pub spawn: Option<[i32; 3]>,
    /// The destination is in the Overworld, the only dimension spawn protection covers.
    pub in_overworld: bool,
}

/// Whether the player may place a block at `pos`: vanilla's `ServerLevel.mayInteract` plus the
/// build permission its own placement would need.
#[must_use]
pub fn may_edit(pos: [i32; 3], rights: &EditRights) -> bool {
    rights.may_build
        && rights.may_use_at
        && inside_border(pos, rights.border)
        && !spawn_protected(pos, rights)
}

/// `WorldBorder.isWithinBounds`: the block's own x/z against the border's edges. The upper
/// edges are **exclusive** (`min <= v < max`), as `BorderGeometry::is_within_bounds` is for a
/// zero margin (`crates/horizon-core/src/geometry/border.rs:240-243`): the cell whose
/// coordinate equals `max` is outside the border.
#[must_use]
pub fn inside_border(pos: [i32; 3], border: Option<[f64; 4]>) -> bool {
    let Some([min_x, min_z, max_x, max_z]) = border else {
        return true;
    };
    let x = f64::from(pos[0]);
    let z = f64::from(pos[2]);
    x >= min_x && x < max_x && z >= min_z && z < max_z
}

/// `DedicatedServer.isSpawnProtected(pos, player)`: a non-operator inside a positive
/// `spawn-protection` radius of the Overworld's shared spawn.
#[must_use]
pub fn spawn_protected(pos: [i32; 3], rights: &EditRights) -> bool {
    if !rights.dedicated || rights.op || rights.spawn_protection <= 0 || !rights.in_overworld {
        return false;
    }
    let Some(spawn) = rights.spawn else {
        return false;
    };
    let radius = rights.spawn_protection.max(1);
    (pos[0] - spawn[0]).abs() <= radius && (pos[2] - spawn[2]).abs() <= radius
}

/// `server.properties`'s `spawn-protection` (the first key of that name), or vanilla's default
/// when the file carries no number for it.
#[must_use]
pub fn spawn_protection_from(properties: &str) -> i32 {
    properties
        .lines()
        .filter_map(|line| line.trim().split_once('='))
        .find(|(key, _)| key.trim() == "spawn-protection")
        .and_then(|(_, value)| value.trim().parse::<i32>().ok())
        .unwrap_or(VANILLA_SPAWN_PROTECTION)
}

/// Upstream's `buildinggadgets2:deny` block tag (`BG2BlockTags.BG2DENY`), carried verbatim as
/// `data/buildinggadgets2/tags/block/deny.json`: the blocks a sneak click may not select
/// (`GadgetUtils.isValidBlockState`) and, in the port, a cell a build never writes into.
pub const DENY_TAG: &str = "buildinggadgets2:deny";

/// The tag's answer as a refusal: `Some(true)` is the merged tag naming the block. An unknown
/// block or tag (`Some(false)`) and a tag registry that has not loaded yet (`None`) are not a
/// refusal — the host's own contract (`TagsHost::block_in_tag`), so an unloaded table cannot
/// make the gadget refuse a plain block.
#[must_use]
pub fn denied(in_deny_tag: Option<bool>) -> bool {
    in_deny_tag == Some(true)
}

/// What the game says about the fluid at a cell (`FluidState`), the fluid clause of
/// [`selectable`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidAt {
    /// `FluidState.getAmount`: 0 for the empty fluid.
    pub amount: u32,
    /// `FluidState.isSource`: a flowing fluid is not selectable.
    pub source: bool,
}

/// The fluid facts a vanilla liquid block state string encodes, for the two liquid
/// blocks whose flowing state the ee172b7 pin's `state_fluid_state` cannot name:
/// `minecraft:water` and `minecraft:lava`. `level=0` is a source; `level=1..=15` is
/// flowing (8 and up falling), the same reading as the engine's `FluidState::from_block`.
/// `None` for any other block or malformed row, so the host's own read stands.
#[must_use]
pub fn state_liquid_fluid(state: &str) -> Option<FluidAt> {
    let parsed = parse_state(state)?;
    if !matches!(parsed.block, "minecraft:water" | "minecraft:lava") {
        return None;
    }
    let value = parsed
        .properties
        .iter()
        .find(|(name, _)| *name == "level")?
        .1;
    let level: u32 = value.parse().ok()?;
    if level > 15 {
        return None;
    }
    let amount = if level == 0 || level >= 8 {
        8
    } else {
        8 - level
    };
    Some(FluidAt {
        amount,
        source: level == 0,
    })
}

/// `GadgetUtils.isValidBlockState`: what a sneak right click may store in the gadget — a block
/// that is not in the deny tag, that has a readable destroy speed and is not unbreakable, and
/// that is not a flowing fluid. `None` for a fact the host could not answer refuses it, as the
/// 0.1.0 port did for the state reads it asked.
#[must_use]
pub fn selectable(
    in_deny_tag: Option<bool>,
    destroy_speed: Option<f32>,
    fluid: Option<FluidAt>,
) -> bool {
    !denied(in_deny_tag)
        && destroy_speed.is_some_and(|speed| speed >= 0.0)
        && acceptable_fluid(fluid)
}

/// The facts one destination cell answers: the three queryable clauses
/// `isValidDestroyBlockState` needs, plus the fluid `GadgetUtils.isValidBlockState`
/// reads. The fourth Java clause (`RenderBlock`) has no stamped surface here - see
/// [`NO_RENDER_BLOCK_SURFACE`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DestroyFacts {
    /// `BlockState.isAir()`, answered by the block's id.
    pub air: bool,
    /// `BlockState.getDestroySpeed`: -1 for bedrock and other unbreakable blocks.
    pub destroy_speed: Option<f32>,
    /// The merged `buildinggadgets2:deny` tag's answer (None before tags load).
    pub deny_tagged: Option<bool>,
    /// The fluid in the cell. The exchange, Copy and Cut rules refuse a flowing
    /// one; the destruction rule does not read it (upstream's
    /// `isValidDestroyBlockState` has no fluid clause).
    pub fluid: Option<FluidAt>,
    /// Whether the block state has a block entity (`BlockState.hasBlockEntity`).
    /// `BaseMode.isExchangingValid` refuses such a destination; the destruction,
    /// Copy and Cut rules do not read it.
    pub block_entity: bool,
}

/// The world view the destruction planner reads, one cell at a time.
pub trait DestroyWorld {
    fn facts(&mut self, pos: [i32; 3]) -> Option<DestroyFacts>;
}

/// `GadgetUtils.isValidDestroyBlockState` (`GadgetUtils.java:56-61`), plus the deny tag's
/// destination clause the brief assigns to this gadget (`BG2DENY`'s other consumer).
/// Air, an unbreakable block (`destroySpeed < 0`, bedrock in 26.3) and a deny-tag member are
/// refused; a fact the host cannot answer (`None` destroy speed) is refused rather than guessed.
/// The fourth Java clause (`instanceof RenderBlock`) has no stamped surface here and is
/// [`NO_RENDER_BLOCK_SURFACE`] — it is not invented as a query.
#[must_use]
pub fn destroyable(facts: DestroyFacts) -> bool {
    !facts.air
        && facts.destroy_speed.is_some_and(|speed| speed >= 0.0)
        && !denied(facts.deny_tagged)
}

/// The destination rule the Copy and Cut gadgets share, `GadgetUtils.isValidBlockState`:
/// [`destroyable`]'s clauses plus the fluid one - a cell whose fluid is flowing is
/// refused, while the empty fluid and a source are accepted. The exchange gadget adds
/// its block-entity clause in [`exchange_valid`]. The destruction gadget keeps
/// [`destroyable`] alone: upstream's `isValidDestroyBlockState` has no fluid clause.
#[must_use]
pub fn valid_destination(facts: DestroyFacts) -> bool {
    destroyable(facts) && acceptable_fluid(facts.fluid)
}

/// The fluid clause both upstream rules share: an empty fluid and a source are accepted,
/// a flowing one is refused (`!getFluidState().isEmpty() && !getFluidState().isSource()`).
/// An unanswered read (`None`) is not a refusal, per the host's own contract.
fn acceptable_fluid(fluid: Option<FluidAt>) -> bool {
    fluid.is_none_or(|fluid| fluid.amount == 0 || fluid.source)
}

/// The exchange gadget's per-item settings, upstream's `GadgetNBT.ToggleableSettings`
/// triple this port reads (`FUZZY`, `AFFECT_TILES`, `CONNECTED_AREA`) plus the state a
/// sneak click selected (`GadgetNBT.getGadgetBlockState`). The settings screen is not
/// ported; the `/buildinggadgets2 fuzzy`, `affecttiles` and `connectedarea` commands set
/// them on the held stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExchangeSettings<'a> {
    /// `FUZZY`: on, every valid destination but the selected state is planned; off,
    /// only a destination whose state equals the clicked crosshair state.
    pub fuzzy: bool,
    /// `AFFECT_TILES`: whether a destination carrying a block entity is allowed.
    pub affect_tiles: bool,
    /// `CONNECTED_AREA`: keep only the planned cells reachable from the clicked
    /// cell through face-adjacent planned cells (`BaseMode.removeUnConnected`).
    pub connected_area: bool,
    /// The selected block state string as the gadget's component stores it; `None` is
    /// upstream's air default (`GadgetNBT.getGadgetBlockState`).
    pub selected: Option<&'a str>,
}

/// The exchange planner's world view: the destination facts every plan reads, plus the
/// codec-faithful identity of a cell's block state. That identity is the same
/// canonical state string the selection is stored as, so upstream's
/// `BlockState.equals` is one string comparison here.
pub trait ExchangeWorld: DestroyWorld {
    /// The canonical state string at `pos`, or `None` when the cell is unreadable.
    fn state_id(&mut self, pos: [i32; 3]) -> Option<String>;
}

/// The exchange destination rule, `BaseMode.isExchangingValid`: [`valid_destination`],
/// then the block-entity clause - a destination whose block state carries a block
/// entity (a chest, a furnace, a machine) is refused unless `affect_tiles` is on -
/// then the state clause:
///
/// - `fuzzy` off: the destination's state must equal the crosshair's (the clicked
///   block, as upstream reads `VectorHelper.getLookingAt`);
/// - `fuzzy` on: it must differ from the gadget's selected state (upstream's air
///   default never equals a non-air cell, and air is refused before this).
///
/// A cell whose state the host cannot name is refused rather than guessed. Upstream's
/// `RenderBlock` clause of the fuzzy branch has no stamped surface here
/// ([`NO_RENDER_BLOCK_SURFACE`]).
#[must_use]
pub fn exchange_valid(
    facts: DestroyFacts,
    state: Option<&str>,
    crosshair: Option<&str>,
    settings: ExchangeSettings<'_>,
) -> bool {
    if !valid_destination(facts) {
        return false;
    }
    if facts.block_entity && !settings.affect_tiles {
        return false;
    }
    match (state, settings.fuzzy) {
        (Some(state), true) => settings.selected != Some(state),
        (Some(state), false) => crosshair == Some(state),
        (None, _) => false,
    }
}

/// The cells one destruction click plans: a single horizontal layer at the clicked block's
/// height, `range` blocks out on both horizontal axes (upstream's five LEFT/RIGHT/UP/DOWN/DEPTH
/// sliders expressed with this port's one `range`, depth fixed to one layer). Only cells whose
/// block passes [`destroyable`] are planned; an unloaded or air cell is skipped, not stopped at.
/// This is a **plan only** — the cell list is stored on the stack, nothing is removed.
#[must_use]
pub fn destroy_plan(world: &mut impl DestroyWorld, clicked: [i32; 3], range: u32) -> Vec<[i32; 3]> {
    layer_plan(world, clicked, range, destroyable)
}

/// The one horizontal layer both destination planners share: `range` blocks out on
/// both horizontal axes around the clicked block, keeping the cells whose facts the
/// caller's predicate accepts. An unloaded or empty cell is skipped, not stopped at.
fn layer_plan(
    world: &mut impl DestroyWorld,
    clicked: [i32; 3],
    range: u32,
    keep: fn(DestroyFacts) -> bool,
) -> Vec<[i32; 3]> {
    if range == 0 {
        return Vec::new();
    }
    let reach = i32::try_from(range).unwrap_or(i32::MAX);
    let mut cells = Vec::new();
    for x in (clicked[0] - reach)..=(clicked[0] + reach) {
        for z in (clicked[2] - reach)..=(clicked[2] + reach) {
            let pos = [x, clicked[1], z];
            if world.facts(pos).is_some_and(keep) {
                cells.push(pos);
            }
        }
    }
    cells
}

/// The action bar line after a destruction plan is made: the count the buffer pays for and
/// the honest hold (the plan writes nothing, so 0 cells are removed).
#[must_use]
pub fn destroy_reply(cap: EnergyCap) -> String {
    let cells = if cap.allowed == 1 { "cell" } else { "cells" };
    format!(
        "Destruction Gadget: planned {} {cells}, 0 removed (blocked: {NO_CANCELLABLE_PLACEMENT}{})",
        cap.allowed,
        cap.shortfall()
    )
}

/// The `/buildinggadgets2` status line while holding the destruction gadget. `None` is a gadget
/// that has not planned yet, so its honest count is 0. `energy` is its own FE buffer.
#[must_use]
pub fn destroy_status_reply(range: u32, planned: Option<usize>, energy: EnergyView) -> String {
    format!(
        "Destruction Gadget: range {range}, planned {} cells, 0 removed, energy {}/{} (blocked: {NO_CANCELLABLE_PLACEMENT})",
        planned.unwrap_or(0),
        energy.stored,
        energy.capacity
    )
}

/// The exchange gadget (slice 0.2.8). The 1.3.9 jar names the item
/// `buildinggadgets2:gadget_exchanging` (`GadgetExchanger` is the Java *class*). Its
/// destination rule is `BaseMode.isExchangingValid` + `GadgetUtils.isValidBlockState`:
/// the same three queried clauses as the destruction planner (air, destroy speed and
/// the deny tag). The write `BuildingUtils.exchange` would make stays held.
pub const EXCHANGE_GADGET: &str = "buildinggadgets2:gadget_exchanging";

/// The exchange destination plan. Each cell of the shared one-layer maths is judged by
/// [`exchange_valid`] with its own state identity and the crosshair's (the clicked
/// cell's) state, as upstream reads `VectorHelper.getLookingAt` once per plan. The
/// `RenderBlock` clause stays [`NO_RENDER_BLOCK_SURFACE`] instead of being invented.
/// Nothing is swapped here.
#[must_use]
pub fn exchange_plan(
    world: &mut impl ExchangeWorld,
    clicked: [i32; 3],
    range: u32,
    settings: ExchangeSettings<'_>,
) -> Vec<[i32; 3]> {
    exchange_plan_at(world, clicked, clicked, range, settings)
}

/// [`exchange_plan`] with the plan's centre (`base`) separate from the block under the
/// crosshair (`crosshair`). Upstream separates them too: `BaseGadget.getHitPos` hands
/// `BaseMode.collect` the anchor's position when one is set, while
/// `BaseMode.isExchangingValid` still reads `VectorHelper.getLookingAt` - the actually
/// clicked block - for its compare branch.
#[must_use]
pub fn exchange_plan_at(
    world: &mut impl ExchangeWorld,
    base: [i32; 3],
    crosshair: [i32; 3],
    range: u32,
    settings: ExchangeSettings<'_>,
) -> Vec<[i32; 3]> {
    if range == 0 {
        return Vec::new();
    }
    let crosshair = world.state_id(crosshair);
    let reach = i32::try_from(range).unwrap_or(i32::MAX);
    let mut cells = Vec::new();
    for x in (base[0] - reach)..=(base[0] + reach) {
        for z in (base[2] - reach)..=(base[2] + reach) {
            let pos = [x, base[1], z];
            let Some(facts) = world.facts(pos) else {
                continue;
            };
            let state = world.state_id(pos);
            if exchange_valid(facts, state.as_deref(), crosshair.as_deref(), settings) {
                cells.push(pos);
            }
        }
    }
    if settings.connected_area {
        return connected_cells(&cells, base);
    }
    cells
}

/// `BaseMode.removeUnConnected`: keep only the cells reachable from `start`
/// through face-adjacent cells of the planned set (a BFS). Upstream starts the
/// walk at the clicked cell, so a click that is not itself planned keeps
/// nothing. The kept cells stay in the plan's own order.
#[must_use]
pub fn connected_cells(cells: &[[i32; 3]], start: [i32; 3]) -> Vec<[i32; 3]> {
    use std::collections::{BTreeSet, VecDeque};

    let planned: BTreeSet<[i32; 3]> = cells.iter().copied().collect();
    if !planned.contains(&start) {
        return Vec::new();
    }
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    visited.insert(start);
    queue.push_back(start);
    while let Some(pos) = queue.pop_front() {
        for step in [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ] {
            let next = [pos[0] + step[0], pos[1] + step[1], pos[2] + step[2]];
            if planned.contains(&next) && visited.insert(next) {
                queue.push_back(next);
            }
        }
    }
    cells
        .iter()
        .copied()
        .filter(|cell| visited.contains(cell))
        .collect()
}

/// The action bar line after an exchange plan. The hold is explicit: the plan places
/// nothing and removes nothing while `placement_hold()` stands, and the count is what the
/// exchange buffer pays for.
#[must_use]
pub fn exchange_reply(cap: EnergyCap) -> String {
    let cells = if cap.allowed == 1 { "cell" } else { "cells" };
    format!(
        "Exchanging Gadget: planned {} {cells}, 0 placed, 0 removed (blocked: {NO_CANCELLABLE_PLACEMENT}{})",
        cap.allowed,
        cap.shortfall()
    )
}

/// The `/buildinggadgets2` status line while the exchange gadget is held. `None` is a
/// gadget that has not planned yet, so its honest count is 0. `energy` is its own buffer.
#[must_use]
pub fn exchange_status_reply(range: u32, planned: Option<usize>, energy: EnergyView) -> String {
    format!(
        "Exchanging Gadget: range {range}, planned {} cells, 0 placed, 0 removed, energy {}/{} (blocked: {NO_CANCELLABLE_PLACEMENT})",
        planned.unwrap_or(0),
        energy.stored,
        energy.capacity
    )
}

/// The anchor key's saved state: upstream's `ANCHOR_POS` + `ANCHOR_LIST` + `ANCHOR_SIDE`
/// item components (`PacketAnchor`). The command `/buildinggadgets2 anchor save|clear` is
/// its stand-in, as the range and settings commands stand in for the wheel and the
/// settings screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    /// The anchored block, `GadgetNBT.getAnchorPos` (upstream's `nullPos` sentinel is
    /// `Option::None` here).
    pub pos: [i32; 3],
    /// The saved plan's cells **relative** to [`Anchor::pos`], `GadgetNBT.getAnchorList`.
    pub cells: Vec<[i32; 3]>,
    /// The face the anchor was set on, `GadgetNBT.getAnchorSide` (upstream stores the
    /// `Direction` ordinal; a face normal here). `None` when the component carried none.
    pub side: Option<[i32; 3]>,
}

/// `PacketAnchor`: an anchor stores the looked-at block, the hit side and the plan's cells
/// relative to it (`BaseMode.collect` returns positions relative to its start).
#[must_use]
pub fn anchor_from_plan(pos: [i32; 3], side: [i32; 3], plan: &[[i32; 3]]) -> Anchor {
    let mut cells = Vec::with_capacity(plan.len());
    for cell in plan {
        cells.push([cell[0] - pos[0], cell[1] - pos[1], cell[2] - pos[2]]);
    }
    Anchor {
        pos,
        cells,
        side: Some(side),
    }
}

/// `BaseMode.collect`'s anchor branch: with a saved list the plan is exactly the saved cells
/// at the anchor position - the world is not consulted - and `None` when the list is empty
/// (the mode plans in the world, centred on [`plan_base`]).
#[must_use]
pub fn anchored_cells(anchor: &Anchor) -> Option<Vec<[i32; 3]>> {
    if anchor.cells.is_empty() {
        return None;
    }
    let mut cells = Vec::with_capacity(anchor.cells.len());
    for cell in &anchor.cells {
        cells.push(offset(anchor.pos, *cell, 1));
    }
    Some(cells)
}

/// `BaseGadget.getHitPos`: the position a plan is centred on - the anchor's when one is set,
/// the clicked block otherwise.
#[must_use]
pub fn plan_base(anchor: Option<&Anchor>, clicked: [i32; 3]) -> [i32; 3] {
    anchor.map_or(clicked, |anchor| anchor.pos)
}

/// How far the anchor's ray reaches, upstream's `Config.RAYTRACE_RANGE` default (32).
pub const ANCHOR_REACH: f64 = 32.0;

/// `buildinggadgets2.messages.anchorset`, as upstream appends it: the position in
/// `BlockPos.toShortString` form.
#[must_use]
pub fn anchor_set_reply(pos: [i32; 3]) -> String {
    format!("Anchor Set to: ({}, {}, {})", pos[0], pos[1], pos[2])
}

/// `buildinggadgets2.messages.anchorcleared`.
pub const ANCHOR_CLEARED: &str = "Anchor Cleared";

/// The answer when the crosshair is not on a block: upstream returns silently, a command
/// line cannot.
pub const ANCHOR_NO_BLOCK: &str = "Look at a block to set the anchor";

/// The Copy/Paste gadget (slice 0.2.9). The 1.3.9 jar names the item
/// `buildinggadgets2:gadget_copy_paste` (`GadgetCopyPaste` is the Java *class*; the 0.2.9
/// brief's `gadget_paste` is shipped by no file in the jar). Copy mode's collection keeps
/// the cells `GadgetUtils.isValidBlockState` accepts — the same three queried clauses as
/// the destruction/exchange planners — and writes AIR for a refused cell. The stored list
/// and the `BuildingUtils.build`/`exchange` call Paste mode makes stay held.
pub const COPY_GADGET: &str = "buildinggadgets2:gadget_copy_paste";

/// The Copy-mode destination collection. `Copy.collectWorld` walks the area around
/// `BaseGadget.getHitPos` - the anchor's block when one is saved, the clicked block
/// otherwise ([`plan_base`]) - and keeps the cells whose block state is valid; this
/// slice's one-layer rig uses the same shared `layer_plan` as 0.2.7/0.2.8, with
/// [`valid_destination`] (the fluid clause included), so the verified layer maths is not
/// re-derived. Air, an unbreakable block, a deny-tag member and a flowing fluid are excluded.
/// A non-empty saved anchor list is the plan itself (`BaseMode.collect`): the world is not
/// scanned, exactly as for the building and exchange gadgets.
#[must_use]
pub fn copy_plan(
    world: &mut impl DestroyWorld,
    anchor: Option<&Anchor>,
    clicked: [i32; 3],
    range: u32,
) -> Vec<[i32; 3]> {
    if let Some(cells) = anchor.and_then(anchored_cells) {
        return cells;
    }
    layer_plan(world, plan_base(anchor, clicked), range, valid_destination)
}

/// The action bar line after a Copy collection: the count and the honest hold (nothing
/// is pasted, so 0 cells are placed and 0 removed).
#[must_use]
pub fn copy_reply(count: usize) -> String {
    let cells = if count == 1 { "cell" } else { "cells" };
    format!(
        "Copy Paste Gadget: copied {count} {cells}, 0 placed, 0 removed (blocked: {NO_CANCELLABLE_PLACEMENT})"
    )
}

/// The `/buildinggadgets2` status line while the Copy/Paste gadget is held. `energy` is its
/// own buffer; the Copy collection itself is free upstream, so its reply carries no cap.
#[must_use]
pub fn copy_status_reply(range: u32, planned: Option<usize>, energy: EnergyView) -> String {
    format!(
        "Copy Paste Gadget: range {range}, copied {} cells, 0 placed, 0 removed, energy {}/{} (blocked: {NO_CANCELLABLE_PLACEMENT})",
        planned.unwrap_or(0),
        energy.stored,
        energy.capacity
    )
}

/// The Cut/Paste gadget (slice 0.2.10). The 1.3.9 jar names the item
/// `buildinggadgets2:gadget_cut_paste` (`GadgetCutPaste` is the Java *class*). Its Cut-mode
/// collection keeps the cells `GadgetUtils.isValidBlockState` accepts — the same three
/// queried clauses as the destruction/exchange/copy planners — and writes AIR for a refused
/// cell. The stored list and the `BuildingUtils.buildWithTileData`/`removeTickHandler` calls
/// Paste/Cut make stay held.
pub const CUT_GADGET: &str = "buildinggadgets2:gadget_cut_paste";

/// The Cut-mode destination collection. `GadgetCutPaste.cutAndStore` walks the AABB around
/// `BaseGadget.getHitPos` - the anchor's block when one is saved, the clicked block
/// otherwise ([`plan_base`]) - and keeps the cells whose block state is valid; this
/// slice's one-layer rig uses the same shared `layer_plan` as 0.2.7/0.2.8/0.2.9, with
/// [`valid_destination`] (the fluid clause included), so the verified layer maths is not
/// re-derived. The area caps (500 per axis, 100000 cells), `mayInteract` and the
/// `RenderBlock`/`RELOCATION_NOT_SUPPORTED` clauses are recorded, not faked. A non-empty
/// saved anchor list is the plan itself (`BaseMode.collect`): the world is not scanned.
#[must_use]
pub fn cut_plan(
    world: &mut impl DestroyWorld,
    anchor: Option<&Anchor>,
    clicked: [i32; 3],
    range: u32,
) -> Vec<[i32; 3]> {
    if let Some(cells) = anchor.and_then(anchored_cells) {
        return cells;
    }
    layer_plan(world, plan_base(anchor, clicked), range, valid_destination)
}

/// The action bar line after a Cut collection: the count the cut buffer pays for and the
/// honest hold (nothing is cut, so 0 cells are placed and 0 removed).
#[must_use]
pub fn cut_reply(cap: EnergyCap) -> String {
    let cells = if cap.allowed == 1 { "cell" } else { "cells" };
    format!(
        "Cut Paste Gadget: cut {} {cells}, 0 placed, 0 removed (blocked: {NO_CANCELLABLE_PLACEMENT}{})",
        cap.allowed,
        cap.shortfall()
    )
}

/// The `/buildinggadgets2` status line while the Cut/Paste gadget is held. `energy` is its
/// own buffer.
#[must_use]
pub fn cut_status_reply(range: u32, planned: Option<usize>, energy: EnergyView) -> String {
    format!(
        "Cut Paste Gadget: range {range}, cut {} cells, 0 placed, 0 removed, energy {}/{} (blocked: {NO_CANCELLABLE_PLACEMENT})",
        planned.unwrap_or(0),
        energy.stored,
        energy.capacity
    )
}

/// One property of a block's state as the game publishes it: its name and how many values it
/// allows. The count is part of upstream's identity: `GadgetUtils.DENY_PROPERTIES` lists eight
/// distinct `IntegerProperty` instances named `age`, so `AGE_7` (eight values) is denied while a
/// mod's own seven-valued `age` is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyFacts {
    /// The property's name, as the state string spells it (`half`, `waterlogged`, `age`).
    pub name: String,
    /// How many values the property allows (`BlockStateProperties.AGE_7` has eight).
    pub values: usize,
}

/// The `age` properties upstream lists: `AGE_1`, `AGE_2`, `AGE_3`, `AGE_4`, `AGE_5`, `AGE_7`,
/// `AGE_15` and `AGE_25`, whose value counts are these. `BlockStateProperties` has no `AGE_6`, and a
/// mod's own seven-valued `age` occupies no listed instance.
const DENIED_AGE_VALUES: [usize; 8] = [2, 3, 4, 5, 6, 8, 16, 26];

/// The single two-valued properties upstream lists, by the name the state string spells:
/// `DoublePlantBlock.HALF`, `WATERLOGGED`, `LIT`, `HAS_RECORD`, `HAS_BOOK`, `OPEN` and `STAGE`.
const DENIED_TWO_VALUED: [&str; 7] = [
    "half",
    "waterlogged",
    "lit",
    "has_record",
    "has_book",
    "open",
    "stage",
];

/// Whether upstream's `cleanBlockState` drops `name`: the property is one of its
/// `DENY_PROPERTIES` (`GadgetUtils.java:53-58`). Upstream compares property instances, so the value
/// count is part of the identity; a name the list does not carry is kept, whatever its values.
#[must_use]
pub fn denied_property(name: &str, values: usize) -> bool {
    if name == "age" {
        DENIED_AGE_VALUES.contains(&values)
    } else {
        values == 2 && DENIED_TWO_VALUED.contains(&name)
    }
}

/// A serialized block state split into its block id and its property list, as the game writes it
/// (`minecraft:oak_door[facing=east,half=upper,…]`, or the block alone for a state with none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateText<'a> {
    /// The block id the state belongs to (`minecraft:oak_door`).
    pub block: &'a str,
    /// The state's properties, in the order the text lists them.
    pub properties: Vec<(&'a str, &'a str)>,
}

/// Split a state string into its block id and properties; `None` for text the game did not write.
#[must_use]
pub fn parse_state(text: &str) -> Option<StateText<'_>> {
    let text = text.trim();
    let (block, list) = match text.strip_suffix(']') {
        Some(body) => {
            let (block, list) = body.split_once('[')?;
            (block, Some(list))
        }
        None => (text, None),
    };
    if block.is_empty() || block.contains('[') {
        return None;
    }
    let mut properties = Vec::new();
    if let Some(list) = list {
        if list.is_empty() {
            return None;
        }
        for pair in list.split(',') {
            let (name, value) = pair.split_once('=')?;
            if name.is_empty() || value.is_empty() {
                return None;
            }
            properties.push((name, value));
        }
    }
    Some(StateText { block, properties })
}

/// `GadgetUtils.cleanBlockState`: the block's default state with every property upstream's
/// `DENY_PROPERTIES` does not name carried over from `source`, so a transient value (a crop's age, a
/// door's open, a stair's half, a log's waterlogged) is stored as a fresh block has it and the
/// orientation ones (facing, axis, hinge, powered, shape, rotation, …) survive.
///
/// `default` is `Block.defaultBlockState` and `definition` the block's property list with its value
/// counts; a property `definition` does not name is kept, so a host without metadata tables stores
/// the state as it was read instead of erasing its orientation. `None` when either text is not a
/// state or the two belong to different blocks.
#[must_use]
pub fn clean_block_state(
    source: &str,
    default: &str,
    definition: &[PropertyFacts],
) -> Option<String> {
    let source = parse_state(source)?;
    let default = parse_state(default)?;
    if source.block != default.block {
        return None;
    }
    let mut properties: Vec<(&str, &str)> = default.properties.clone();
    for (name, value) in &source.properties {
        let denied = definition
            .iter()
            .find(|property| property.name == *name)
            .is_some_and(|property| denied_property(name, property.values));
        if denied {
            continue;
        }
        if let Some(held) = properties.iter_mut().find(|(held, _)| held == name) {
            held.1 = value;
        }
    }
    properties.sort_unstable_by(|left, right| left.0.cmp(right.0));
    if properties.is_empty() {
        return Some(source.block.to_owned());
    }
    let list = properties
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join(",");
    Some(format!("{}[{list}]", source.block))
}

/// A wheel step on the gadget: upstream's slider moves one block per notch and
/// clamps to 1..=15. Positive `steps` (scroll up) increases the range.
#[must_use]
pub fn scroll_range(current: u32, steps: i32) -> u32 {
    (i64::from(current) + i64::from(steps)).clamp(1, i64::from(MAX_RANGE)) as u32
}

/// The horizontal direction a player faces, from their yaw
/// (`Direction.fromYRot`: 0° faces +Z, 90° faces −X).
#[must_use]
pub fn facing_from_yaw(yaw: f32) -> [i32; 3] {
    match (((yaw / 90.0) + 0.5).floor() as i64).rem_euclid(4) {
        0 => [0, 0, 1],
        1 => [-1, 0, 0],
        2 => [0, 0, -1],
        _ => [1, 0, 0],
    }
}

/// The direction the row grows, exactly as `HorizontalRow.collectWorld`
/// computes it: a horizontal face uses the direction opposite the clicked
/// face (away from the player); a top or bottom face uses the player's facing.
#[must_use]
pub fn row_side(face: [i32; 3], facing: [i32; 3]) -> [i32; 3] {
    if face[1] != 0 {
        [facing[0], 0, facing[2]]
    } else {
        [-face[0], 0, -face[2]]
    }
}

/// The building gadget's modes, as `GadgetModes.setupDefaultModes` registers them
/// for `GadgetTarget.BUILDING`, in its order. The default is `build_to_me`
/// (`GadgetNBT.getMode`, which searches for that id first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Fill between the clicked block and the player (`BuildToMe`).
    BuildToMe,
    /// A wall across the clicked face's perpendicular horizontal axis (`VerticalWall`).
    VerticalWall,
    /// A column along the clicked face, or up and down on a side face (`VerticalColumn`).
    VerticalColumn,
    /// The clicked block's neighbours on the same surface plane (`Surface`).
    Surface,
    /// A wall one block wide running along the face ('HorizontalWall').
    HorizontalWall,
    /// A staircase (`Stairs`).
    Stairs,
    /// A row away from the player (`HorizontalRow`), the 0.1.0 slice.
    HorizontalRow,
    /// A lattice on the clicked block's plane (`Grid`).
    Grid,
}

/// The mode a fresh gadget uses, upstream's `build_to_me`.
pub const DEFAULT_MODE: Mode = Mode::BuildToMe;

impl Mode {
    /// Every mode the building gadget registers, in upstream's registration order.
    pub const ALL: [Mode; 8] = [
        Mode::BuildToMe,
        Mode::VerticalWall,
        Mode::VerticalColumn,
        Mode::Surface,
        Mode::HorizontalWall,
        Mode::Stairs,
        Mode::HorizontalRow,
        Mode::Grid,
    ];

    /// The mode's id path, upstream's `ResourceLocation` path (`build_to_me`).
    #[must_use]
    pub fn path(self) -> &'static str {
        match self {
            Mode::BuildToMe => "build_to_me",
            Mode::VerticalWall => "vertical_wall",
            Mode::VerticalColumn => "vertical_column",
            Mode::Surface => "surface",
            Mode::HorizontalWall => "horizontal_wall",
            Mode::Stairs => "stairs",
            Mode::HorizontalRow => "horizontal_row",
            Mode::Grid => "grid",
        }
    }

    /// The full id upstream stores in `GADGET_MODE` (`buildinggadgets2:build_to_me`).
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Mode::BuildToMe => "buildinggadgets2:build_to_me",
            Mode::VerticalWall => "buildinggadgets2:vertical_wall",
            Mode::VerticalColumn => "buildinggadgets2:vertical_column",
            Mode::Surface => "buildinggadgets2:surface",
            Mode::HorizontalWall => "buildinggadgets2:horizontal_wall",
            Mode::Stairs => "buildinggadgets2:stairs",
            Mode::HorizontalRow => "buildinggadgets2:horizontal_row",
            Mode::Grid => "buildinggadgets2:grid",
        }
    }

    /// The mode an id names: the full id or the bare path, as the command and a
    /// component written by an older package may carry it.
    #[must_use]
    pub fn from_id(text: &str) -> Option<Self> {
        let text = text.trim();
        let path = text.strip_prefix("buildinggadgets2:").unwrap_or(text);
        Mode::ALL.into_iter().find(|mode| mode.path() == path)
    }
}

/// What the planner reads from the plane of play: where the player's feet and eyes
/// are, which `BuildToMe` and `Stairs` measure against.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerView {
    /// `player.blockPosition()`.
    pub block: [i32; 3],
    /// `player.getY()`: the feet's height.
    pub y: f64,
    /// `player.getEyeY()`: the feet plus the eye height.
    pub eye_y: f64,
}

/// A gadget stack's energy as one click reads it: the stored FE, the buffer's capacity and
/// whether the player is creative (creative pays no energy, as it pays no items).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnergyView {
    /// The FE the stack's buffer holds.
    pub stored: u32,
    /// The buffer's capacity ([`MAX_ENERGY`] for the building gadget).
    pub capacity: u32,
    /// The FE one cell costs for this gadget ([`EnergySpec::per_cell`]).
    pub per_cell: u32,
    /// Whether the player is in creative mode.
    pub creative: bool,
}

impl EnergyView {
    /// The building gadget's buffer with `stored` FE (clamped to [`MAX_ENERGY`]) for a
    /// `creative` player.
    #[must_use]
    pub fn new(stored: u32, creative: bool) -> Self {
        Self::for_spec(EnergySpec::BUILDING, stored, creative)
    }

    /// `spec`'s buffer holding `stored` FE (clamped to its capacity) for a `creative` player.
    #[must_use]
    pub fn for_spec(spec: EnergySpec, stored: u32, creative: bool) -> Self {
        Self {
            stored: spec.clamp(stored),
            capacity: spec.capacity,
            per_cell: spec.per_cell,
            creative,
        }
    }

    /// How many of `planned` cells the buffer pays for: every one in creative, else
    /// `stored / per_cell`, never above the plan (upstream's per-block
    /// `hasEnoughEnergy` check).
    #[must_use]
    pub fn affordable(self, planned: usize) -> usize {
        if self.creative {
            return planned;
        }
        planned.min((self.stored / self.per_cell.max(1)) as usize)
    }

    /// Whether the buffer cannot pay for the whole plan; the reply then names
    /// [`NOT_ENOUGH_ENERGY`].
    #[must_use]
    pub fn short(self, planned: usize) -> bool {
        self.affordable(planned) < planned
    }

    /// The buffer after paying for `cells`: saturating, it never goes below zero.
    #[must_use]
    pub fn after(self, cells: usize) -> u32 {
        self.stored.saturating_sub(self.cost(cells))
    }

    /// The FE `cells` cost at this gadget's `baseCost`.
    #[must_use]
    pub fn cost(self, cells: usize) -> u32 {
        self.per_cell
            .saturating_mul(u32::try_from(cells).unwrap_or(u32::MAX))
    }
}

/// One gadget operation as its FE buffer allows it: the cells the buffer pays for (a prefix
/// of the plan, which is what the held gadgets store) and the buffer as the click read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnergyCap {
    /// The cells the buffer pays for, never more than `planned`.
    pub allowed: usize,
    /// The cells the operation planned before the cap.
    pub planned: usize,
    /// The buffer as the click read it.
    pub energy: EnergyView,
}

impl EnergyCap {
    /// The plan of `planned` cells under `energy`.
    #[must_use]
    pub fn new(planned: usize, energy: EnergyView) -> Self {
        Self {
            allowed: energy.affordable(planned),
            planned,
            energy,
        }
    }

    /// Whether the buffer could not pay for the whole plan; the reply names
    /// [`NOT_ENOUGH_ENERGY`].
    #[must_use]
    pub fn short(self) -> bool {
        self.allowed < self.planned
    }

    /// The clause a short cap adds inside the reply's hold parentheses, or nothing.
    #[must_use]
    pub fn shortfall(self) -> &'static str {
        if self.short() {
            ", not enough energy"
        } else {
            ""
        }
    }
}

/// The FE a plan of `cells` costs at upstream's `baseCost` (the building gadget's).
#[must_use]
pub fn energy_cost(cells: usize) -> u32 {
    EnergySpec::BUILDING.cost(cells)
}

/// Clamp a requested buffer value to the building gadget's capacity, as `receiveEnergy`
/// never overfills.
#[must_use]
pub fn clamp_energy(value: u32) -> u32 {
    EnergySpec::BUILDING.clamp(value)
}

/// The 1000-power suffixes `tidy_value` picks from, in order: `k` is the first.
const TIDY_SUFFIXES: [&str; 4] = ["k", "M", "G", "T"];

/// Upstream's `MagicHelpers.tidyValue`: a value below 1000 as Java's
/// `String.valueOf(float)` prints it (`100.0`), otherwise one decimal at the largest
/// 1000-power suffix (`k`, `M`, `G`, ...), rounded half-up as `%.1f` does.
#[must_use]
pub fn tidy_value(value: u32) -> String {
    if value < 1_000 {
        // Java prints a float with its decimal point even when it is whole.
        return format!("{:.1}", value as f32);
    }
    // Upstream's group is `(int) (Math.log(value) / Math.log(1000))`: computed in
    // floating point, so 999_999 is still the `k` group and prints as `1000.0k`.
    let group = ((f64::from(value).log10() / 3.0).floor() as usize).clamp(1, TIDY_SUFFIXES.len());
    let scaled = f64::from(value) / 1000f64.powi(i32::try_from(group).unwrap_or(1));
    // Java's `%.1f` rounds half-up (HALF_UP), where Rust's `{:.1}` rounds half to even.
    let tenths = (scaled * 10.0 + 0.5).floor() as u64;
    let suffix = TIDY_SUFFIXES[group - 1];
    format!("{}.{}{suffix}", tenths / 10, tenths % 10)
}

/// Java's `String.format("%,d", value)`: the decimal digits grouped in threes
/// (`500,000`), the tooltip's exact form while shift is held.
#[must_use]
pub fn grouped_value(value: u32) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.char_indices() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// Whether a tooltip shows its detailed form: upstream's `Screen.hasShiftDown()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Details {
    /// Shift is up: the hint line is added and the values are shortened.
    Hidden,
    /// Shift is held: no hint line, the exact values.
    Shown,
}

/// One line of a gadget's tooltip, in the order upstream appends them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipLine {
    /// `buildinggadgets2.tooltips.holdshift`: "Hold Shift for details".
    Hint,
    /// `buildinggadgets2.tooltips.energy`: "Energy: %d/%d".
    Energy,
}

/// `buildinggadgets2.tooltips.holdshift`'s default text, the hint line.
pub const HOLD_SHIFT: &str = "Hold Shift for details";

/// The energy line upstream's `BaseGadget.appendHoverText` adds: the stored and
/// maximum FE, shortened by [`tidy_value`] unless the details are shown, and grouped
/// by [`grouped_value`] when they are.
///
/// Upstream's `buildinggadgets2.tooltips.energy` is `Energy: %d/%d` and is handed two
/// **strings** (`tidyValue` returns one), which Java's `Formatter` rejects
/// (`d != java.lang.String`): an upstream defect. The port renders the line the
/// author intended instead of reproducing the crash.
#[must_use]
pub fn energy_tooltip(stored: u32, capacity: u32, details: Details) -> String {
    match details {
        Details::Hidden => format!("Energy: {}/{}", tidy_value(stored), tidy_value(capacity)),
        Details::Shown => {
            format!(
                "Energy: {}/{}",
                grouped_value(stored),
                grouped_value(capacity)
            )
        }
    }
}

/// The lines a gadget's tooltip adds, in upstream's order: the shift hint while the
/// details are hidden, then the energy line.
#[must_use]
pub fn gadget_tooltip(stored: u32, capacity: u32, details: Details) -> Vec<(TooltipLine, String)> {
    let mut lines = Vec::with_capacity(2);
    if details == Details::Hidden {
        lines.push((TooltipLine::Hint, HOLD_SHIFT.to_owned()));
    }
    lines.push((
        TooltipLine::Energy,
        energy_tooltip(stored, capacity, details),
    ));
    lines
}

/// What the planner reads from the world.
pub trait World {
    /// Whether a block may be placed at `pos`: replaceable, inside the build
    /// height, able to survive there and not blocked by protection. The glue
    /// decides.
    fn can_place(&mut self, pos: [i32; 3]) -> bool;

    /// Whether two cells hold the same block state, which `Surface` asks about the
    /// block behind a candidate and the clicked block.
    fn same_state(&mut self, a: [i32; 3], b: [i32; 3]) -> bool;
}

/// The cell `n` steps from `from` along `dir`.
const fn offset(from: [i32; 3], dir: [i32; 3], n: i32) -> [i32; 3] {
    [
        from[0] + dir[0] * n,
        from[1] + dir[1] * n,
        from[2] + dir[2] * n,
    ]
}

/// The axis a direction runs along: 0 for x, 1 for y, 2 for z.
const fn axis(dir: [i32; 3]) -> usize {
    if dir[0] != 0 {
        0
    } else if dir[1] != 0 {
        1
    } else {
        2
    }
}

/// `MagicHelpers.invertOnFace`: a value negated on the north, down and west faces.
const fn invert_on_face(face: [i32; 3], value: i32) -> i32 {
    if face[0] < 0 || face[1] < 0 || face[2] < 0 {
        -value
    } else {
        value
    }
}

/// `Stairs.collectWorld`'s own sign: `-1` on the east and south faces, `+1`
/// elsewhere. It is the opposite of [`invert_on_face`], which is why the two
/// modes shift in opposite directions from the same click.
const fn stairs_sign(dir: [i32; 3]) -> i32 {
    if dir[0] > 0 || dir[2] > 0 { -1 } else { 1 }
}

/// Keep a candidate only where the world allows it.
fn push(world: &mut impl World, cells: &mut Vec<[i32; 3]>, pos: [i32; 3]) {
    if world.can_place(pos) {
        cells.push(pos);
    }
}

/// One click's inputs: what was clicked, from where, with which settings.
#[derive(Clone, Copy, Debug)]
pub struct BuildRequest {
    /// The block that was right-clicked.
    pub clicked: [i32; 3],
    /// Its clicked face normal.
    pub face: [i32; 3],
    /// The player's horizontal facing.
    pub facing: [i32; 3],
    /// The player's feet and eyes.
    pub player: PlayerView,
    /// Upstream's `PLACE_ON_TOP` toggle.
    pub place_on_top: bool,
    /// The tool range, 1 to [`MAX_RANGE`].
    pub range: u32,
}

/// The cells one use of the gadget places, in placement order. `mode` picks the
/// shape; invalid cells are skipped, not stopped at, as upstream does.
#[must_use]
pub fn plan(world: &mut impl World, mode: Mode, request: &BuildRequest) -> Vec<[i32; 3]> {
    if request.range == 0 {
        return Vec::new();
    }
    let mut cells = Vec::new();
    match mode {
        Mode::BuildToMe => build_to_me(world, &mut cells, request),
        Mode::VerticalWall => vertical_wall(world, &mut cells, request),
        Mode::VerticalColumn => vertical_column(world, &mut cells, request),
        Mode::Surface => surface(world, &mut cells, request),
        Mode::HorizontalWall => horizontal_wall(world, &mut cells, request),
        Mode::Stairs => stairs(world, &mut cells, request),
        Mode::HorizontalRow => horizontal_row(world, &mut cells, request),
        Mode::Grid => grid(world, &mut cells, request),
    }
    cells
}

/// `BaseMode.collect`: with a saved anchor list the plan is exactly those cells - the
/// world is not scanned - and the mode's own world plan otherwise. Upstream returns the
/// saved positions with the currently selected state; a plan is positions here.
#[must_use]
pub fn plan_anchored(
    world: &mut impl World,
    mode: Mode,
    request: &BuildRequest,
    saved: Option<&[[i32; 3]]>,
) -> Vec<[i32; 3]> {
    match saved {
        Some(cells) if !cells.is_empty() => cells.to_vec(),
        _ => plan(world, mode, request),
    }
}

/// The symbol a held placement is `blocked(...)` by, and the token its reply names.
pub const NO_CANCELLABLE_PLACEMENT: &str = "no-cancellable-placement";

/// Why a generated placement is held at this pin, or `None` once the SDK can write a cell
/// as the acting player and let a protection mod cancel that one position.
///
/// Measured against `ports/_shared/sdk/0a875da` (2026-11-23), and recorded in
/// `notes.md` under `## Review repair`:
///
/// - `LevelRef::set_block` is actor-free: it checks residency and height only.
/// - `PlayerRef::place_block` runs in the player's turn but its contract says *"Nothing else
///   of vanilla's `BlockItem.place` or `useOn` runs: no check that the block may be placed
///   there (survival, entity obstruction, build permission, spawn protection)"*, so a
///   protection mod's `entity_place` never hears it.
/// - `PlayerRef::perform_action` (and `perform_action_scoped`) is the one call that runs
///   "reach, protection and the border" and the pre-hooks, but it is a **fake player's**
///   action: `ActionRefused::NotFake` is "the handle is a real player's".
///
/// So a gadget held by a real player cannot ask a protection mod per cell, and writing
/// anyway would place blocks through a claim. The build is held until one of those changes.
#[must_use]
pub const fn placement_hold() -> Option<&'static str> {
    Some(NO_CANCELLABLE_PLACEMENT)
}

/// What one build click does: write cells, or place nothing because the pin has no
/// cancellable placement path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attempt {
    /// The cells to write, in placement order.
    Cells(Vec<[i32; 3]>),
    /// Place nothing. `allowed` cells passed the player's own gate and the buffer, which
    /// keeps the gate observable in game while the modes are held.
    Held {
        /// How many cells the gate and the buffer would have allowed.
        allowed: usize,
        /// How many the mode planned, before the buffer's cap.
        planned: usize,
        /// The buffer as the click read it.
        energy: EnergyView,
    },
}

/// One build click, gated by [`placement_hold`]: the cells to write, or a held click.
///
/// The plan still runs while held: it reads the world and asks [`World::can_place`], so a
/// held click reports the cells it would have built (and the border and protection gate it
/// applies) instead of hiding them. `energy` caps them: a cell the buffer cannot pay for is
/// not built, as upstream stops when the gadget runs out of FE.
#[must_use]
pub fn build(
    world: &mut impl World,
    mode: Mode,
    request: &BuildRequest,
    energy: EnergyView,
) -> Attempt {
    finish(plan(world, mode, request), energy)
}

/// [`build`] with the anchor's saved list: `BaseMode.collect` may return the saved cells
/// instead of a world plan, and the rest of the click (the buffer cap and the hold) is
/// the same.
#[must_use]
pub fn build_from(
    world: &mut impl World,
    mode: Mode,
    request: &BuildRequest,
    saved: Option<&[[i32; 3]]>,
    energy: EnergyView,
) -> Attempt {
    finish(plan_anchored(world, mode, request, saved), energy)
}

/// What a planned cell list becomes: the buffer cap and the placement hold.
fn finish(cells: Vec<[i32; 3]>, energy: EnergyView) -> Attempt {
    let planned = cells.len();
    let allowed = energy.affordable(planned);
    match placement_hold() {
        Some(_) => Attempt::Held {
            allowed,
            planned,
            energy,
        },
        None => Attempt::Cells(cells.into_iter().take(allowed).collect()),
    }
}

/// The action-bar reply to a held build click: the symbols it is blocked by and the honest
/// count of what the gate would have allowed, so nothing is silently written. `planned` is the
/// click's whole plan, which decides whether the buffer's shortfall is named.
#[must_use]
pub fn held_reply(allowed: usize, planned: usize, energy: EnergyView) -> String {
    let cells = if allowed == 1 { "cell" } else { "cells" };
    let short = if energy.short(planned) {
        format!(", {NOT_ENOUGH_ENERGY}")
    } else {
        String::new()
    };
    format!(
        "Building Gadget: held (blocked: {NO_CANCELLABLE_PLACEMENT}{short}) - {allowed} {cells} would be allowed, 0 placed, 0 spent, energy {}/{}",
        energy.stored, energy.capacity
    )
}

/// The ghost cube's `0xAARRGGBB` tint, upstream's green build preview.
pub const PREVIEW_TINT: u32 = 0xFF00_FF00;

/// The client's crosshair reach for the held-cell preview (vanilla's 5 blocks).
pub const PREVIEW_REACH: f64 = 5.0;

/// One translucent ghost cube the client draws at a planned destination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ghost {
    /// The block position the ghost occupies.
    pub cell: [i32; 3],
    /// The `0xAARRGGBB` tint applied to the model's tinted faces.
    pub tint: u32,
}

/// The client-side held-cell preview: the cells a click would build under `mode`, `request`,
/// `saved` and `energy`, as tinted ghosts. It uses the same world plan and buffer cap as the
/// server's held click, so the preview never shows a cell the server would refuse to count.
#[must_use]
pub fn preview_cells(
    world: &mut impl World,
    mode: Mode,
    request: &BuildRequest,
    saved: Option<&[[i32; 3]]>,
    energy: EnergyView,
) -> Vec<Ghost> {
    let cells = plan_anchored(world, mode, request, saved);
    let allowed = energy.affordable(cells.len());
    cells
        .into_iter()
        .take(allowed)
        .map(|cell| Ghost {
            cell,
            tint: PREVIEW_TINT,
        })
        .collect()
}

/// `BuildToMe.collectWorld`: every cell between the clicked block and the player
/// along the clicked face's axis, the clicked block and the player's own cell
/// excluded.
fn build_to_me(world: &mut impl World, cells: &mut Vec<[i32; 3]>, request: &BuildRequest) {
    let axis = axis(request.face);
    let start = request.clicked[axis];
    let height = if request.place_on_top {
        request.player.eye_y
    } else {
        f64::from(request.player.block[1])
    };
    let player_coord = if axis == 1 {
        height as i32
    } else {
        request.player.block[axis]
    };
    let difference = (i64::from(start) - i64::from(player_coord)).abs().min(32) as i32;
    for i in 1..difference {
        push(world, cells, offset(request.clicked, request.face, i));
    }
}

/// `VerticalWall.collectWorld`: a wall spanning the face's perpendicular
/// horizontal axis and the vertical range, centred on the clicked block.
fn vertical_wall(world: &mut impl World, cells: &mut Vec<[i32; 3]>, request: &BuildRequest) {
    let clicked = request.clicked;
    let face = request.face;
    let size = (request.range / 2) as i32;
    let side = if face[1] != 0 {
        axis(request.facing)
    } else {
        axis(face)
    };
    let (start_y, end_y) = if face[1] != 0 {
        let direction = if face[1] < 0 { -1 } else { 1 };
        (
            clicked[1] + 1,
            clicked[1] + (request.range as i32 - 1) * direction + 1,
        )
    } else {
        (clicked[1] - size, clicked[1] + size)
    };
    let (start_x, end_x) = if side == 2 {
        (clicked[0] - size, clicked[0] + size)
    } else {
        (clicked[0], clicked[0])
    };
    let (start_z, end_z) = if side == 0 {
        (clicked[2] - size, clicked[2] + size)
    } else {
        (clicked[2], clicked[2])
    };
    for x in start_x..=end_x {
        for y in start_y..=end_y {
            for z in start_z..=end_z {
                push(world, cells, [x, y, z]);
            }
        }
    }
}

/// `VerticalColumn.collectWorld`: along the clicked face on a top or bottom face,
/// and up and down around the clicked block on a side face (the clicked cell
/// included, so a solid one is skipped by the planner's validity test).
fn vertical_column(world: &mut impl World, cells: &mut Vec<[i32; 3]>, request: &BuildRequest) {
    let clicked = request.clicked;
    if request.face[1] != 0 {
        for i in 1..=request.range as i32 {
            push(world, cells, offset(clicked, request.face, i));
        }
    } else {
        let half = (request.range / 2) as i32;
        for i in -half..=half {
            push(world, cells, offset(clicked, [0, 1, 0], i));
        }
    }
}

/// `Surface.collectWorld`: the square in the plane one block past the clicked
/// face, kept where the block behind each cell is the clicked block's state.
fn surface(world: &mut impl World, cells: &mut Vec<[i32; 3]>, request: &BuildRequest) {
    let face = request.face;
    let clicked = request.clicked;
    let bound = (request.range / 2) as i32;
    let start = offset(clicked, face, 1);
    let behind = [-face[0], -face[1], -face[2]];
    let (xs, ys, zs) = match axis(face) {
        1 => (
            start[0] - bound..=start[0] + bound,
            start[1]..=start[1],
            start[2] - bound..=start[2] + bound,
        ),
        2 => (
            start[0] - bound..=start[0] + bound,
            start[1] - bound..=start[1] + bound,
            start[2]..=start[2],
        ),
        _ => (
            start[0]..=start[0],
            start[1] - bound..=start[1] + bound,
            start[2] - bound..=start[2] + bound,
        ),
    };
    for x in xs {
        for y in ys.clone() {
            for z in zs.clone() {
                let pos = [x, y, z];
                if world.can_place(pos) && world.same_state(offset(pos, behind, 1), clicked) {
                    cells.push(pos);
                }
            }
        }
    }
}

/// `HorizontalWall.collectWorld`: a square on a top or bottom face, and on a side
/// face a wall along the face with half the range to each side. Upstream gates a
/// side-face column on its centre cell, so a blocked centre skips the whole column.
fn horizontal_wall(world: &mut impl World, cells: &mut Vec<[i32; 3]>, request: &BuildRequest) {
    let clicked = request.clicked;
    let face = request.face;
    let half = (request.range / 2) as i32;
    if face[1] != 0 {
        let y = clicked[1] + i32::from(request.place_on_top);
        for i in -half..=half {
            for j in -half..=half {
                push(world, cells, [clicked[0] - i, y, clicked[2] + j]);
            }
        }
        return;
    }
    let along_x = axis(face) == 0;
    for i in 1..=request.range as i32 {
        let value = invert_on_face(face, i);
        let centre = if along_x {
            [clicked[0] + value, clicked[1], clicked[2]]
        } else {
            [clicked[0], clicked[1], clicked[2] + value]
        };
        if !world.can_place(centre) {
            continue;
        }
        for j in -half..=half {
            let pos = if along_x {
                [clicked[0] + value, clicked[1], clicked[2] + j]
            } else {
                [clicked[0] + j, clicked[1], clicked[2] + value]
            };
            push(world, cells, pos);
        }
    }
}

/// `Stairs.collectWorld`: a staircase stepping away from the clicked face (or the
/// player's facing on a top or bottom face), climbing when the clicked block is
/// below the player and descending when it is above.
fn stairs(world: &mut impl World, cells: &mut Vec<[i32; 3]>, request: &BuildRequest) {
    let clicked = request.clicked;
    let face = request.face;
    let player = &request.player;
    let side = if face[1] != 0 {
        [-request.facing[0], 0, -request.facing[2]]
    } else {
        face
    };
    let on_top = i32::from(request.place_on_top);
    for i in 0..request.range as i32 {
        if face[1] == 0 && f64::from(clicked[1]) < player.y {
            let shift = (i + 1) * invert_on_face(face, 1);
            let pos = [
                clicked[0] + if face[0] != 0 { shift } else { 0 },
                clicked[1] + if request.place_on_top { -i } else { -(i + 1) },
                clicked[2] + if face[2] != 0 { shift } else { 0 },
            ];
            push(world, cells, pos);
            continue;
        }
        let mut shift = i * stairs_sign(side);
        if f64::from(clicked[1]) < player.y - 2.0 {
            shift = -shift;
        }
        let climb = if f64::from(clicked[1]) > player.y + 1.0 {
            -i
        } else {
            i
        };
        let pos = [
            clicked[0] + if side[0] != 0 { shift } else { 0 },
            clicked[1] + climb + on_top,
            clicked[2] + if side[2] != 0 { shift } else { 0 },
        ];
        push(world, cells, pos);
    }
}

/// `HorizontalRow.collectWorld`: a row starting at the clicked block (or above it
/// with `place_on_top`), running away from the player along the clicked face.
fn horizontal_row(world: &mut impl World, cells: &mut Vec<[i32; 3]>, request: &BuildRequest) {
    let side = row_side(request.face, request.facing);
    if side == [0, 0, 0] {
        return;
    }
    let start = if request.place_on_top {
        [
            request.clicked[0],
            request.clicked[1] + 1,
            request.clicked[2],
        ]
    } else {
        request.clicked
    };
    for step in 0..request.range as i32 {
        push(world, cells, offset(start, side, step));
    }
}

/// `Grid.collectWorld`: a lattice on the clicked block's horizontal plane, its
/// spacing from the range (two blocks plus one per two of range past the first).
fn grid(world: &mut impl World, cells: &mut Vec<[i32; 3]>, request: &BuildRequest) {
    let range = request.range as i32 + 1;
    let step = ((range - 2) % 6) + 2;
    let bound = range * 7 / 5;
    let start = if request.place_on_top {
        [
            request.clicked[0],
            request.clicked[1] + 1,
            request.clicked[2],
        ]
    } else {
        request.clicked
    };
    for x in -bound..=bound {
        for z in -bound..=bound {
            if x % step != 0 || z % step != 0 {
                continue;
            }
            push(world, cells, [start[0] + x, start[1], start[2] + z]);
        }
    }
}

/// A parsed `/buildinggadgets2` command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GadgetCommand {
    /// `/buildinggadgets2`, `range` or `mode` alone: report the settings.
    Status,
    /// `/buildinggadgets2 range <n>`: set the range.
    SetRange(u32),
    /// `/buildinggadgets2 mode <name>`: select the mode.
    SetMode(Mode),
    /// `/buildinggadgets2 placeontop <on|off>`: the `PLACE_ON_TOP` setting.
    SetPlaceOnTop(bool),
    /// `/buildinggadgets2 fuzzy <on|off>`: the exchange's `FUZZY` setting (the command
    /// stands in for the settings screen the pin does not port).
    SetFuzzy(bool),
    /// `/buildinggadgets2 affecttiles <on|off>`: the exchange's `AFFECT_TILES` setting.
    SetAffectTiles(bool),
    /// `/buildinggadgets2 connectedarea <on|off>`: the exchange's `CONNECTED_AREA`
    /// setting (`BaseMode.removeUnConnected`).
    SetConnectedArea(bool),
    /// `/buildinggadgets2 anchor save`: save the anchor at the crosshair (the command
    /// stand-in for upstream's anchor keybind, `PacketAnchor`).
    AnchorSave,
    /// `/buildinggadgets2 anchor clear`: drop the saved anchor (`GadgetNBT.clearAnchorPos`).
    AnchorClear,
    /// `/buildinggadgets2 energy <n>`: set the held gadget's FE buffer (the glue clamps it to
    /// that gadget's own capacity).
    SetEnergy(u32),
    /// `/buildinggadgets2 template …`: the Template Manager's save/load/list,
    /// the command stand-in for its blocked GUI.
    Template(TemplateCommand),
    /// `/buildinggadgets2 redprint …`: the world's named redprints.
    Redprint(RedprintCommand),
    /// A command in this namespace that the slice does not implement.
    Invalid,
}

/// Parse the words after `template`: `save <name>`, `load <name>` or `list`.
fn parse_template(verb: &str, words: &mut std::str::SplitWhitespace<'_>) -> GadgetCommand {
    match verb {
        "list" => match words.next() {
            None => GadgetCommand::Template(TemplateCommand::List),
            Some(_) => GadgetCommand::Invalid,
        },
        "save" | "load" => match words.next() {
            Some(name) if valid_template_name(name) && words.next().is_none() => {
                let name = name.to_owned();
                GadgetCommand::Template(if verb == "save" {
                    TemplateCommand::Save(name)
                } else {
                    TemplateCommand::Load(name)
                })
            }
            _ => GadgetCommand::Invalid,
        },
        _ => GadgetCommand::Invalid,
    }
}

/// Parse the words after `redprint`: `list`, `remove <name>` or
/// `give <name> <target>` (upstream's `RedprintCommand`; the target is the
/// player argument the dispatcher resolved, carried as its name).
fn parse_redprint(verb: &str, words: &mut std::str::SplitWhitespace<'_>) -> GadgetCommand {
    match verb {
        "list" => match words.next() {
            None => GadgetCommand::Redprint(RedprintCommand::List),
            Some(_) => GadgetCommand::Invalid,
        },
        "remove" => match words.next() {
            Some(name) if valid_template_name(name) && words.next().is_none() => {
                GadgetCommand::Redprint(RedprintCommand::Remove(name.to_owned()))
            }
            _ => GadgetCommand::Invalid,
        },
        "give" => match (words.next(), words.next(), words.next()) {
            (Some(name), Some(target), None) if valid_template_name(name) && !target.is_empty() => {
                GadgetCommand::Redprint(RedprintCommand::Give {
                    name: name.to_owned(),
                    target: target.to_owned(),
                })
            }
            _ => GadgetCommand::Invalid,
        },
        _ => GadgetCommand::Invalid,
    }
}

/// Parse a command line without its leading slash. `None` when the line is
/// not ours; `Some(GadgetCommand::Invalid)` when it is ours but malformed.
#[must_use]
pub fn parse_command(line: &str) -> Option<GadgetCommand> {
    let line = line.trim().trim_start_matches('/');
    let mut words = line.split_whitespace();
    if words.next()? != "buildinggadgets2" {
        return None;
    }
    let Some(verb) = words.next() else {
        return Some(GadgetCommand::Status);
    };
    let Some(value) = words.next() else {
        return match verb {
            "range" | "mode" | "placeontop" | "energy" | "fuzzy" | "affecttiles"
            | "connectedarea" => Some(GadgetCommand::Status),
            _ => Some(GadgetCommand::Invalid),
        };
    };
    if verb == "template" {
        return Some(parse_template(value, &mut words));
    }
    if verb == "redprint" {
        return Some(parse_redprint(value, &mut words));
    }
    if words.next().is_some() {
        return Some(GadgetCommand::Invalid);
    }
    match verb {
        "range" => match value.parse::<u32>() {
            Ok(range) if (1..=MAX_RANGE).contains(&range) => Some(GadgetCommand::SetRange(range)),
            _ => Some(GadgetCommand::Invalid),
        },
        "mode" => Mode::from_id(value).map_or(Some(GadgetCommand::Invalid), |mode| {
            Some(GadgetCommand::SetMode(mode))
        }),
        "placeontop" => match value {
            "on" | "true" => Some(GadgetCommand::SetPlaceOnTop(true)),
            "off" | "false" => Some(GadgetCommand::SetPlaceOnTop(false)),
            _ => Some(GadgetCommand::Invalid),
        },
        // Upstream's toggle names are `fuzzy` and `affect_tiles`; the second is also
        // accepted without its underscore, the spelling the command is dispatched as.
        "fuzzy" => match value {
            "on" | "true" => Some(GadgetCommand::SetFuzzy(true)),
            "off" | "false" => Some(GadgetCommand::SetFuzzy(false)),
            _ => Some(GadgetCommand::Invalid),
        },
        "affecttiles" | "affect_tiles" => match value {
            "on" | "true" => Some(GadgetCommand::SetAffectTiles(true)),
            "off" | "false" => Some(GadgetCommand::SetAffectTiles(false)),
            _ => Some(GadgetCommand::Invalid),
        },
        // Upstream's own spelling of the setting is `connected_area`.
        "connectedarea" | "connected_area" => match value {
            "on" | "true" => Some(GadgetCommand::SetConnectedArea(true)),
            "off" | "false" => Some(GadgetCommand::SetConnectedArea(false)),
            _ => Some(GadgetCommand::Invalid),
        },
        // The anchor keybind's stand-in: upstream toggles on one key, the command names
        // each direction so a script reads what it did.
        "anchor" => match value {
            "save" => Some(GadgetCommand::AnchorSave),
            "clear" => Some(GadgetCommand::AnchorClear),
            _ => Some(GadgetCommand::Invalid),
        },
        "energy" => match value.parse::<u32>() {
            Ok(energy) => Some(GadgetCommand::SetEnergy(energy)),
            Err(_) => Some(GadgetCommand::Invalid),
        },
        _ => Some(GadgetCommand::Invalid),
    }
}

/// The action-bar reply to a status request. `selected` is the state string the gadget's component
/// holds (`minecraft:stone`, or `minecraft:oak_door[facing=east,…]` once cleaned), so the readout
/// shows exactly what a build would place. While [`placement_hold`] names a symbol it also says the
/// build is held, so a player learns why a click does nothing before trying it. `energy`, when the
/// held gadget has a buffer (the building gadget), names its stored FE over the capacity.
#[must_use]
pub fn status_reply(
    mode: Mode,
    range: u32,
    selected: Option<&str>,
    place_on_top: bool,
    energy: Option<EnergyView>,
) -> String {
    let selected = selected.unwrap_or("none");
    let on_top = if place_on_top { "on" } else { "off" };
    let energy = match energy {
        Some(energy) => format!(", energy {}/{}", energy.stored, energy.capacity),
        None => String::new(),
    };
    let held = match placement_hold() {
        Some(symbol) => format!(", placement held (blocked: {symbol})"),
        None => String::new(),
    };
    format!(
        "Building Gadget: mode {}, range {range}, block {selected}, place-on-top {on_top}{energy}{held}",
        mode.path()
    )
}

/// The action-bar reply after a range change.
#[must_use]
pub fn set_range_reply(range: u32) -> String {
    format!("Building Gadget range set to {range}")
}

/// The action-bar reply after a buffer change: the gadget it was made on and the value the
/// stack now holds.
#[must_use]
pub fn set_energy_reply(name: &str, energy: EnergyView) -> String {
    let stored = energy.stored;
    let capacity = energy.capacity;
    format!("{name} energy set to {stored}/{capacity}")
}

/// The action-bar reply after a mode change.
#[must_use]
pub fn set_mode_reply(mode: Mode) -> String {
    format!("Building Gadget mode set to {}", mode.path())
}

/// The action-bar reply after the place-on-top setting changes.
#[must_use]
pub fn set_place_on_top_reply(enabled: bool) -> String {
    format!(
        "Building Gadget place-on-top {}",
        if enabled { "on" } else { "off" }
    )
}

/// The action-bar reply after the exchange's fuzzy setting changes.
#[must_use]
pub fn set_fuzzy_reply(enabled: bool) -> String {
    format!("Gadget fuzzy {}", if enabled { "on" } else { "off" })
}

/// The action-bar reply after the exchange's affect-tiles setting changes.
#[must_use]
pub fn set_affect_tiles_reply(enabled: bool) -> String {
    format!("Gadget affect-tiles {}", if enabled { "on" } else { "off" })
}

/// The action-bar reply after the exchange's connected-area setting changes.
#[must_use]
pub fn set_connected_area_reply(enabled: bool) -> String {
    format!(
        "Gadget connected-area {}",
        if enabled { "on" } else { "off" }
    )
}

// --- The Template Manager (the machines slice) ---

/// The Template Manager block: upstream's `TemplateManager`, an `EntityBlock` with a
/// horizontal `facing`, a two-slot inventory and its own menu.
pub const TEMPLATE_MANAGER: &str = "buildinggadgets2:template_manager";

/// The Template item (`TemplateItem`): a saved structure under a name.
pub const TEMPLATE_ITEM: &str = "buildinggadgets2:template";

/// The Redprint item (`Redprint`): a template meant to travel to another player.
pub const REDPRINT_ITEM: &str = "buildinggadgets2:redprint";

/// The menu the manager opens (`TemplateManagerContainer`).
pub const TEMPLATE_MENU: &str = "buildinggadgets2:template_manager";

/// The manager's two inventory slots (`TemplateManagerContainer.SLOTS`).
pub const TEMPLATE_SLOTS: usize = 2;

/// Slot 0 holds the Copy/Cut Paste gadget its list is taken from or written to.
pub const TEMPLATE_GADGET_SLOT: usize = 0;

/// Slot 1 holds paper, a template or a redprint.
pub const TEMPLATE_STORAGE_SLOT: usize = 1;

/// Both slots hold one item (`SlotTemplateManager.getMaxStackSize` and
/// `TemplateManagerHandler.getSlotLimit` both answer 1).
pub const TEMPLATE_SLOT_LIMIT: u32 = 1;

/// The manager's own screen measurements: a vanilla container panel, with the two
/// own slots at the positions the Java container gives them
/// (`TemplateManagerContainer.addOwnSlots`: x 132, y 18 and 63) and the player
/// inventory below. The Java screen's exact GUI offsets are a later slice's.
pub const TEMPLATE_SCREEN_WIDTH: f32 = 176.0;
pub const TEMPLATE_SCREEN_HEIGHT: f32 = 166.0;
pub const TEMPLATE_INVENTORY_X: f32 = 8.0;
pub const TEMPLATE_INVENTORY_Y: f32 = 84.0;

/// The two own slots' top-left corners on the screen, slot 0 first.
pub const TEMPLATE_SLOT_POSITIONS: [[f32; 2]; TEMPLATE_SLOTS] = [[132.0, 18.0], [132.0, 63.0]];

/// What a stack is to the manager's admission rule, classified by the glue against
/// the item keys it resolved at registration (a hook without a host cannot read an
/// item's id off the stack, so the classification is the glue's and the rule is here).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateStackKind {
    /// A Copy Paste or Cut Paste gadget.
    CopyOrCutGadget,
    /// `minecraft:paper`.
    Paper,
    /// This mod's template item.
    Template,
    /// This mod's redprint item.
    Redprint,
    /// Anything else.
    Other,
}

/// `TemplateManagerHandler.isItemValid`: slot 0 takes a Copy or Cut Paste gadget,
/// slot 1 paper, a template or a redprint, and no other slot takes anything.
#[must_use]
pub fn template_slot_accepts(slot: usize, kind: TemplateStackKind) -> bool {
    match slot {
        TEMPLATE_GADGET_SLOT => kind == TemplateStackKind::CopyOrCutGadget,
        TEMPLATE_STORAGE_SLOT => matches!(
            kind,
            TemplateStackKind::Paper | TemplateStackKind::Template | TemplateStackKind::Redprint
        ),
        _ => false,
    }
}

/// The manager screen's slot layout: its two own slots, each shown.
#[must_use]
pub fn template_screen_slots() -> Vec<Option<[f32; 2]>> {
    TEMPLATE_SLOT_POSITIONS.iter().map(|at| Some(*at)).collect()
}

/// The horizontal direction a placed manager faces: upstream's
/// `context.getHorizontalDirection().getOpposite()`, the block turning its front
/// toward the player who placed it.
#[must_use]
pub fn placed_facing(player_facing: [i32; 3]) -> [i32; 3] {
    [-player_facing[0], 0, -player_facing[2]]
}

/// The `facing` property value naming a horizontal direction, `None` for a
/// vertical or zero one (the property has only the four horizontal values).
#[must_use]
pub fn facing_name(facing: [i32; 3]) -> Option<&'static str> {
    match facing {
        [0, 0, -1] => Some("north"),
        [0, 0, 1] => Some("south"),
        [-1, 0, 0] => Some("west"),
        [1, 0, 0] => Some("east"),
        _ => None,
    }
}

// --- The manager's template save/load (the machines slice, 0.2.14) ---

/// How far the ray that finds the manager reaches, in blocks: vanilla's block
/// interaction range is 4.5 in survival and 5 in creative, so 5 finds the block
/// a player could right-click.
pub const TEMPLATE_REACH: f64 = 5.0;

/// The unit direction a player looks along, from vanilla's yaw and pitch in
/// degrees (`Entity.getLookAngle`): yaw 0 faces south (`+z`), 90 west (`-x`);
/// a positive pitch looks down.
#[must_use]
pub fn look_vector(yaw: f32, pitch: f32) -> [f64; 3] {
    let yaw = f64::from(yaw).to_radians();
    let pitch = f64::from(pitch).to_radians();
    let (sin_yaw, cos_yaw) = yaw.sin_cos();
    let (sin_pitch, cos_pitch) = pitch.sin_cos();
    [-sin_yaw * cos_pitch, -sin_pitch, cos_yaw * cos_pitch]
}

/// The far end of a ray from `eye` along `direction`, `reach` blocks long.
#[must_use]
pub fn clip_end(eye: [f64; 3], direction: [f64; 3], reach: f64) -> [f64; 3] {
    [
        eye[0] + direction[0] * reach,
        eye[1] + direction[1] * reach,
        eye[2] + direction[2] * reach,
    ]
}

/// A template's saved payload: the name a player typed and the cells it holds.
/// Upstream keeps the name in the stack's `TEMPLATE_NAME` component and the
/// cells in overworld saved data keyed by the stack's UUID; this port keeps
/// every plan on its stack, so all of it travels on the template item.
/// `uuid` is the stack's identity (upstream's `GADGET_UUID` component): the
/// world store keys redprints by it, so one redprint item cannot be registered
/// twice under two names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplatePayload {
    /// The stack's UUID (upstream's `GADGET_UUID`), the world store's key.
    pub uuid: u128,
    /// The name the template was saved under.
    pub name: String,
    /// The saved cells, in the order the gadget planned them.
    pub cells: Vec<[i32; 3]>,
}

impl TemplatePayload {
    /// How many cells the payload holds.
    #[must_use]
    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }
}

/// What slot 1 (the storage slot) holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateStorage {
    /// `minecraft:paper`: a save turns it into a template item.
    Paper,
    /// This mod's template item.
    Template,
    /// This mod's redprint item.
    Redprint,
    /// Anything else (the slot rule refuses it, but a direct write can land it).
    Other,
}

/// What slot 0 (the gadget slot) holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateGadget {
    /// The Copy/Paste gadget (`copy_plan`).
    Copy,
    /// The Cut/Paste gadget (`cut_plan`).
    Cut,
    /// Nothing usable.
    None,
}

/// A `/buildinggadgets2 template …` command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateCommand {
    /// Save the gadget's plan onto slot 1 under a name.
    Save(String),
    /// Load the template in slot 1 into the gadget's plan.
    Load(String),
    /// Report the template in slot 1.
    List,
}

/// What the manager does for one command, decided purely from the two slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateOutcome {
    /// Write the payload onto slot 1; `replace_with_template` means paper is
    /// turned into a template item first (upstream's save path), and
    /// `register_redprint` means the name joins the world store (a redprint).
    Store {
        /// The name and cells to write.
        payload: TemplatePayload,
        /// Whether slot 1's paper becomes a template item.
        replace_with_template: bool,
        /// Whether the payload's name is registered in the world store.
        register_redprint: bool,
    },
    /// Write the payload's cells into slot 0's gadget plan.
    Load {
        /// The template being loaded.
        payload: TemplatePayload,
    },
    /// Report what slot 1 holds (`None`: nothing readable).
    List(Option<TemplatePayload>),
    /// Refuse, answering this action-bar line.
    Refuse(String),
}

/// The save/load/list rule, from upstream's `PacketUpdateTemplateManager` and
/// its redprint restrictions: a save needs a plan in slot 0 and paper, a
/// template or a redprint in slot 1; a load needs a named template in slot 1
/// and a Copy or Cut Paste gadget in slot 0, a redprint loading only onto Cut
/// Paste and Cut Paste loading only from a redprint. A redprint's payload is
/// the world store's (`BG2Data` upstream): a save registers its name (refusing
/// one already used) and a load resolves it there.
#[must_use]
pub fn template_step(
    command: &TemplateCommand,
    gadget: TemplateGadget,
    gadget_plan: Option<&[[i32; 3]]>,
    storage: TemplateStorage,
    storage_payload: Option<&TemplatePayload>,
    store: &RedprintStore,
) -> TemplateOutcome {
    match command {
        TemplateCommand::Save(name) => {
            if storage == TemplateStorage::Other {
                return TemplateOutcome::Refuse(
                    "Template Manager: slot 1 takes paper, a template or a redprint".to_owned(),
                );
            }
            let Some(plan) = gadget_plan.filter(|plan| !plan.is_empty()) else {
                return TemplateOutcome::Refuse(
                    "Template Manager: the gadget in slot 0 has no plan to save".to_owned(),
                );
            };
            // Upstream's copyData: a redprint joins the world store under its
            // stack's UUID, and a duplicate of the UUID or the name is refused
            // (buildinggadgets2.messages.namealreadyexists).
            let uuid = if storage == TemplateStorage::Redprint {
                storage_payload.map_or_else(|| store.fresh_uuid(), |payload| payload.uuid)
            } else {
                storage_payload.map_or(0, |payload| payload.uuid)
            };
            if storage == TemplateStorage::Redprint
                && (store.contains_uuid(uuid) || store.contains(name))
            {
                return TemplateOutcome::Refuse(NAME_ALREADY_EXISTS.to_owned());
            }
            TemplateOutcome::Store {
                payload: TemplatePayload {
                    uuid,
                    name: name.clone(),
                    cells: plan.to_vec(),
                },
                replace_with_template: storage == TemplateStorage::Paper,
                register_redprint: storage == TemplateStorage::Redprint,
            }
        }
        TemplateCommand::Load(name) => {
            if !matches!(
                storage,
                TemplateStorage::Template | TemplateStorage::Redprint
            ) {
                return TemplateOutcome::Refuse(
                    "Template Manager: slot 1 holds no template".to_owned(),
                );
            }
            match gadget {
                TemplateGadget::None => {
                    return TemplateOutcome::Refuse(
                        "Template Manager: slot 0 takes a Copy or Cut Paste gadget".to_owned(),
                    );
                }
                TemplateGadget::Copy if storage == TemplateStorage::Redprint => {
                    return TemplateOutcome::Refuse(
                        "Template Manager: a redprint loads only onto a Cut Paste gadget"
                            .to_owned(),
                    );
                }
                TemplateGadget::Cut if storage != TemplateStorage::Redprint => {
                    return TemplateOutcome::Refuse(
                        "Template Manager: a Cut Paste gadget loads only from a redprint"
                            .to_owned(),
                    );
                }
                TemplateGadget::Copy | TemplateGadget::Cut => {}
            }
            // A redprint's cells live in the world store (upstream reads them by
            // the stack's UUID); the stack's own copy is display only. Every
            // other storage reads the stack it is.
            let payload = if storage == TemplateStorage::Redprint {
                match store.get(name) {
                    Some(payload) => payload,
                    None => {
                        return TemplateOutcome::Refuse(format!(
                            "Template Manager: no redprint named {name} in the world"
                        ));
                    }
                }
            } else {
                let Some(payload) = storage_payload else {
                    return TemplateOutcome::Refuse(
                        "Template Manager: the template in slot 1 is empty".to_owned(),
                    );
                };
                if &payload.name != name {
                    return TemplateOutcome::Refuse(format!(
                        "Template Manager: no template named {name} in slot 1"
                    ));
                }
                payload
            };
            TemplateOutcome::Load {
                payload: payload.clone(),
            }
        }
        TemplateCommand::List => TemplateOutcome::List(storage_payload.cloned()),
    }
}

/// The action-bar reply after a save.
#[must_use]
pub fn template_saved_reply(payload: &TemplatePayload) -> String {
    format!(
        "Template saved: {} ({})",
        payload.name,
        cell_count_label(payload.cell_count())
    )
}

/// The action-bar reply after a load.
#[must_use]
pub fn template_loaded_reply(payload: &TemplatePayload) -> String {
    format!(
        "Template loaded: {} ({})",
        payload.name,
        cell_count_label(payload.cell_count())
    )
}

/// The action-bar reply to `template list`.
#[must_use]
pub fn template_list_reply(payload: Option<&TemplatePayload>) -> String {
    match payload {
        Some(payload) => format!(
            "Template: {} ({})",
            payload.name,
            cell_count_label(payload.cell_count())
        ),
        None => "Template Manager: no template in slot 1".to_owned(),
    }
}

/// `3 cells` / `1 cell`, as the plan replies write it.
fn cell_count_label(count: usize) -> String {
    if count == 1 {
        "1 cell".to_owned()
    } else {
        format!("{count} cells")
    }
}

/// A template name: one word, 1 to 32 characters of ASCII letters, digits,
/// `_`, `-` or `.` (upstream's GUI text field is free text; the command's
/// `word` argument and this rule are its stand-in).
#[must_use]
pub fn valid_template_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

// --- The redprint world store (the machines slice, 0.2.15) ---

/// `buildinggadgets2.messages.namealreadyexists`, verbatim: a redprint save
/// whose name the world store already holds.
pub const NAME_ALREADY_EXISTS: &str =
    "This name is already in use, either delete it with commands or give a new name.";

/// The world's named redprints: upstream's `BG2Data.redprintLookup`, a
/// `BiMap<UUID, String>` of stack UUID to name, folded with the cell lists it
/// keys by that UUID. Every plan in this port lives on its own stack, so each
/// entry is the payload the stack was written from, keyed by that stack's UUID;
/// both keys are unique, exactly as a `BiMap`'s are. A redprint load goes
/// through it by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RedprintStore {
    entries: std::collections::BTreeMap<u128, TemplatePayload>,
}

impl RedprintStore {
    /// How many redprints the world holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the world holds no redprint.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether `name` is registered (the BiMap's value side).
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.entries.values().any(|payload| payload.name == name)
    }

    /// Whether a redprint stack with `uuid` is registered (the key side).
    #[must_use]
    pub fn contains_uuid(&self, uuid: u128) -> bool {
        self.entries.contains_key(&uuid)
    }

    /// The UUID registered under `name`, the BiMap's inverse lookup.
    #[must_use]
    pub fn uuid_of(&self, name: &str) -> Option<u128> {
        self.entries
            .iter()
            .find(|(_, payload)| payload.name == name)
            .map(|(uuid, _)| *uuid)
    }

    /// The payload registered under `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&TemplatePayload> {
        self.entries.values().find(|payload| payload.name == name)
    }

    /// A UUID no registered entry holds: upstream mints a random one per stack,
    /// the store here takes the largest key plus one (a pure function; a UUID
    /// only has to be unique among the entries it is checked against).
    #[must_use]
    pub fn fresh_uuid(&self) -> u128 {
        self.entries
            .keys()
            .next_back()
            .map_or(1, |uuid| uuid.wrapping_add(1))
    }

    /// `BG2Data.addToRedprints`: registers `payload` under its UUID and name,
    /// refusing either already used (a `BiMap` cannot hold a duplicate of
    /// either). True when it was registered.
    pub fn register(&mut self, payload: TemplatePayload) -> bool {
        if self.contains_uuid(payload.uuid) || self.contains(&payload.name) {
            return false;
        }
        self.entries.insert(payload.uuid, payload);
        true
    }

    /// `BG2Data.removeFromRedprints`: drops the name, its UUID and its cell
    /// list, giving the payload back.
    pub fn remove(&mut self, name: &str) -> Option<TemplatePayload> {
        let uuid = self.uuid_of(name)?;
        self.entries.remove(&uuid)
    }

    /// Every registered name, sorted (a `BiMap` has no defined order).
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .entries
            .values()
            .map(|payload| payload.name.clone())
            .collect();
        names.sort();
        names
    }

    /// The entries in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &TemplatePayload)> {
        let mut entries: Vec<(&str, &TemplatePayload)> = self
            .entries
            .values()
            .map(|payload| (payload.name.as_str(), payload))
            .collect();
        entries.sort_by_key(|(name, _)| *name);
        entries.into_iter()
    }
}

/// A `/buildinggadgets2 redprint …` command (upstream's `RedprintCommand`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RedprintCommand {
    /// `redprint list`: every registered name.
    List,
    /// `redprint remove <name>`.
    Remove(String),
    /// `redprint give <name> <target>`: a redprint item carrying the stored
    /// payload, for the named player (upstream's `EntityArgument.player()`).
    Give {
        /// The registered redprint's name.
        name: String,
        /// The player the redprint is given to, as the dispatcher resolved them.
        target: String,
    },
}

/// What one redprint command did, decided purely from the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RedprintOutcome {
    /// The registered names, sorted.
    List(Vec<String>),
    /// The removed entry.
    Removed(TemplatePayload),
    /// The entry a redprint stack is given.
    Give(TemplatePayload),
    /// `remove` found no such name.
    RemoveFailed(String),
    /// `give` found no such name.
    GiveFailed(String),
}

/// Upstream's `redprint list|remove|give`: list the names, drop one, or take
/// one out of the store to carry. The give's target is the dispatcher's
/// (`<targets:player>`), so it only travels through the command.
#[must_use]
pub fn redprint_step(command: &RedprintCommand, store: &mut RedprintStore) -> RedprintOutcome {
    match command {
        RedprintCommand::List => RedprintOutcome::List(store.names()),
        RedprintCommand::Remove(name) => match store.remove(name) {
            Some(payload) => RedprintOutcome::Removed(payload),
            None => RedprintOutcome::RemoveFailed(name.clone()),
        },
        RedprintCommand::Give { name, .. } => match store.get(name).cloned() {
            Some(payload) => RedprintOutcome::Give(payload),
            None => RedprintOutcome::GiveFailed(name.clone()),
        },
    }
}

/// The action-bar reply to `redprint list`.
#[must_use]
pub fn redprint_list_reply(names: &[String]) -> String {
    if names.is_empty() {
        "Redprints: none".to_owned()
    } else {
        format!("Redprints: {}", names.join(", "))
    }
}

/// `buildinggadgets2.messages.redprintremovesuccess`.
#[must_use]
pub fn redprint_removed_reply(name: &str) -> String {
    format!("Successfully deleted redprint: {name}")
}

/// `buildinggadgets2.messages.redprintremovefail`.
#[must_use]
pub fn redprint_remove_failed_reply(name: &str) -> String {
    format!("Failed to delete redprint: {name}")
}

/// The reply after a redprint is given. Upstream plays a sound only; the
/// command stand-in names what was given.
#[must_use]
pub fn redprint_given_reply(payload: &TemplatePayload) -> String {
    format!(
        "Redprint given: {} ({})",
        payload.name,
        cell_count_label(payload.cell_count())
    )
}

/// `buildinggadgets2.messages.redprintgivefail`: the name and the target.
#[must_use]
pub fn redprint_give_failed_reply(name: &str, target: &str) -> String {
    format!("Failed to give redprint {name} to {target}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct TestWorld {
        states: HashMap<[i32; 3], &'static str>,
    }

    impl TestWorld {
        fn new() -> Self {
            TestWorld {
                states: HashMap::new(),
            }
        }
        fn put(&mut self, pos: [i32; 3], state: &'static str) {
            self.states.insert(pos, state);
        }
        fn block(&mut self, pos: [i32; 3]) {
            self.put(pos, "minecraft:stone");
        }
    }

    impl World for TestWorld {
        fn can_place(&mut self, pos: [i32; 3]) -> bool {
            !self.states.contains_key(&pos)
        }
        fn same_state(&mut self, a: [i32; 3], b: [i32; 3]) -> bool {
            match (self.states.get(&a), self.states.get(&b)) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            }
        }
    }

    /// The e2e's geometry: a stone block at `(0, 100, 0)` whose south face is
    /// clicked by a player standing at `(0, 100, 4)` and facing north.
    fn clicked() -> [i32; 3] {
        [0, 100, 0]
    }

    fn south() -> [i32; 3] {
        [0, 0, 1]
    }

    fn north() -> [i32; 3] {
        [0, 0, -1]
    }

    fn player() -> PlayerView {
        PlayerView {
            block: [0, 100, 4],
            y: 100.0,
            eye_y: 101.62,
        }
    }

    /// A full buffer for a survival player: what the e2e charges the gadget to before a phase.
    fn full_energy() -> EnergyView {
        EnergyView::new(MAX_ENERGY, false)
    }

    /// A held attempt with a full buffer, for the tests that only care about the count.
    fn held(allowed: usize, planned: usize) -> Attempt {
        Attempt::Held {
            allowed,
            planned,
            energy: full_energy(),
        }
    }

    /// One click in the e2e's geometry: the block at `(0, 100, 0)`, the given
    /// face and player facing, the player at `(0, 100, 4)` facing north.
    fn request(face: [i32; 3], facing: [i32; 3], place_on_top: bool, range: u32) -> BuildRequest {
        BuildRequest {
            clicked: clicked(),
            face,
            facing,
            player: player(),
            place_on_top,
            range,
        }
    }

    /// One use of `mode` in the e2e's geometry, with the clicked block solid.
    fn mode_cells(mode: Mode, face: [i32; 3], place_on_top: bool, range: u32) -> Vec<[i32; 3]> {
        let mut world = TestWorld::new();
        world.block(clicked());
        plan(
            &mut world,
            mode,
            &request(face, north(), place_on_top, range),
        )
    }

    #[test]
    fn facing_snaps_to_the_four_horizontals() {
        assert_eq!(facing_from_yaw(0.0), [0, 0, 1], "south");
        assert_eq!(facing_from_yaw(90.0), [-1, 0, 0], "west");
        assert_eq!(facing_from_yaw(180.0), [0, 0, -1], "north");
        assert_eq!(facing_from_yaw(270.0), [1, 0, 0], "east");
        assert_eq!(facing_from_yaw(-90.0), [1, 0, 0], "east");
        assert_eq!(facing_from_yaw(359.0), [0, 0, 1], "wraps to south");
        assert_eq!(facing_from_yaw(45.0), [-1, 0, 0], "boundary to west");
    }

    #[test]
    fn a_side_face_builds_away_from_the_player() {
        // Click the south face of a block at z=0 while standing south of it:
        // the row runs north, through the clicked block and beyond.
        let mut world = TestWorld::new();
        world.block([0, 100, 0]);
        let cells = plan(
            &mut world,
            Mode::HorizontalRow,
            &request([0, 0, 1], [0, 0, 1], false, 6),
        );
        assert_eq!(
            cells,
            vec![
                [0, 100, -1],
                [0, 100, -2],
                [0, 100, -3],
                [0, 100, -4],
                [0, 100, -5]
            ]
        );
    }

    #[test]
    fn a_top_face_uses_the_player_facing() {
        let mut world = TestWorld::new();
        let cells = plan(
            &mut world,
            Mode::HorizontalRow,
            &request([0, 1, 0], [1, 0, 0], false, 4),
        );
        assert_eq!(
            cells,
            vec![[0, 100, 0], [1, 100, 0], [2, 100, 0], [3, 100, 0]]
        );
    }

    #[test]
    fn a_bottom_face_uses_the_player_facing() {
        let mut world = TestWorld::new();
        let cells = plan(
            &mut world,
            Mode::HorizontalRow,
            &request([0, -1, 0], [0, 0, -1], false, 3),
        );
        assert_eq!(cells, vec![[0, 100, 0], [0, 100, -1], [0, 100, -2]]);
    }

    #[test]
    fn place_on_top_starts_above_the_clicked_block() {
        let mut world = TestWorld::new();
        let cells = plan(
            &mut world,
            Mode::HorizontalRow,
            &request([0, 1, 0], [0, 0, 1], true, 3),
        );
        assert_eq!(cells, vec![[0, 101, 0], [0, 101, 1], [0, 101, 2]]);
    }

    #[test]
    fn the_range_caps_the_row() {
        let mut world = TestWorld::new();
        let mut row = |range| {
            plan(
                &mut world,
                Mode::HorizontalRow,
                &request([0, 0, 1], [0, 0, 1], false, range),
            )
        };
        assert_eq!(row(1).len(), 1);
        assert_eq!(row(15).len(), 15);
        assert!(row(0).is_empty());
    }

    #[test]
    fn an_invalid_cell_is_skipped_not_stopped_at() {
        let mut world = TestWorld::new();
        world.block([0, 100, -2]);
        let cells = plan(
            &mut world,
            Mode::HorizontalRow,
            &request([0, 0, 1], [0, 0, 1], false, 5),
        );
        assert_eq!(
            cells,
            vec![[0, 100, 0], [0, 100, -1], [0, 100, -3], [0, 100, -4]]
        );
    }

    #[test]
    fn the_default_range_is_one_and_the_slider_stops_at_fifteen() {
        assert_eq!(DEFAULT_RANGE, 1);
        assert_eq!(MAX_RANGE, 15);
    }

    /// Upstream's `GadgetNBT.getMode` returns `build_to_me` for a fresh gadget, and
    /// the id it stores is the full `buildinggadgets2:<path>`.
    #[test]
    fn a_fresh_gadget_is_build_to_me() {
        assert_eq!(DEFAULT_MODE, Mode::BuildToMe);
        assert_eq!(Mode::BuildToMe.id(), "buildinggadgets2:build_to_me");
    }

    #[test]
    fn mode_ids_round_trip_from_the_full_id_or_the_path() {
        for mode in Mode::ALL {
            assert_eq!(Mode::from_id(mode.id()), Some(mode), "{}", mode.id());
            assert_eq!(Mode::from_id(mode.path()), Some(mode), "{}", mode.path());
        }
        assert_eq!(Mode::from_id(" buildinggadgets2:grid "), Some(Mode::Grid));
        assert_eq!(Mode::from_id("nope"), None);
        assert_eq!(Mode::from_id("buildinggadgets2:"), None);
        assert_eq!(Mode::ALL.len(), 8);
    }

    /// `BuildToMe.collectWorld`: the cells strictly between the clicked block and
    /// the player, along the clicked face's axis.
    #[test]
    fn build_to_me_fills_between_the_player_and_the_clicked_block() {
        assert_eq!(
            mode_cells(Mode::BuildToMe, south(), false, 5),
            vec![[0, 100, 1], [0, 100, 2], [0, 100, 3]]
        );
    }

    /// `VerticalColumn.collectWorld` on a side face: half the range up and down
    /// from the clicked block, the clicked cell included (and skipped when solid).
    #[test]
    fn vertical_column_on_a_side_face_centres_on_the_clicked_block() {
        assert_eq!(
            mode_cells(Mode::VerticalColumn, south(), false, 5),
            vec![[0, 98, 0], [0, 99, 0], [0, 101, 0], [0, 102, 0]]
        );
    }

    /// On a top or bottom face it runs along the face instead.
    #[test]
    fn vertical_column_on_a_top_face_runs_along_the_clicked_face() {
        let mut world = TestWorld::new();
        assert_eq!(
            plan(
                &mut world,
                Mode::VerticalColumn,
                &request([0, 1, 0], north(), false, 3)
            ),
            vec![[0, 101, 0], [0, 102, 0], [0, 103, 0]]
        );
    }

    /// `VerticalWall.collectWorld`: a wall across the face's perpendicular
    /// horizontal axis and the vertical range.
    #[test]
    fn vertical_wall_stands_across_the_clicked_face() {
        let cells = mode_cells(Mode::VerticalWall, south(), false, 5);
        assert_eq!(cells.len(), 24, "25 cells minus the clicked block");
        assert_eq!(cells[0], [-2, 98, 0]);
        assert!(
            !cells.contains(&[0, 100, 0]),
            "the clicked block is skipped"
        );
        assert_eq!(cells.last(), Some(&[2, 102, 0]));
    }

    /// `Surface.collectWorld`: only the cells whose block behind them is the
    /// clicked block's state survive.
    #[test]
    fn surface_copies_only_the_cells_backed_by_the_clicked_block() {
        assert_eq!(
            mode_cells(Mode::Surface, south(), false, 5),
            vec![[0, 100, 1]]
        );
    }

    /// `HorizontalWall.collectWorld` on a side face: the range along the face,
    /// half the range to each side.
    #[test]
    fn horizontal_wall_on_a_side_face_runs_along_the_face() {
        let cells = mode_cells(Mode::HorizontalWall, south(), false, 5);
        assert_eq!(cells.len(), 25);
        assert_eq!(cells[0], [-2, 100, 1]);
        assert_eq!(cells.last(), Some(&[2, 100, 5]));
    }

    /// Upstream gates a side-face column on its centre cell: a blocked centre
    /// skips the whole column, which is what its two validity checks amount to.
    #[test]
    fn horizontal_wall_skips_a_column_whose_centre_is_blocked() {
        let mut world = TestWorld::new();
        world.block(clicked());
        world.block([0, 100, 2]);
        let cells = plan(
            &mut world,
            Mode::HorizontalWall,
            &request(south(), north(), false, 5),
        );
        assert_eq!(cells.len(), 20, "the z=2 column is skipped");
        assert!(cells.iter().all(|pos| pos[2] != 2));
    }

    /// On a top face it squares around the clicked block, one block up with the
    /// toggle on.
    #[test]
    fn horizontal_wall_on_a_top_face_squares_around_the_click() {
        let mut world = TestWorld::new();
        world.block(clicked());
        let flat = plan(
            &mut world,
            Mode::HorizontalWall,
            &request([0, 1, 0], north(), false, 5),
        );
        assert_eq!(flat.len(), 24, "25 cells minus the clicked block");
        let raised = plan(
            &mut world,
            Mode::HorizontalWall,
            &request([0, 1, 0], north(), true, 5),
        );
        assert_eq!(raised.len(), 25);
        assert!(raised.iter().all(|pos| pos[1] == 101));
    }

    /// `Stairs.collectWorld`: steps up and away from the player, the clicked
    /// block itself skipped as solid.
    #[test]
    fn stairs_climb_away_from_the_player() {
        assert_eq!(
            mode_cells(Mode::Stairs, south(), false, 5),
            vec![[0, 101, -1], [0, 102, -2], [0, 103, -3], [0, 104, -4]]
        );
    }

    /// `Grid.collectWorld`: a lattice on the clicked block's plane, its spacing
    /// two blocks plus one per two of range past the first.
    #[test]
    fn grid_lays_a_lattice_on_the_clicked_plane() {
        assert_eq!(
            mode_cells(Mode::Grid, south(), false, 5),
            vec![
                [-6, 100, -6],
                [-6, 100, 0],
                [-6, 100, 6],
                [0, 100, -6],
                [0, 100, 6],
                [6, 100, -6],
                [6, 100, 0],
                [6, 100, 6]
            ]
        );
    }

    /// `place_on_top` is the setting `Grid`, `Stairs`, `HorizontalWall` and
    /// `BuildToMe` read; the grid moves one block up with it.
    #[test]
    fn place_on_top_moves_the_grid_up_one_block() {
        let cells = mode_cells(Mode::Grid, south(), true, 5);
        assert_eq!(cells.len(), 9);
        assert!(cells.iter().all(|pos| pos[1] == 101));
        assert!(cells.contains(&[0, 101, 0]), "above the clicked block");
    }

    #[test]
    fn commands_are_parsed_in_the_mod_namespace() {
        assert_eq!(
            parse_command("buildinggadgets2"),
            Some(GadgetCommand::Status)
        );
        assert_eq!(
            parse_command("/buildinggadgets2 range"),
            Some(GadgetCommand::Status)
        );
        assert_eq!(
            parse_command("buildinggadgets2 range 6"),
            Some(GadgetCommand::SetRange(6))
        );
        assert_eq!(
            parse_command("  /buildinggadgets2   range   15 "),
            Some(GadgetCommand::SetRange(15))
        );
        assert_eq!(
            parse_command("buildinggadgets2 range 0"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(
            parse_command("buildinggadgets2 range 16"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(
            parse_command("buildinggadgets2 range many"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(
            parse_command("buildinggadgets2 range 2 extra"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(parse_command("ultimine shape"), None);
        assert_eq!(parse_command(""), None);
    }

    #[test]
    fn commands_select_the_mode_and_the_place_on_top_setting() {
        assert_eq!(
            parse_command("buildinggadgets2 mode stairs"),
            Some(GadgetCommand::SetMode(Mode::Stairs))
        );
        assert_eq!(
            parse_command("buildinggadgets2 mode buildinggadgets2:vertical_wall"),
            Some(GadgetCommand::SetMode(Mode::VerticalWall))
        );
        assert_eq!(
            parse_command("buildinggadgets2 mode build_to_me"),
            Some(GadgetCommand::SetMode(Mode::BuildToMe))
        );
        assert_eq!(
            parse_command("buildinggadgets2 mode nope"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(
            parse_command("buildinggadgets2 mode"),
            Some(GadgetCommand::Status)
        );
        assert_eq!(
            parse_command("buildinggadgets2 placeontop on"),
            Some(GadgetCommand::SetPlaceOnTop(true))
        );
        assert_eq!(
            parse_command("buildinggadgets2 placeontop false"),
            Some(GadgetCommand::SetPlaceOnTop(false))
        );
        assert_eq!(
            parse_command("buildinggadgets2 placeontop maybe"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(
            parse_command("buildinggadgets2 placeontop"),
            Some(GadgetCommand::Status)
        );
        assert_eq!(
            parse_command("buildinggadgets2 energy 250"),
            Some(GadgetCommand::SetEnergy(250))
        );
        assert_eq!(
            parse_command("buildinggadgets2 energy 600000"),
            Some(GadgetCommand::SetEnergy(600_000)),
            "the parser keeps the request; the glue clamps it to the held gadget's capacity"
        );
        assert_eq!(
            parse_command("buildinggadgets2 energy"),
            Some(GadgetCommand::Status)
        );
        assert_eq!(
            parse_command("buildinggadgets2 energy many"),
            Some(GadgetCommand::Invalid)
        );
    }

    #[test]
    fn commands_set_the_exchange_toggles() {
        assert_eq!(
            parse_command("buildinggadgets2 fuzzy on"),
            Some(GadgetCommand::SetFuzzy(true))
        );
        assert_eq!(
            parse_command("buildinggadgets2 fuzzy off"),
            Some(GadgetCommand::SetFuzzy(false))
        );
        assert_eq!(
            parse_command("buildinggadgets2 affecttiles on"),
            Some(GadgetCommand::SetAffectTiles(true))
        );
        // Upstream's own spelling of the setting is `affect_tiles`.
        assert_eq!(
            parse_command("buildinggadgets2 affect_tiles false"),
            Some(GadgetCommand::SetAffectTiles(false))
        );
        assert_eq!(
            parse_command("buildinggadgets2 connectedarea on"),
            Some(GadgetCommand::SetConnectedArea(true))
        );
        assert_eq!(
            parse_command("buildinggadgets2 connected_area off"),
            Some(GadgetCommand::SetConnectedArea(false))
        );
        assert_eq!(
            parse_command("buildinggadgets2 connectedarea maybe"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(
            parse_command("buildinggadgets2 connectedarea"),
            Some(GadgetCommand::Status)
        );
        assert_eq!(
            parse_command("buildinggadgets2 fuzzy maybe"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(
            parse_command("buildinggadgets2 fuzzy"),
            Some(GadgetCommand::Status)
        );
        assert_eq!(
            parse_command("buildinggadgets2 affecttiles"),
            Some(GadgetCommand::Status)
        );
    }

    #[test]
    fn wheel_steps_clamp_to_the_slider() {
        assert_eq!(scroll_range(6, 1), 7);
        assert_eq!(scroll_range(6, -1), 5);
        assert_eq!(scroll_range(1, -1), 1);
        assert_eq!(scroll_range(15, 1), 15);
        assert_eq!(scroll_range(1, 0), 1);
    }

    #[test]
    fn replies_name_the_mode_range_and_selection() {
        assert_eq!(
            status_reply(
                Mode::Stairs,
                5,
                Some("minecraft:stone"),
                false,
                Some(full_energy())
            ),
            "Building Gadget: mode stairs, range 5, block minecraft:stone, place-on-top off, \
             energy 500000/500000, placement held (blocked: no-cancellable-placement)"
        );
        assert_eq!(
            status_reply(Mode::BuildToMe, 1, None, true, None),
            "Building Gadget: mode build_to_me, range 1, block none, place-on-top on, \
             placement held (blocked: no-cancellable-placement)"
        );
        assert_eq!(set_range_reply(5), "Building Gadget range set to 5");
        assert_eq!(
            set_energy_reply("Building Gadget", EnergyView::new(250, false)),
            "Building Gadget energy set to 250/500000"
        );
        assert_eq!(
            set_mode_reply(Mode::VerticalWall),
            "Building Gadget mode set to vertical_wall"
        );
        assert_eq!(
            set_place_on_top_reply(true),
            "Building Gadget place-on-top on"
        );
        assert_eq!(set_fuzzy_reply(true), "Gadget fuzzy on");
        assert_eq!(set_fuzzy_reply(false), "Gadget fuzzy off");
        assert_eq!(set_affect_tiles_reply(true), "Gadget affect-tiles on");
        assert_eq!(set_affect_tiles_reply(false), "Gadget affect-tiles off");
        assert_eq!(set_connected_area_reply(true), "Gadget connected-area on");
        assert_eq!(set_connected_area_reply(false), "Gadget connected-area off");
    }

    fn rights() -> EditRights {
        EditRights {
            may_build: true,
            may_use_at: true,
            border: None,
            dedicated: false,
            op: false,
            spawn_protection: 0,
            spawn: Some([0, 64, 0]),
            in_overworld: true,
        }
    }

    /// The control case: a survival or creative player outside every protection may build.
    #[test]
    fn an_unprotected_row_cell_is_buildable() {
        assert!(may_edit([1000, 100, 1000], &rights()));
    }

    /// A spectator's or an adventure player's gadget must not place: the actor-free write
    /// never asks the game, so the player's build permission is checked here.
    #[test]
    fn a_player_who_may_not_build_is_refused() {
        let mut spectator = rights();
        spectator.may_build = false;
        assert!(!may_edit([1000, 100, 1000], &spectator));

        let mut adventure = rights();
        adventure.may_use_at = false;
        assert!(!may_edit([1000, 100, 1000], &adventure));
    }

    /// A row cell outside the world border is refused, as `Level.mayInteract` refuses it: the
    /// border is checked per destination, so a row that starts inside and runs out is cut.
    #[test]
    fn a_cell_outside_the_border_is_refused() {
        let mut bordered = rights();
        bordered.border = Some([-100.0, -100.0, 100.0, 100.0]);
        assert!(may_edit([0, 100, 0], &bordered));
        assert!(may_edit([99, 100, 99], &bordered), "one cell inside");
        assert!(!may_edit([101, 100, 0], &bordered), "one block past x");
        assert!(!may_edit([0, 100, -101], &bordered), "one block past z");
    }

    /// The engine's border rule (`BorderGeometry::is_within_bounds(x, z, 0.0)`): the lower
    /// edges are inclusive and the upper ones are **exclusive**, so the cell whose coordinate
    /// equals `max` is outside. The old inclusive rule placed a block on the far edge.
    #[test]
    fn the_border_upper_edge_is_exclusive() {
        let border = Some([0.0, 0.0, 16.0, 16.0]);
        assert!(
            inside_border([0, 64, 0], border),
            "the lower edge is inclusive"
        );
        assert!(inside_border([15, 64, 15], border), "one cell inside");
        assert!(!inside_border([16, 64, 15], border), "exactly on max_x");
        assert!(!inside_border([15, 64, 16], border), "exactly on max_z");
        assert!(!inside_border([17, 64, 15], border), "past max_x");
        assert!(!inside_border([15, 64, -1], border), "below min_z");
        assert!(inside_border([0, 64, 0], None), "no border allows");
    }

    /// The same edge through the gate the glue calls per destination: exactly on the upper
    /// bound is refused, one cell inside is allowed.
    #[test]
    fn a_cell_exactly_on_the_border_upper_bound_is_refused() {
        let mut bordered = rights();
        bordered.border = Some([-100.0, -100.0, 100.0, 100.0]);
        assert!(may_edit([99, 100, 99], &bordered), "one cell inside");
        assert!(!may_edit([100, 100, 0], &bordered), "exactly on max_x");
        assert!(!may_edit([0, 100, 100], &bordered), "exactly on max_z");
        assert!(
            may_edit([-100, 100, -100], &bordered),
            "the lower edges are in"
        );
    }

    /// The review finding: a build click places nothing while the pin has no placement call a
    /// protection mod can cancel, even where every cell of the area is buildable.
    #[test]
    fn a_build_click_is_held_while_no_cancellable_placement_exists() {
        let mut world = TestWorld::new();
        world.block(clicked());
        match build(
            &mut world,
            Mode::VerticalWall,
            &request(south(), north(), false, 5),
            full_energy(),
        ) {
            Attempt::Held { allowed, .. } => {
                assert_eq!(allowed, 24, "25 cells minus the clicked one");
            }
            Attempt::Cells(cells) => panic!(
                "the gadget wrote {} cells through a raw write while placement is held \
                 (blocked: {NO_CANCELLABLE_PLACEMENT})",
                cells.len()
            ),
        }
    }

    /// A held click costs nothing: the reply says so, and it names the symbol the port records.
    #[test]
    fn a_held_click_says_it_placed_and_spent_nothing() {
        assert_eq!(
            held_reply(3, 3, full_energy()),
            "Building Gadget: held (blocked: no-cancellable-placement) - 3 cells would be \
             allowed, 0 placed, 0 spent, energy 500000/500000"
        );
        assert_eq!(
            held_reply(1, 1, full_energy()),
            "Building Gadget: held (blocked: no-cancellable-placement) - 1 cell would be \
             allowed, 0 placed, 0 spent, energy 500000/500000"
        );
        assert_eq!(placement_hold(), Some(NO_CANCELLABLE_PLACEMENT));
        assert_eq!(NO_CANCELLABLE_PLACEMENT, "no-cancellable-placement");
    }

    /// Upstream's `Config.powerConfig`: 50 FE per cell, capped by the buffer and the plan.
    #[test]
    fn the_buffer_pays_fifty_fe_per_cell() {
        let view = |stored| EnergyView::new(stored, false);
        assert_eq!(view(0).affordable(8), 0);
        assert_eq!(view(49).affordable(8), 0);
        assert_eq!(view(50).affordable(8), 1);
        assert_eq!(view(100).affordable(8), 2);
        assert_eq!(view(250).affordable(8), 5);
        assert_eq!(view(MAX_ENERGY).affordable(8), 8);
        // Never above the plan.
        assert_eq!(view(MAX_ENERGY).affordable(3), 3);
    }

    /// Creative is free, as it is for items (`BaseGadget` skips the energy check).
    #[test]
    fn a_creative_player_pays_no_energy() {
        assert_eq!(EnergyView::new(0, true).affordable(8), 8);
        assert!(!EnergyView::new(0, true).short(8));
    }

    /// A buffer that cannot pay for the plan is named, and its amount is always shown.
    #[test]
    fn a_short_buffer_is_named_in_the_reply() {
        let empty = EnergyView::new(0, false);
        assert!(empty.short(8));
        let reply = held_reply(0, 8, empty);
        assert!(reply.contains(NOT_ENOUGH_ENERGY), "reply {reply}");
        assert!(reply.ends_with("energy 0/500000"), "reply {reply}");
        assert_eq!(
            held_reply(8, 8, full_energy()),
            "Building Gadget: held (blocked: no-cancellable-placement) - 8 cells would be allowed, 0 placed, 0 spent, energy 500000/500000"
        );
        assert!(!held_reply(8, 8, full_energy()).contains(NOT_ENOUGH_ENERGY));
    }

    /// Paying is the cost of the cells, and the buffer never goes below zero.
    #[test]
    fn spending_is_the_cost_of_the_cells_and_saturates() {
        assert_eq!(energy_cost(0), 0);
        assert_eq!(energy_cost(3), 150);
        assert_eq!(EnergyView::new(500, false).after(3), 350);
        assert_eq!(EnergyView::new(100, false).after(3), 0);
    }

    /// `receiveEnergy` never overfills: the buffer clamps at the capacity.
    #[test]
    fn the_buffer_clamps_to_its_capacity() {
        assert_eq!(clamp_energy(600_000), MAX_ENERGY);
        assert_eq!(clamp_energy(250), 250);
        assert_eq!(EnergyView::new(600_000, false).stored, MAX_ENERGY);
    }

    /// The buffer a gadget id resolves to, as (capacity, FE per cell).
    fn buffer_of(id: &str) -> (u32, u32) {
        let spec = gadget_energy(id).expect("a gadget has an FE buffer");
        (spec.capacity, spec.per_cell)
    }

    /// `spec`'s buffer holding `stored` FE for a survival player.
    fn buffer(spec: EnergySpec, stored: u32) -> EnergyView {
        EnergyView::for_spec(spec, stored, false)
    }

    /// The cell count a gadget reply names (`planned 3 cells`, `cut 2 cells`).
    fn cells_named(reply: &str) -> u32 {
        reply
            .split_whitespace()
            .collect::<Vec<_>>()
            .windows(2)
            .find(|pair| pair[1].starts_with("cell"))
            .and_then(|pair| pair[0].parse().ok())
            .expect("a gadget reply names its cell count")
    }

    /// Every gadget registers its own buffer from `Config.powerConfig`: the five capacities
    /// and per-cell costs, and nothing for an item that is not one of them.
    #[test]
    fn every_gadget_has_its_own_buffer() {
        assert_eq!(buffer_of(GADGET), (500_000, 50));
        assert_eq!(buffer_of(EXCHANGE_GADGET), (500_000, 100));
        assert_eq!(buffer_of(CUT_GADGET), (5_000_000, 50));
        assert_eq!(buffer_of(COPY_GADGET), (1_000_000, 50));
        assert_eq!(buffer_of(DESTROY_GADGET), (2_000_000, 50));
        assert_eq!(gadget_energy("minecraft:stick"), None);
        let name = gadget_name(EXCHANGE_GADGET);
        assert_eq!(name, Some("Exchanging Gadget"));
        assert_eq!(gadget_name("minecraft:stick"), None);
    }

    /// The exchange buffer pays 100 FE per cell (the jar's exchanging `baseCost`): 0 FE pays
    /// for none, 200 for two of three, and a full buffer for all three.
    #[test]
    fn the_exchange_buffer_pays_a_hundred_fe_per_cell() {
        let view = |n| buffer(EnergySpec::EXCHANGING, n);
        assert_eq!(view(0).affordable(3), 0);
        assert!(view(0).short(3));
        assert_eq!(view(199).affordable(3), 1);
        assert_eq!(view(200).affordable(3), 2);
        assert!(view(200).short(3));
        assert_eq!(view(500_000).affordable(3), 3);
        assert!(!view(500_000).short(3));
        assert_eq!(view(200).after(2), 0);
    }

    /// The Cut/Paste buffer pays 50 FE per cell: 100 FE pays for two of three.
    #[test]
    fn the_cut_buffer_pays_fifty_fe_per_cell() {
        let view = buffer(EnergySpec::CUT_PASTE, 100);
        assert_eq!(view.affordable(3), 2);
        assert!(view.short(3));
        assert_eq!(view.capacity, 5_000_000);
    }

    /// A stack's buffer clamps to its own gadget's capacity, not always the building one.
    #[test]
    fn a_buffer_clamps_to_its_gadgets_capacity() {
        let building = EnergySpec::BUILDING;
        let cut = EnergySpec::CUT_PASTE;
        let copy = EnergySpec::COPY_PASTE;
        let destroy = EnergySpec::DESTRUCTION;
        let exchange = EnergySpec::EXCHANGING;
        assert_eq!(buffer(building, 600_000).stored, 500_000);
        assert_eq!(buffer(cut, 6_000_000).stored, 5_000_000);
        assert_eq!(buffer(copy, 1_500_000).stored, 1_000_000);
        assert_eq!(buffer(destroy, 3_000_000).stored, 2_000_000);
        assert_eq!(buffer(exchange, 250).stored, 250);
    }

    /// Creative plans every cell from an empty buffer on every gadget.
    #[test]
    fn a_creative_player_plans_every_cell_from_an_empty_buffer() {
        for spec in [
            EnergySpec::BUILDING,
            EnergySpec::EXCHANGING,
            EnergySpec::CUT_PASTE,
            EnergySpec::COPY_PASTE,
            EnergySpec::DESTRUCTION,
        ] {
            let view = EnergyView::for_spec(spec, 0, true);
            assert_eq!(view.affordable(3), 3, "{spec:?}");
            assert!(!view.short(3), "{spec:?}");
        }
    }

    /// A plan the buffer cannot pay for is capped and named in each gadget's reply.
    #[test]
    fn the_other_gadgets_replies_name_the_shortfall() {
        let ex = EnergySpec::EXCHANGING;
        let cut = EnergySpec::CUT_PASTE;
        let cap = EnergyCap::new(3, buffer(ex, 0));
        let exchange = exchange_reply(cap);
        assert_eq!(cells_named(&exchange), 0);
        assert!(exchange.contains(NOT_ENOUGH_ENERGY));
        let cap = EnergyCap::new(3, buffer(ex, 500_000));
        let paid = exchange_reply(cap);
        assert_eq!(cells_named(&paid), 3);
        assert!(!paid.contains(NOT_ENOUGH_ENERGY));
        let cap = EnergyCap::new(3, buffer(cut, 100));
        let line = cut_reply(cap);
        assert_eq!(cells_named(&line), 2);
        assert!(line.contains(NOT_ENOUGH_ENERGY));
        let destroy = EnergySpec::DESTRUCTION;
        let cap = EnergyCap::new(3, buffer(destroy, 0));
        let line = destroy_reply(cap);
        assert_eq!(cells_named(&line), 0);
        assert!(line.contains(NOT_ENOUGH_ENERGY));
    }

    /// The energy command's reply names the gadget it changed and that gadget's capacity.
    #[test]
    fn the_energy_command_reply_names_the_gadget() {
        let cut = buffer(EnergySpec::CUT_PASTE, 250);
        assert_eq!(
            set_energy_reply("Cut Paste Gadget", cut),
            "Cut Paste Gadget energy set to 250/5000000"
        );
        let exchange = buffer(EnergySpec::EXCHANGING, 500_000);
        assert_eq!(
            set_energy_reply("Exchanging Gadget", exchange),
            "Exchanging Gadget energy set to 500000/500000"
        );
    }

    /// A held mode still counts what it would have built, so the gate stays observable.
    #[test]
    fn a_held_click_reports_the_cells_the_gate_would_allow() {
        let mut world = TestWorld::new();
        let row = |world: &mut TestWorld, range| {
            build(
                world,
                Mode::HorizontalRow,
                &request([0, 0, 1], [0, 0, 1], false, range),
                full_energy(),
            )
        };
        assert_eq!(row(&mut world, 1), held(1, 1));
        assert_eq!(row(&mut world, 3), held(3, 3));
        // The clicked block itself is solid, so it is not one of the cells.
        world.block(clicked());
        assert_eq!(row(&mut world, 3), held(2, 2));
    }

    /// The buffer caps a held click's count: the plan is reported whole, the cells the FE pays
    /// for are what would be allowed, and an empty buffer allows none.
    #[test]
    fn a_held_click_is_capped_by_the_buffer() {
        let mut world = TestWorld::new();
        world.block(clicked());
        let click = |world: &mut TestWorld, stored| {
            build(
                world,
                Mode::VerticalWall,
                &request(south(), north(), false, 5),
                EnergyView::new(stored, false),
            )
        };
        assert_eq!(
            click(&mut world, 100),
            Attempt::Held {
                allowed: 2,
                planned: 24,
                energy: EnergyView::new(100, false),
            }
        );
        assert_eq!(
            click(&mut world, 0),
            Attempt::Held {
                allowed: 0,
                planned: 24,
                energy: EnergyView::new(0, false),
            }
        );
        // Creative pays no energy, so the whole plan is allowed from an empty buffer.
        match build(
            &mut world,
            Mode::VerticalWall,
            &request(south(), north(), false, 5),
            EnergyView::new(0, true),
        ) {
            Attempt::Held { allowed, .. } => assert_eq!(allowed, 24),
            Attempt::Cells(cells) => panic!("held, not written: {} cells", cells.len()),
        }
    }

    /// The review finding: a row may not be placed across a dedicated server's spawn-protection
    /// boundary, even though the clicked block outside it was permitted. An operator is exempt,
    /// the radius is the server's own, and only the Overworld is covered.
    #[test]
    fn a_dedicated_servers_spawn_protection_is_enforced_per_cell() {
        let mut server = rights();
        server.dedicated = true;
        server.spawn_protection = 16;
        assert!(!may_edit([4, 100, 4], &server), "inside the radius");
        assert!(
            may_edit([17, 100, 4], &server),
            "one block outside the radius"
        );
        assert!(may_edit([4, 100, 17], &server), "z outside the radius");

        let mut op = server;
        op.op = true;
        assert!(may_edit([4, 100, 4], &op), "an operator is exempt");

        let mut off = server;
        off.spawn_protection = 0;
        assert!(may_edit([4, 100, 4], &off), "spawn protection off");

        let mut nether = server;
        nether.in_overworld = false;
        assert!(may_edit([4, 100, 4], &nether), "another dimension");

        let mut integrated = server;
        integrated.dedicated = false;
        assert!(
            may_edit([4, 100, 4], &integrated),
            "an integrated server never applies spawn protection"
        );
    }

    /// The radius comes from the server's own file; a missing or malformed key is vanilla's
    /// default, never a silent zero.
    #[test]
    fn the_spawn_protection_radius_is_the_servers_own() {
        assert_eq!(
            spawn_protection_from("spawn-protection=8\nmax-players=20\n"),
            8
        );
        assert_eq!(spawn_protection_from("spawn-protection=0\n"), 0);
        assert_eq!(
            spawn_protection_from("spawn-protection=abc\n"),
            VANILLA_SPAWN_PROTECTION
        );
        assert_eq!(
            spawn_protection_from("max-players=20\n"),
            VANILLA_SPAWN_PROTECTION
        );
        assert_eq!(spawn_protection_from("  spawn-protection = 4  \n"), 4);
    }

    /// The gap this slice closes: `GadgetUtils.isValidBlockState`'s first clause. Only a
    /// positive answer refuses; an untagged block, an unknown tag and a tag table that has not
    /// loaded are not refusals.
    #[test]
    fn the_deny_tag_refuses_only_a_positive_answer() {
        assert_eq!(DENY_TAG, "buildinggadgets2:deny");
        assert!(denied(Some(true)), "a tagged block is denied");
        assert!(!denied(Some(false)), "an untagged block is not denied");
        assert!(!denied(None), "an unloaded tag table does not deny");
    }

    /// A tag member is refused by the selection even though every other upstream clause passes
    /// it: `minecraft:piston_head` has destroy speed 1.5 and no fluid, so only the tag can
    /// refuse it (measured in 26.3's own facts; it is one of the carried tag's 45 members).
    #[test]
    fn a_tagged_block_cannot_be_selected() {
        assert!(
            !selectable(Some(true), Some(1.5), None),
            "a block in buildinggadgets2:deny must not be selectable"
        );
    }

    /// The control: the same facts untagged are selectable, so a read that answers `true`
    /// always fails here rather than passing silently.
    #[test]
    fn an_untagged_block_with_a_positive_destroy_speed_is_selectable() {
        assert!(selectable(Some(false), Some(1.5), None));
        assert!(selectable(None, Some(0.2), None), "a bed's own speed");
        assert!(selectable(Some(false), Some(0.0), None));
    }

    /// `getDestroySpeed < 0` is vanilla's unbreakable block, and an unreadable speed refuses.
    #[test]
    fn an_unbreakable_block_cannot_be_selected() {
        assert!(!selectable(Some(false), Some(-1.0), None), "bedrock");
        assert!(!selectable(Some(false), None, None), "no answer");
    }

    /// The fluid clause: the empty fluid and a source are selectable, a flowing fluid is not.
    #[test]
    fn only_a_source_fluid_is_selectable() {
        let empty = FluidAt {
            amount: 0,
            source: false,
        };
        let source = FluidAt {
            amount: 1000,
            source: true,
        };
        let flowing = FluidAt {
            amount: 1000,
            source: false,
        };
        assert!(selectable(Some(false), Some(100.0), Some(empty)));
        assert!(selectable(Some(false), Some(100.0), Some(source)));
        assert!(!selectable(Some(false), Some(100.0), Some(flowing)));
        assert!(selectable(None, Some(100.0), None), "no fluid read");
    }

    /// A vanilla liquid's `level` property says source (0) or flowing (1..=15), the same
    /// reading as the engine's `FluidState::from_block`, for the flowing states the pin's
    /// `state_fluid_state` cannot name; any other block is left to the host's read.
    #[test]
    fn a_vanilla_liquid_state_carries_its_own_source_and_level() {
        assert_eq!(
            state_liquid_fluid("minecraft:water[level=0]"),
            Some(FluidAt {
                amount: 8,
                source: true
            })
        );
        assert_eq!(
            state_liquid_fluid("minecraft:water[level=1]"),
            Some(FluidAt {
                amount: 7,
                source: false
            })
        );
        assert_eq!(
            state_liquid_fluid("minecraft:water[level=7]"),
            Some(FluidAt {
                amount: 1,
                source: false
            })
        );
        assert_eq!(
            state_liquid_fluid("minecraft:water[level=8]"),
            Some(FluidAt {
                amount: 8,
                source: false
            })
        );
        assert_eq!(
            state_liquid_fluid("minecraft:lava[level=3]"),
            Some(FluidAt {
                amount: 5,
                source: false
            })
        );
        assert_eq!(state_liquid_fluid("minecraft:stone"), None);
        assert_eq!(state_liquid_fluid("minecraft:water[level=16]"), None);
        assert_eq!(
            state_liquid_fluid("mod:acid[level=1]"),
            None,
            "a mod fluid keeps the host's own read"
        );
    }

    /// The destination half: a cell whose block is in the tag is never written into, and an
    /// untagged cell is left to the replaceable test.
    #[test]
    fn a_tagged_destination_is_refused() {
        assert!(denied(Some(true)), "a denied destination");
        assert!(!denied(Some(false)), "an ordinary destination");
        assert!(!denied(None), "an unloaded tag table writes as before");
    }

    fn facts(name: &str, values: usize) -> PropertyFacts {
        PropertyFacts {
            name: name.to_owned(),
            values,
        }
    }

    /// Upstream's `DENY_PROPERTIES` (`GadgetUtils.java:53-58`), read property by property. The
    /// eight `age` entries are distinct `IntegerProperty` instances (2, 3, 4, 5, 6, 8, 16 and 26
    /// values), so the value count is part of the identity; every other entry is a single
    /// two-valued property. Orientation properties are not on the list and survive.
    #[test]
    fn the_deny_list_is_upstreams_property_instances() {
        for values in [2, 3, 4, 5, 6, 8, 16, 26] {
            assert!(
                denied_property("age", values),
                "age with {values} values is one of upstream's AGE instances"
            );
        }
        assert!(
            !denied_property("age", 7),
            "a seven-valued age is not a property upstream lists, so it survives"
        );
        for name in [
            "half",
            "waterlogged",
            "lit",
            "has_record",
            "has_book",
            "open",
            "stage",
        ] {
            assert!(denied_property(name, 2), "{name} is a denied boolean/stage");
            assert!(
                !denied_property(name, 3),
                "a three-valued {name} is a different property instance"
            );
        }
        for name in [
            "facing", "axis", "hinge", "powered", "rotation", "shape", "type", "snowy", "distance",
            "north",
        ] {
            assert!(
                !denied_property(name, 2) && !denied_property(name, 4),
                "{name} is kept"
            );
        }
    }

    /// The case the gap line names: a door's `half` and `open` are transient and fall back to
    /// the default state, while `facing` (orientation), `hinge` (which side it swings on) and
    /// `powered` (its signal) are carried over — exactly `cleanBlockState`'s split.
    #[test]
    fn cleaning_a_door_drops_half_and_open_and_keeps_facing_and_hinge() {
        let source =
            "minecraft:oak_door[facing=east,half=upper,hinge=right,open=true,powered=true]";
        let default =
            "minecraft:oak_door[facing=north,half=lower,hinge=left,open=false,powered=false]";
        let definition = [
            facts("facing", 4),
            facts("half", 2),
            facts("hinge", 2),
            facts("open", 2),
            facts("powered", 2),
        ];
        assert_eq!(
            clean_block_state(source, default, &definition).as_deref(),
            Some("minecraft:oak_door[facing=east,half=lower,hinge=right,open=false,powered=true]"),
            "half=upper and open=true are dropped; facing, hinge and powered survive"
        );
    }

    /// A crop's `age` is `AGE_7` (eight values), so it is cleaned to the block's default; the
    /// control is the same rule on a seven-valued `age`, which upstream does not list and the
    /// port therefore keeps — the value count is what tells them apart.
    #[test]
    fn cleaning_a_crop_resets_its_age_and_keeps_a_mods_own() {
        assert_eq!(
            clean_block_state(
                "minecraft:wheat[age=7]",
                "minecraft:wheat[age=0]",
                &[facts("age", 8)]
            )
            .as_deref(),
            Some("minecraft:wheat[age=0]"),
            "a crop's age is transient"
        );
        assert_eq!(
            clean_block_state(
                "mymod:plant[age=6,waterlogged=true]",
                "mymod:plant[age=0,waterlogged=false]",
                &[facts("age", 7), facts("waterlogged", 2)],
            )
            .as_deref(),
            Some("mymod:plant[age=6,waterlogged=false]"),
            "a mod's seven-valued age occupies no upstream instance and survives"
        );
    }

    /// Orientation and shape survive together with the block's own properties, and a state with
    /// no properties is returned as its block id.
    #[test]
    fn cleaning_keeps_orientation_and_shape() {
        let source = "minecraft:oak_stairs[facing=east,half=top,shape=outer_left,waterlogged=true]";
        let default =
            "minecraft:oak_stairs[facing=north,half=bottom,shape=straight,waterlogged=false]";
        let definition = [
            facts("facing", 4),
            facts("half", 2),
            facts("shape", 5),
            facts("waterlogged", 2),
        ];
        assert_eq!(
            clean_block_state(source, default, &definition).as_deref(),
            Some(
                "minecraft:oak_stairs[facing=east,half=bottom,shape=outer_left,waterlogged=false]"
            )
        );
        assert_eq!(
            clean_block_state("minecraft:stone", "minecraft:stone", &[]).as_deref(),
            Some("minecraft:stone")
        );
    }

    /// Text the game did not write, or a source/default pair of different blocks, is refused
    /// rather than half-cleaned; an empty definition (no metadata) carries every property over,
    /// so a missing table can never silently erase the orientation.
    #[test]
    fn cleaning_refuses_malformed_text_and_keeps_everything_without_metadata() {
        assert_eq!(clean_block_state("garbage", "minecraft:stone", &[]), None);
        assert_eq!(
            clean_block_state("minecraft:stone[", "minecraft:stone", &[]),
            None
        );
        assert_eq!(
            clean_block_state("minecraft:dirt", "minecraft:stone", &[]),
            None,
            "a default state of another block cannot be cleaned into"
        );
        assert_eq!(
            clean_block_state(
                "minecraft:oak_door[facing=east,half=upper,hinge=left,open=true,powered=false]",
                "minecraft:oak_door[facing=north,half=lower,hinge=left,open=false,powered=false]",
                &[],
            )
            .as_deref(),
            Some("minecraft:oak_door[facing=east,half=upper,hinge=left,open=true,powered=false]")
        );
    }

    /// The status readout names the stored state string, so the cleaning is observable in game
    /// (a block with no properties still reads as its id alone).
    #[test]
    fn the_status_reply_names_the_stored_state_string() {
        let door = "minecraft:oak_door[facing=east,half=lower,hinge=right,open=false,powered=true]";
        assert_eq!(
            status_reply(Mode::Grid, 5, Some(door), false, Some(full_energy())),
            format!(
                "Building Gadget: mode grid, range 5, block {door}, place-on-top off, \
                 energy 500000/500000, placement held (blocked: no-cancellable-placement)"
            )
        );
    }

    // --- Slice 0.2.7: the destruction gadget's destination plan -----------------------

    #[derive(Clone, Copy)]
    struct CellFacts {
        air: bool,
        destroy_speed: Option<f32>,
        deny_tagged: bool,
        fluid: Option<FluidAt>,
        block_entity: bool,
        state: &'static str,
    }

    impl CellFacts {
        fn stone() -> Self {
            Self {
                air: false,
                destroy_speed: Some(1.5),
                deny_tagged: false,
                fluid: None,
                block_entity: false,
                state: "minecraft:stone",
            }
        }
        fn planks() -> Self {
            Self {
                state: "minecraft:oak_planks",
                ..Self::stone()
            }
        }
        fn chest() -> Self {
            Self {
                block_entity: true,
                state: "minecraft:chest",
                ..Self::stone()
            }
        }
        fn bedrock() -> Self {
            Self {
                air: false,
                destroy_speed: Some(-1.0),
                deny_tagged: false,
                fluid: None,
                block_entity: false,
                state: "minecraft:bedrock",
            }
        }
        fn tagged() -> Self {
            Self {
                air: false,
                destroy_speed: Some(1.5),
                deny_tagged: true,
                fluid: None,
                block_entity: false,
                state: "minecraft:piston_head",
            }
        }
        fn air() -> Self {
            Self {
                air: true,
                destroy_speed: Some(0.0),
                deny_tagged: false,
                fluid: None,
                block_entity: false,
                state: "minecraft:air",
            }
        }
        fn source_water() -> Self {
            Self {
                air: false,
                destroy_speed: Some(100.0),
                deny_tagged: false,
                fluid: Some(FluidAt {
                    amount: 8,
                    source: true,
                }),
                block_entity: false,
                state: "minecraft:water",
            }
        }
        fn flowing_water() -> Self {
            Self {
                air: false,
                destroy_speed: Some(100.0),
                deny_tagged: false,
                fluid: Some(FluidAt {
                    amount: 7,
                    source: false,
                }),
                block_entity: false,
                state: "minecraft:water",
            }
        }
    }

    struct Grid {
        cells: std::collections::BTreeMap<[i32; 3], CellFacts>,
    }

    impl DestroyWorld for Grid {
        fn facts(&mut self, pos: [i32; 3]) -> Option<DestroyFacts> {
            self.cells.get(&pos).map(|fact| DestroyFacts {
                air: fact.air,
                destroy_speed: fact.destroy_speed,
                deny_tagged: Some(fact.deny_tagged),
                fluid: fact.fluid,
                block_entity: fact.block_entity,
            })
        }
    }

    impl ExchangeWorld for Grid {
        fn state_id(&mut self, pos: [i32; 3]) -> Option<String> {
            self.cells.get(&pos).map(|fact| fact.state.to_owned())
        }
    }

    #[test]
    fn destroyable_refuses_air_and_unbreakable_but_takes_stone() {
        assert!(
            !destroyable(DestroyFacts {
                air: CellFacts::air().air,
                destroy_speed: Some(0.0),
                deny_tagged: Some(false),
                fluid: None,
                block_entity: false,
            }),
            "air cannot be destroyed"
        );
        assert!(
            !destroyable(DestroyFacts {
                air: false,
                destroy_speed: Some(-1.0),
                deny_tagged: Some(false),
                fluid: None,
                block_entity: false,
            }),
            "bedrock's -1 destroy speed cannot be destroyed"
        );
        assert!(
            destroyable(DestroyFacts {
                air: false,
                destroy_speed: Some(1.5),
                deny_tagged: Some(false),
                fluid: None,
                block_entity: false,
            }),
            "stone can be destroyed"
        );
    }

    #[test]
    fn a_deny_tag_member_cannot_be_destroyed() {
        assert_eq!(DENY_TAG, "buildinggadgets2:deny");
        assert!(
            !destroyable(DestroyFacts {
                air: false,
                destroy_speed: Some(1.5),
                deny_tagged: Some(true),
                fluid: None,
                block_entity: false,
            }),
            "a tag member is refused even with a positive destroy speed"
        );
        assert!(
            destroyable(DestroyFacts {
                air: false,
                destroy_speed: Some(1.5),
                deny_tagged: Some(false),
                fluid: None,
                block_entity: false,
            }),
            "untagged stone is the control"
        );
        assert!(
            destroyable(DestroyFacts {
                air: false,
                destroy_speed: Some(1.5),
                deny_tagged: None,
                fluid: None,
                block_entity: false,
            }),
            "an unloaded tag table does not refuse"
        );
    }

    #[test]
    fn the_render_block_line_is_blocked_at_this_pin() {
        assert_eq!(NO_RENDER_BLOCK_SURFACE, "no-render-block-surface");
        assert!(
            destroyable(DestroyFacts {
                air: false,
                destroy_speed: Some(1.5),
                deny_tagged: Some(false),
                fluid: None,
                block_entity: false,
            }),
            "the three queryable lines carry the plan while RenderBlock is blocked"
        );
    }

    fn fluid_facts(amount: u32, source: bool) -> DestroyFacts {
        DestroyFacts {
            air: false,
            destroy_speed: Some(100.0),
            deny_tagged: Some(false),
            fluid: Some(FluidAt { amount, source }),
            block_entity: false,
        }
    }

    #[test]
    fn a_flowing_fluid_is_not_a_valid_destination() {
        assert!(
            !valid_destination(fluid_facts(7, false)),
            "flowing water is refused"
        );
        assert!(
            valid_destination(fluid_facts(8, true)),
            "a source is accepted"
        );
        assert!(
            valid_destination(fluid_facts(0, false)),
            "the empty fluid is accepted"
        );
        let unanswered = DestroyFacts {
            fluid: None,
            ..fluid_facts(7, false)
        };
        assert!(
            valid_destination(unanswered),
            "an unanswered fluid read is not a refusal"
        );
        assert!(
            destroyable(fluid_facts(7, false)),
            "the destruction rule has no fluid clause"
        );
    }

    #[test]
    fn a_block_entity_destination_is_not_exchangeable() {
        let chest = DestroyFacts {
            block_entity: true,
            ..fluid_facts(0, false)
        };
        let fuzzy = ExchangeSettings {
            fuzzy: true,
            ..ExchangeSettings::default()
        };
        let compare = ExchangeSettings {
            selected: Some("minecraft:stone"),
            ..fuzzy
        };
        assert!(
            !exchange_valid(chest, Some("minecraft:chest"), None, compare),
            "a chest destination is refused while affect-tiles is off"
        );
        assert!(
            valid_destination(chest),
            "the shared rule alone accepts it - the refusal is the block-entity clause"
        );
        assert!(
            destroyable(chest),
            "the destruction rule has no block-entity clause"
        );
        let tiles = ExchangeSettings {
            affect_tiles: true,
            ..compare
        };
        assert!(
            exchange_valid(chest, Some("minecraft:chest"), None, tiles),
            "with affect-tiles on the chest passes the state clause"
        );
        let stone = Some("minecraft:stone");
        assert!(
            exchange_valid(
                fluid_facts(0, false),
                stone,
                stone,
                ExchangeSettings::default()
            ),
            "a plain stone destination is the control"
        );
    }

    #[test]
    fn the_is_valid_block_state_gadgets_refuse_flowing_water() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::source_water());
        grid.cells.insert([2, 150, 0], CellFacts::flowing_water());
        let kept = vec![[0, 150, 0], [1, 150, 0]];
        // The exchange's equality branch is not what this test measures: fuzzy on
        // compares against the (unset) selection, so the fluid clause decides.
        let fuzzy = ExchangeSettings {
            fuzzy: true,
            ..ExchangeSettings::default()
        };
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, fuzzy),
            kept,
            "exchange"
        );
        assert_eq!(copy_plan(&mut grid, None, [0, 150, 0], 5), kept, "copy");
        assert_eq!(cut_plan(&mut grid, None, [0, 150, 0], 5), kept, "cut");
        assert_eq!(
            destroy_plan(&mut grid, [0, 150, 0], 5),
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "the destruction rule plans flowing water, as upstream"
        );
    }

    #[test]
    fn destroy_plan_counts_only_destroyable_cells() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::tagged());
        grid.cells.insert([2, 150, 0], CellFacts::bedrock());
        grid.cells.insert([-1, 150, 0], CellFacts::stone());
        grid.cells.insert([-2, 150, 0], CellFacts::stone());
        let cells = destroy_plan(&mut grid, [0, 150, 0], 5);
        assert_eq!(
            cells,
            vec![[-2, 150, 0], [-1, 150, 0], [0, 150, 0]],
            "the tag member and the unbreakable block are excluded, two ordinary stones included"
        );
    }

    #[test]
    fn destroy_plan_with_ordinary_stones_includes_both() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([2, 150, 0], CellFacts::stone());
        let cells = destroy_plan(&mut grid, [0, 150, 0], 5);
        assert_eq!(
            cells,
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "the same rig with two ordinary stones includes both"
        );
    }

    #[test]
    fn destroy_reply_and_status_name_the_planned_count() {
        let full = buffer(EnergySpec::DESTRUCTION, 2_000_000);
        assert_eq!(
            destroy_reply(EnergyCap::new(3, full)),
            "Destruction Gadget: planned 3 cells, 0 removed (blocked: no-cancellable-placement)"
        );
        assert_eq!(
            destroy_status_reply(5, Some(3), full),
            "Destruction Gadget: range 5, planned 3 cells, 0 removed, energy 2000000/2000000 (blocked: no-cancellable-placement)"
        );
        let empty = buffer(EnergySpec::DESTRUCTION, 0);
        assert_eq!(
            destroy_status_reply(5, None, empty),
            "Destruction Gadget: range 5, planned 0 cells, 0 removed, energy 0/2000000 (blocked: no-cancellable-placement)"
        );
    }

    // --- Slice 0.2.8: the exchange gadget's destination plan -------------------------

    #[test]
    fn the_exchange_gadget_id_is_the_jars_item_id() {
        assert_eq!(EXCHANGE_GADGET, "buildinggadgets2:gadget_exchanging");
    }

    #[test]
    fn exchange_plan_excludes_the_tag_member_and_the_unbreakable_block() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::tagged());
        grid.cells.insert([2, 150, 0], CellFacts::bedrock());
        grid.cells.insert([-1, 150, 0], CellFacts::stone());
        grid.cells.insert([-2, 150, 0], CellFacts::stone());
        let cells = exchange_plan(&mut grid, [0, 150, 0], 5, ExchangeSettings::default());
        assert_eq!(
            cells,
            vec![[-2, 150, 0], [-1, 150, 0], [0, 150, 0]],
            "the deny-tag piston head and the -1-speed bedrock are excluded, three stones kept"
        );
    }

    #[test]
    fn exchange_plan_with_ordinary_stones_includes_both() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([2, 150, 0], CellFacts::stone());
        let cells = exchange_plan(&mut grid, [0, 150, 0], 5, ExchangeSettings::default());
        assert_eq!(
            cells,
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "the same rig with two ordinary stones includes both"
        );
    }

    #[test]
    fn exchange_plan_skips_air() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::air());
        grid.cells.insert([2, 150, 0], CellFacts::stone());
        let cells = exchange_plan(&mut grid, [0, 150, 0], 5, ExchangeSettings::default());
        assert_eq!(
            cells,
            vec![[0, 150, 0], [2, 150, 0]],
            "air is not a destination"
        );
    }

    #[test]
    fn exchange_plan_refuses_a_block_entity_while_the_other_plans_keep_it() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::chest());
        grid.cells.insert([2, 150, 0], CellFacts::stone());
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, ExchangeSettings::default()),
            vec![[0, 150, 0], [2, 150, 0]],
            "a chest destination is refused by the block-entity clause"
        );
        assert_eq!(
            copy_plan(&mut grid, None, [0, 150, 0], 5),
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "the Copy collection has no block-entity clause"
        );
        assert_eq!(
            cut_plan(&mut grid, None, [0, 150, 0], 5),
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "the Cut collection has no block-entity clause"
        );
        assert_eq!(
            destroy_plan(&mut grid, [0, 150, 0], 5),
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "the destruction plan has no block-entity clause"
        );
    }

    #[test]
    fn fuzzy_off_plans_only_the_crosshair_state() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([2, 150, 0], CellFacts::planks());
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, ExchangeSettings::default()),
            vec![[0, 150, 0], [1, 150, 0]],
            "fuzzy off keeps only destinations whose state equals the clicked crosshair state"
        );
    }

    #[test]
    fn fuzzy_on_skips_the_selected_state() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([2, 150, 0], CellFacts::planks());
        // Upstream's air default for a gadget with no selection never equals a non-air
        // cell, so every destination stays.
        let fuzzy = ExchangeSettings {
            fuzzy: true,
            ..ExchangeSettings::default()
        };
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, fuzzy),
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "fuzzy on with no selection drops nothing"
        );
        // With stone selected, both stones are dropped and the planks stays.
        let selected = ExchangeSettings {
            selected: Some("minecraft:stone"),
            ..fuzzy
        };
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, selected),
            vec![[2, 150, 0]],
            "fuzzy on drops every destination equal to the selected state"
        );
    }

    #[test]
    fn affect_tiles_decides_a_block_entity_destination() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::planks());
        grid.cells.insert([2, 150, 0], CellFacts::chest());
        let fuzzy = ExchangeSettings {
            fuzzy: true,
            selected: Some("minecraft:stone"),
            ..ExchangeSettings::default()
        };
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, fuzzy),
            vec![[1, 150, 0]],
            "a block-entity destination is refused while affect-tiles is off"
        );
        let tiles = ExchangeSettings {
            affect_tiles: true,
            ..fuzzy
        };
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, tiles),
            vec![[1, 150, 0], [2, 150, 0]],
            "with affect-tiles on the chest is planned"
        );
    }

    #[test]
    fn connected_area_keeps_only_the_cells_reachable_from_the_click() {
        let patch = [[0, 150, 0], [0, 150, 1], [1, 150, 0], [1, 150, 1]];
        let mut cells = patch.to_vec();
        cells.push([3, 150, 0]);
        assert_eq!(
            connected_cells(&cells, [0, 150, 0]),
            patch.to_vec(),
            "the detached cell is not reachable through face-adjacent planned cells"
        );
        assert_eq!(
            connected_cells(&[[0, 150, 0], [1, 150, 1]], [0, 150, 0]),
            vec![[0, 150, 0]],
            "a diagonal neighbour is not face-adjacent"
        );
    }

    #[test]
    fn connected_area_needs_the_clicked_cell_in_the_plan() {
        assert_eq!(
            connected_cells(&[[1, 150, 0], [2, 150, 0]], [0, 150, 0]),
            Vec::<[i32; 3]>::new(),
            "upstream starts the walk at the click; not planned there keeps nothing"
        );
        assert_eq!(
            connected_cells(&[], [0, 150, 0]),
            Vec::<[i32; 3]>::new(),
            "an empty plan stays empty"
        );
    }

    #[test]
    fn connected_area_decides_the_exchange_plan() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([0, 150, 1], CellFacts::stone());
        grid.cells.insert([1, 150, 1], CellFacts::stone());
        grid.cells.insert([3, 150, 0], CellFacts::stone());
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, ExchangeSettings::default()),
            vec![
                [0, 150, 0],
                [0, 150, 1],
                [1, 150, 0],
                [1, 150, 1],
                [3, 150, 0]
            ],
            "off: every valid cell"
        );
        let connected = ExchangeSettings {
            connected_area: true,
            ..ExchangeSettings::default()
        };
        assert_eq!(
            exchange_plan(&mut grid, [0, 150, 0], 5, connected),
            vec![[0, 150, 0], [0, 150, 1], [1, 150, 0], [1, 150, 1]],
            "on: only the cells connected to the click"
        );
    }

    // --- The anchor (upstream's ANCHOR_POS / ANCHOR_LIST) ------------------------------

    #[test]
    fn the_anchor_stores_the_plan_relative_to_its_position() {
        let anchor = anchor_from_plan(
            [0, 150, 0],
            south(),
            &[[0, 150, 0], [1, 150, 0], [2, 150, 0]],
        );
        assert_eq!(
            anchor,
            Anchor {
                pos: [0, 150, 0],
                cells: vec![[0, 0, 0], [1, 0, 0], [2, 0, 0]],
                side: Some(south()),
            },
            "the anchor list is the plan relative to the anchor block, with the hit side"
        );
        assert_eq!(
            anchored_cells(&anchor),
            Some(vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]]),
            "reading it back restores the plan at the anchor position"
        );
    }

    #[test]
    fn the_anchor_stores_the_hit_side() {
        let anchor = anchor_from_plan([0, 150, 0], north(), &[]);
        assert_eq!(
            anchor.side,
            Some(north()),
            "PacketAnchor stores the hit side beside the position"
        );
    }

    #[test]
    fn the_anchor_cells_are_restored_at_the_anchor_position() {
        let anchor = Anchor {
            pos: [5, 150, -3],
            cells: vec![[0, 0, 0], [1, 0, 0]],
            side: None,
        };
        assert_eq!(
            anchored_cells(&anchor),
            Some(vec![[5, 150, -3], [6, 150, -3]]),
            "the saved cells are offsets from the anchor, not the old click"
        );
    }

    #[test]
    fn an_empty_anchor_list_has_no_saved_plan() {
        let anchor = Anchor {
            pos: [0, 150, 0],
            cells: Vec::new(),
            side: Some(south()),
        };
        assert_eq!(
            anchored_cells(&anchor),
            None,
            "an empty list falls back to the world plan"
        );
    }

    #[test]
    fn the_plan_is_centred_on_the_anchor_when_one_is_set() {
        let anchor = Anchor {
            pos: [4, 150, 0],
            cells: Vec::new(),
            side: Some(south()),
        };
        assert_eq!(
            plan_base(Some(&anchor), [0, 150, 0]),
            [4, 150, 0],
            "BaseGadget.getHitPos hands the mode the anchor's position"
        );
        assert_eq!(
            plan_base(None, [0, 150, 0]),
            [0, 150, 0],
            "without an anchor the click is the plan's position"
        );
    }

    #[test]
    fn a_saved_anchor_list_is_the_plan() {
        let mut world = TestWorld::new();
        world.block(clicked());
        let request = request(south(), north(), false, 5);
        let saved = [[4, 150, 0], [5, 150, 0]];
        assert_eq!(
            plan_anchored(
                &mut world,
                Mode::HorizontalRow,
                &request,
                Some(saved.as_slice())
            ),
            saved.to_vec(),
            "BaseMode.collect returns the saved cells without scanning the world"
        );
        assert_ne!(
            plan(&mut world, Mode::HorizontalRow, &request),
            saved.to_vec(),
            "the world plan differs, so the assertion above can fail"
        );
        assert_eq!(
            build_from(
                &mut world,
                Mode::HorizontalRow,
                &request,
                Some(saved.as_slice()),
                full_energy()
            ),
            held(2, 2),
            "the saved list goes through the same buffer cap and hold"
        );
        assert_eq!(
            build_from(
                &mut world,
                Mode::HorizontalRow,
                &request,
                None,
                full_energy()
            ),
            build(&mut world, Mode::HorizontalRow, &request, full_energy()),
            "without an anchor the click is the ordinary build"
        );
    }

    #[test]
    fn the_destruction_plan_is_centred_on_the_anchor() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        for x in 0..=2 {
            grid.cells.insert([x, 150, 0], CellFacts::stone());
        }
        grid.cells.insert([8, 150, 0], CellFacts::stone());
        grid.cells.insert([9, 150, 0], CellFacts::stone());
        let anchor = Anchor {
            pos: [0, 150, 0],
            cells: Vec::new(),
            side: Some(south()),
        };
        assert_eq!(
            destroy_plan(&mut grid, plan_base(Some(&anchor), [8, 150, 0]), 5),
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "GadgetDestruction.onAction starts its area at getHitPos"
        );
        assert_eq!(
            destroy_plan(&mut grid, plan_base(None, [8, 150, 0]), 5),
            vec![[8, 150, 0], [9, 150, 0]],
            "without an anchor the same click plans the world around the click"
        );
    }

    #[test]
    fn the_copy_plan_is_centred_on_the_anchor() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        for x in 0..=2 {
            grid.cells.insert([x, 150, 0], CellFacts::stone());
        }
        grid.cells.insert([8, 150, 0], CellFacts::stone());
        let anchor = Anchor {
            pos: [0, 150, 0],
            cells: Vec::new(),
            side: Some(south()),
        };
        assert_eq!(
            copy_plan(&mut grid, Some(&anchor), [8, 150, 0], 1),
            vec![[0, 150, 0], [1, 150, 0]],
            "Copy.collectWorld starts at BaseGadget.getHitPos: the anchor's block, not the click"
        );
        assert_eq!(
            copy_plan(&mut grid, None, [8, 150, 0], 1),
            vec![[8, 150, 0]],
            "without an anchor the same click collects the world around the click"
        );
    }

    #[test]
    fn the_copy_plan_replays_the_anchor_list() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        // Two stones stand at the anchor and one at the click: a world scan at the
        // anchor would collect 2, the saved list has 3.
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([8, 150, 0], CellFacts::stone());
        let anchor = Anchor {
            pos: [0, 150, 0],
            cells: vec![[0, 0, 0], [1, 0, 0], [2, 0, 0]],
            side: Some(south()),
        };
        assert_eq!(
            copy_plan(&mut grid, Some(&anchor), [8, 150, 0], 1),
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "BaseMode.collect returns the saved cells: the world is not scanned"
        );
        assert_eq!(
            copy_plan(&mut grid, None, [8, 150, 0], 1),
            vec![[8, 150, 0]],
            "without an anchor the same click collects the world around the click"
        );
    }

    #[test]
    fn the_cut_plan_replays_the_anchor_list() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([8, 150, 0], CellFacts::stone());
        let anchor = Anchor {
            pos: [0, 150, 0],
            cells: vec![[0, 0, 0], [1, 0, 0], [2, 0, 0]],
            side: Some(south()),
        };
        assert_eq!(
            cut_plan(&mut grid, Some(&anchor), [8, 150, 0], 1),
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "BaseMode.collect returns the saved cells: the world is not scanned"
        );
        assert_eq!(
            cut_plan(&mut grid, None, [8, 150, 0], 1),
            vec![[8, 150, 0]],
            "without an anchor the same click cuts the world around the click"
        );
    }

    #[test]
    fn the_cut_plan_is_centred_on_the_anchor() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        for x in 0..=2 {
            grid.cells.insert([x, 150, 0], CellFacts::stone());
        }
        grid.cells.insert([8, 150, 0], CellFacts::stone());
        let anchor = Anchor {
            pos: [0, 150, 0],
            cells: Vec::new(),
            side: Some(south()),
        };
        assert_eq!(
            cut_plan(&mut grid, Some(&anchor), [8, 150, 0], 1),
            vec![[0, 150, 0], [1, 150, 0]],
            "GadgetCutPaste.cutAndStore starts at BaseGadget.getHitPos: the anchor's block, not the click"
        );
        assert_eq!(
            cut_plan(&mut grid, None, [8, 150, 0], 1),
            vec![[8, 150, 0]],
            "without an anchor the same click cuts the world around the click"
        );
    }

    #[test]
    fn the_exchange_plan_reads_the_crosshair_while_centred_on_the_anchor() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([4, 150, 0], CellFacts::planks());
        // fuzzy off: a destination must equal the block under the crosshair, which stays the
        // actually clicked block even when the plan is centred on the anchor.
        assert_eq!(
            exchange_plan_at(
                &mut grid,
                [4, 150, 0],
                [0, 150, 0],
                5,
                ExchangeSettings::default()
            ),
            vec![[0, 150, 0]],
            "the stone at the click matches; the planks at the anchor do not"
        );
        assert_eq!(
            exchange_plan(&mut grid, [4, 150, 0], 5, ExchangeSettings::default()),
            vec![[4, 150, 0]],
            "with no anchor the crosshair is the plan's own centre"
        );
    }

    #[test]
    fn anchor_commands_parse() {
        assert_eq!(
            parse_command("buildinggadgets2 anchor save"),
            Some(GadgetCommand::AnchorSave)
        );
        assert_eq!(
            parse_command("buildinggadgets2 anchor clear"),
            Some(GadgetCommand::AnchorClear)
        );
        assert_eq!(
            parse_command("buildinggadgets2 anchor"),
            Some(GadgetCommand::Invalid),
            "the anchor command needs its direction"
        );
        assert_eq!(
            parse_command("buildinggadgets2 anchor bogus"),
            Some(GadgetCommand::Invalid)
        );
        assert_eq!(
            parse_command("buildinggadgets2 anchor save now"),
            Some(GadgetCommand::Invalid)
        );
    }

    #[test]
    fn exchange_reply_names_the_planned_count_and_the_hold() {
        let full = buffer(EnergySpec::EXCHANGING, 500_000);
        assert_eq!(
            exchange_reply(EnergyCap::new(3, full)),
            "Exchanging Gadget: planned 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)"
        );
        assert_eq!(
            exchange_reply(EnergyCap::new(1, full)),
            "Exchanging Gadget: planned 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)"
        );
    }

    #[test]
    fn exchange_status_reply_names_the_range_the_plan_and_the_buffer() {
        let full = buffer(EnergySpec::EXCHANGING, 500_000);
        assert_eq!(
            exchange_status_reply(5, Some(3), full),
            "Exchanging Gadget: range 5, planned 3 cells, 0 placed, 0 removed, energy 500000/500000 (blocked: no-cancellable-placement)"
        );
        let empty = buffer(EnergySpec::EXCHANGING, 0);
        assert_eq!(
            exchange_status_reply(5, None, empty),
            "Exchanging Gadget: range 5, planned 0 cells, 0 placed, 0 removed, energy 0/500000 (blocked: no-cancellable-placement)"
        );
    }

    // --- Slice 0.2.9: the Copy/Paste gadget's destination plan ------------------------

    #[test]
    fn the_copy_gadget_id_is_the_jars_item_id() {
        assert_eq!(COPY_GADGET, "buildinggadgets2:gadget_copy_paste");
    }

    #[test]
    fn copy_plan_excludes_the_tag_member_and_the_unbreakable_block() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::tagged());
        grid.cells.insert([2, 150, 0], CellFacts::bedrock());
        grid.cells.insert([-1, 150, 0], CellFacts::stone());
        grid.cells.insert([-2, 150, 0], CellFacts::stone());
        let cells = copy_plan(&mut grid, None, [0, 150, 0], 5);
        assert_eq!(
            cells,
            vec![[-2, 150, 0], [-1, 150, 0], [0, 150, 0]],
            "the deny-tag piston head and the -1-speed bedrock are excluded, three stones kept"
        );
    }

    #[test]
    fn copy_plan_with_ordinary_stones_includes_both() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([2, 150, 0], CellFacts::stone());
        let cells = copy_plan(&mut grid, None, [0, 150, 0], 5);
        assert_eq!(
            cells,
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "the same rig with two ordinary stones includes both"
        );
    }

    #[test]
    fn copy_plan_skips_air() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::air());
        grid.cells.insert([2, 150, 0], CellFacts::stone());
        let cells = copy_plan(&mut grid, None, [0, 150, 0], 5);
        assert_eq!(
            cells,
            vec![[0, 150, 0], [2, 150, 0]],
            "air is not a collected destination"
        );
    }

    #[test]
    fn copy_reply_names_the_count_and_the_hold() {
        assert_eq!(
            copy_reply(3),
            "Copy Paste Gadget: copied 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)"
        );
        assert_eq!(
            copy_reply(1),
            "Copy Paste Gadget: copied 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)"
        );
    }

    #[test]
    fn copy_status_reply_names_the_range_the_plan_and_the_buffer() {
        let full = buffer(EnergySpec::COPY_PASTE, 1_000_000);
        assert_eq!(
            copy_status_reply(5, Some(3), full),
            "Copy Paste Gadget: range 5, copied 3 cells, 0 placed, 0 removed, energy 1000000/1000000 (blocked: no-cancellable-placement)"
        );
        let empty = buffer(EnergySpec::COPY_PASTE, 0);
        assert_eq!(
            copy_status_reply(5, None, empty),
            "Copy Paste Gadget: range 5, copied 0 cells, 0 placed, 0 removed, energy 0/1000000 (blocked: no-cancellable-placement)"
        );
    }

    // --- Slice 0.2.10: the Cut/Paste gadget's collection plan ------------------------

    #[test]
    fn the_cut_gadget_id_is_the_jars_item_id() {
        assert_eq!(CUT_GADGET, "buildinggadgets2:gadget_cut_paste");
    }

    #[test]
    fn cut_plan_excludes_the_tag_member_and_the_unbreakable_block() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::tagged());
        grid.cells.insert([2, 150, 0], CellFacts::bedrock());
        grid.cells.insert([-1, 150, 0], CellFacts::stone());
        grid.cells.insert([-2, 150, 0], CellFacts::stone());
        let cells = cut_plan(&mut grid, None, [0, 150, 0], 5);
        assert_eq!(
            cells,
            vec![[-2, 150, 0], [-1, 150, 0], [0, 150, 0]],
            "the deny-tag piston head and the -1-speed bedrock are excluded, three stones kept"
        );
    }

    #[test]
    fn cut_plan_with_ordinary_stones_includes_both() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::stone());
        grid.cells.insert([2, 150, 0], CellFacts::stone());
        let cells = cut_plan(&mut grid, None, [0, 150, 0], 5);
        assert_eq!(
            cells,
            vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
            "the same rig with two ordinary stones includes both"
        );
    }

    #[test]
    fn cut_plan_skips_air() {
        let mut grid = Grid {
            cells: std::collections::BTreeMap::new(),
        };
        grid.cells.insert([0, 150, 0], CellFacts::stone());
        grid.cells.insert([1, 150, 0], CellFacts::air());
        grid.cells.insert([2, 150, 0], CellFacts::stone());
        let cells = cut_plan(&mut grid, None, [0, 150, 0], 5);
        assert_eq!(
            cells,
            vec![[0, 150, 0], [2, 150, 0]],
            "air is not a collected destination"
        );
    }

    #[test]
    fn cut_reply_names_the_count_and_the_hold() {
        let full = buffer(EnergySpec::CUT_PASTE, 5_000_000);
        assert_eq!(
            cut_reply(EnergyCap::new(3, full)),
            "Cut Paste Gadget: cut 3 cells, 0 placed, 0 removed (blocked: no-cancellable-placement)"
        );
        assert_eq!(
            cut_reply(EnergyCap::new(1, full)),
            "Cut Paste Gadget: cut 1 cell, 0 placed, 0 removed (blocked: no-cancellable-placement)"
        );
    }

    #[test]
    fn cut_status_reply_names_the_range_the_plan_and_the_buffer() {
        let full = buffer(EnergySpec::CUT_PASTE, 5_000_000);
        assert_eq!(
            cut_status_reply(5, Some(3), full),
            "Cut Paste Gadget: range 5, cut 3 cells, 0 placed, 0 removed, energy 5000000/5000000 (blocked: no-cancellable-placement)"
        );
        let empty = buffer(EnergySpec::CUT_PASTE, 0);
        assert_eq!(
            cut_status_reply(5, None, empty),
            "Cut Paste Gadget: range 5, cut 0 cells, 0 placed, 0 removed, energy 0/5000000 (blocked: no-cancellable-placement)"
        );
    }

    #[test]
    fn the_template_manager_admits_upstreams_items_per_slot() {
        use TemplateStackKind::*;
        // Slot 0: only the two gadgets whose stored list the manager saves or loads.
        assert!(template_slot_accepts(TEMPLATE_GADGET_SLOT, CopyOrCutGadget));
        for refused in [Paper, Template, Redprint, Other] {
            assert!(
                !template_slot_accepts(TEMPLATE_GADGET_SLOT, refused),
                "{refused:?} must not enter the gadget slot"
            );
        }
        // Slot 1: the three things a template is written to or read from.
        for accepted in [Paper, Template, Redprint] {
            assert!(
                template_slot_accepts(TEMPLATE_STORAGE_SLOT, accepted),
                "{accepted:?} must enter the storage slot"
            );
        }
        for refused in [CopyOrCutGadget, Other] {
            assert!(
                !template_slot_accepts(TEMPLATE_STORAGE_SLOT, refused),
                "{refused:?} must not enter the storage slot"
            );
        }
        // No third slot exists.
        assert!(!template_slot_accepts(TEMPLATE_SLOTS, Paper));
    }

    #[test]
    fn the_template_manager_screen_lays_out_its_two_slots() {
        assert_eq!(
            template_screen_slots(),
            vec![Some([132.0, 18.0]), Some([132.0, 63.0])]
        );
        assert_eq!(template_screen_slots().len(), TEMPLATE_SLOTS);
    }

    #[test]
    fn a_placed_template_manager_faces_away_from_the_player() {
        for player_facing in [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]] {
            let facing = placed_facing(player_facing);
            assert_eq!(
                facing,
                [-player_facing[0], 0, -player_facing[2]],
                "the front turns toward the player"
            );
            assert!(
                facing_name(facing).is_some(),
                "{facing:?} must be one of the block's horizontal facing values"
            );
        }
        assert_eq!(
            placed_facing([0, 0, 1]),
            [0, 0, -1],
            "a south-facing player"
        );
    }

    #[test]
    fn the_facing_property_names_the_four_horizontal_directions() {
        assert_eq!(facing_name([0, 0, -1]), Some("north"));
        assert_eq!(facing_name([0, 0, 1]), Some("south"));
        assert_eq!(facing_name([1, 0, 0]), Some("east"));
        assert_eq!(facing_name([-1, 0, 0]), Some("west"));
        assert_eq!(facing_name([0, 1, 0]), None, "the property has no up");
        assert_eq!(facing_name([0, 0, 0]), None);
    }

    // --- 0.2.14: the manager's template save/load through its two slots ---

    fn payload_with_uuid(uuid: u128, name: &str, cells: i32) -> TemplatePayload {
        TemplatePayload {
            uuid,
            name: name.to_owned(),
            cells: (0..cells).map(|x| [x, 150, 0]).collect(),
        }
    }

    /// A payload whose UUID is derived from its name, so distinct names are
    /// distinct stacks and re-using a name re-uses its stack.
    fn template_payload(name: &str, cells: i32) -> TemplatePayload {
        let uuid = name
            .bytes()
            .fold(1u128, |acc, byte| (acc << 8) ^ u128::from(byte));
        payload_with_uuid(uuid, name, cells)
    }

    #[test]
    fn the_look_vector_follows_vanillas_yaw_and_pitch() {
        let round = |v: [f64; 3]| v.map(|n| (n * 1000.0).round() / 1000.0);
        assert_eq!(
            round(look_vector(0.0, 0.0)),
            [0.0, 0.0, 1.0],
            "yaw 0 is south"
        );
        assert_eq!(
            round(look_vector(90.0, 0.0)),
            [-1.0, 0.0, 0.0],
            "yaw 90 is west"
        );
        assert_eq!(
            round(look_vector(180.0, 0.0)),
            [0.0, 0.0, -1.0],
            "yaw 180 is north"
        );
        assert_eq!(
            round(look_vector(270.0, 0.0)),
            [1.0, 0.0, 0.0],
            "yaw 270 is east"
        );
        assert_eq!(
            round(look_vector(0.0, 90.0)),
            [0.0, -1.0, 0.0],
            "a positive pitch looks down"
        );
        assert_eq!(
            round(look_vector(0.0, -90.0)),
            [0.0, 1.0, 0.0],
            "a negative pitch looks up"
        );
    }

    #[test]
    fn the_clip_end_is_the_eye_plus_the_reach_along_the_look() {
        assert_eq!(
            clip_end([0.5, 151.62, 7.5], [0.0, 0.0, -1.0], TEMPLATE_REACH),
            [0.5, 151.62, 2.5],
            "a player at z=7 looking north reaches z=2.5"
        );
    }

    #[test]
    fn saving_paper_turns_it_into_a_template_with_the_gadgets_plan() {
        let plan = [[0, 150, 0], [1, 150, 0], [2, 150, 0]];
        assert_eq!(
            template_step(
                &TemplateCommand::Save("rig".to_owned()),
                TemplateGadget::Copy,
                Some(&plan),
                TemplateStorage::Paper,
                None,
                &RedprintStore::default(),
            ),
            TemplateOutcome::Store {
                // Paper carries no stack UUID: a new template item starts at 0
                // (the redprint store is the only consumer of the identity).
                payload: payload_with_uuid(0, "rig", 3),
                replace_with_template: true,
                register_redprint: false,
            }
        );
    }

    #[test]
    fn saving_over_a_template_keeps_its_item() {
        let plan = [[0, 150, 0]];
        let stored = template_payload("old", 2);
        assert_eq!(
            template_step(
                &TemplateCommand::Save("new".to_owned()),
                TemplateGadget::Cut,
                Some(&plan),
                TemplateStorage::Template,
                Some(&stored),
                &RedprintStore::default(),
            ),
            TemplateOutcome::Store {
                // The item stays; so does its stack UUID.
                payload: payload_with_uuid(stored.uuid, "new", 1),
                replace_with_template: false,
                register_redprint: false,
            }
        );
    }

    #[test]
    fn saving_needs_a_plan_and_a_valid_slot() {
        let command = TemplateCommand::Save("rig".to_owned());
        assert!(matches!(
            template_step(
                &command,
                TemplateGadget::Copy,
                None,
                TemplateStorage::Paper,
                None,
                &RedprintStore::default(),
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("no plan")
        ));
        let empty: [[i32; 3]; 0] = [];
        assert!(matches!(
            template_step(
                &command,
                TemplateGadget::Copy,
                Some(&empty),
                TemplateStorage::Paper,
                None,
                &RedprintStore::default(),
            ),
            TemplateOutcome::Refuse(_)
        ));
        let plan = [[0, 150, 0]];
        assert!(matches!(
            template_step(
                &command,
                TemplateGadget::Copy,
                Some(&plan),
                TemplateStorage::Other,
                None,
                &RedprintStore::default(),
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("slot 1")
        ));
    }

    #[test]
    fn loading_a_template_writes_its_cells_into_the_gadgets_plan() {
        let stored = template_payload("rig", 3);
        assert_eq!(
            template_step(
                &TemplateCommand::Load("rig".to_owned()),
                TemplateGadget::Copy,
                None,
                TemplateStorage::Template,
                Some(&stored),
                &RedprintStore::default(),
            ),
            TemplateOutcome::Load {
                payload: template_payload("rig", 3)
            }
        );
    }

    #[test]
    fn loading_checks_the_name_the_payload_and_the_gadget() {
        let stored = template_payload("rig", 3);
        let load = |name: &str| TemplateCommand::Load(name.to_owned());
        assert!(matches!(
            template_step(
                &load("other"),
                TemplateGadget::Copy,
                None,
                TemplateStorage::Template,
                Some(&stored),
                &RedprintStore::default(),
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("no template named other")
        ));
        assert!(matches!(
            template_step(
                &load("rig"),
                TemplateGadget::Copy,
                None,
                TemplateStorage::Paper,
                None,
                &RedprintStore::default(),
            ),
            TemplateOutcome::Refuse(_)
        ));
        assert!(matches!(
            template_step(
                &load("rig"),
                TemplateGadget::Copy,
                None,
                TemplateStorage::Template,
                None,
                &RedprintStore::default(),
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("empty")
        ));
        assert!(matches!(
            template_step(
                &load("rig"),
                TemplateGadget::None,
                None,
                TemplateStorage::Template,
                Some(&stored),
                &RedprintStore::default(),
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("slot 0")
        ));
    }

    #[test]
    fn a_redprint_loads_only_onto_cut_paste_and_cut_paste_only_from_a_redprint() {
        let stored = template_payload("rig", 3);
        let mut world = RedprintStore::default();
        world.register(stored.clone());
        let load = TemplateCommand::Load("rig".to_owned());
        assert!(matches!(
            template_step(
                &load,
                TemplateGadget::Copy,
                None,
                TemplateStorage::Redprint,
                Some(&stored),
                &world
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("redprint")
        ));
        assert_eq!(
            template_step(
                &load,
                TemplateGadget::Cut,
                None,
                TemplateStorage::Redprint,
                Some(&stored),
                &world
            ),
            TemplateOutcome::Load {
                payload: template_payload("rig", 3)
            }
        );
        assert!(matches!(
            template_step(
                &load,
                TemplateGadget::Cut,
                None,
                TemplateStorage::Template,
                Some(&stored),
                &world
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("Cut Paste")
        ));
    }

    #[test]
    fn listing_names_what_slot_1_holds() {
        let stored = template_payload("rig", 3);
        assert_eq!(
            template_step(
                &TemplateCommand::List,
                TemplateGadget::None,
                None,
                TemplateStorage::Template,
                Some(&stored),
                &RedprintStore::default(),
            ),
            TemplateOutcome::List(Some(template_payload("rig", 3)))
        );
        assert_eq!(
            template_step(
                &TemplateCommand::List,
                TemplateGadget::None,
                None,
                TemplateStorage::Paper,
                None,
                &RedprintStore::default(),
            ),
            TemplateOutcome::List(None)
        );
    }

    #[test]
    fn the_template_command_grammar() {
        assert_eq!(
            parse_command("buildinggadgets2 template save rig"),
            Some(GadgetCommand::Template(TemplateCommand::Save(
                "rig".to_owned()
            )))
        );
        assert_eq!(
            parse_command("/buildinggadgets2 template load rig"),
            Some(GadgetCommand::Template(TemplateCommand::Load(
                "rig".to_owned()
            )))
        );
        assert_eq!(
            parse_command("buildinggadgets2 template list"),
            Some(GadgetCommand::Template(TemplateCommand::List))
        );
        for malformed in [
            "buildinggadgets2 template",
            "buildinggadgets2 template save",
            "buildinggadgets2 template list rig",
            "buildinggadgets2 template frobnicate rig",
            "buildinggadgets2 template save two words",
            "buildinggadgets2 template save bad/name",
        ] {
            assert_eq!(
                parse_command(malformed),
                Some(GadgetCommand::Invalid),
                "{malformed}"
            );
        }
    }

    #[test]
    fn the_template_replies_name_the_payload() {
        let stored = template_payload("rig", 3);
        assert_eq!(
            template_saved_reply(&stored),
            "Template saved: rig (3 cells)"
        );
        assert_eq!(
            template_loaded_reply(&stored),
            "Template loaded: rig (3 cells)"
        );
        assert_eq!(
            template_list_reply(Some(&stored)),
            "Template: rig (3 cells)"
        );
        assert_eq!(
            template_list_reply(None),
            "Template Manager: no template in slot 1"
        );
        // One cell reads as a singular, as the plan replies do.
        let one = template_payload("rig", 1);
        assert_eq!(template_saved_reply(&one), "Template saved: rig (1 cell)");
        assert_eq!(template_loaded_reply(&one), "Template loaded: rig (1 cell)");
        assert_eq!(template_list_reply(Some(&one)), "Template: rig (1 cell)");
    }

    // --- 0.2.15: the redprint world store ---

    #[test]
    fn the_redprint_store_registers_unique_names() {
        let mut store = RedprintStore::default();
        assert!(store.is_empty());
        assert!(store.register(template_payload("rig", 3)));
        assert_eq!(store.len(), 1);
        assert!(store.contains("rig"));
        assert_eq!(store.get("rig"), Some(&template_payload("rig", 3)));
        // Upstream's addToRedprints refuses a name it already holds...
        assert!(!store.register(payload_with_uuid(99, "rig", 1)));
        // ...and a UUID it already holds: a BiMap keys and values are unique.
        assert!(!store.register(payload_with_uuid(
            template_payload("rig", 3).uuid,
            "other",
            1
        )));
        assert_eq!(
            store.get("rig"),
            Some(&template_payload("rig", 3)),
            "the first payload is kept"
        );
        assert!(
            !store.contains("other"),
            "the refused name is not registered"
        );
        assert!(store.register(template_payload("other", 1)));
        assert_eq!(
            store.names(),
            vec!["other".to_owned(), "rig".to_owned()],
            "sorted"
        );
    }

    #[test]
    fn removing_a_redprint_drops_its_payload() {
        let mut store = RedprintStore::default();
        store.register(template_payload("rig", 3));
        assert_eq!(store.remove("rig"), Some(template_payload("rig", 3)));
        assert!(!store.contains("rig"));
        assert!(
            !store.contains_uuid(template_payload("rig", 3).uuid),
            "the UUID side is dropped with the name"
        );
        assert_eq!(store.remove("rig"), None);
    }

    #[test]
    fn the_redprint_command_grammar() {
        assert_eq!(
            parse_command("buildinggadgets2 redprint list"),
            Some(GadgetCommand::Redprint(RedprintCommand::List))
        );
        assert_eq!(
            parse_command("/buildinggadgets2 redprint remove a"),
            Some(GadgetCommand::Redprint(RedprintCommand::Remove(
                "a".to_owned()
            )))
        );
        assert_eq!(
            parse_command("buildinggadgets2 redprint give b Steve"),
            Some(GadgetCommand::Redprint(RedprintCommand::Give {
                name: "b".to_owned(),
                target: "Steve".to_owned(),
            }))
        );
        for malformed in [
            "buildinggadgets2 redprint",
            "buildinggadgets2 redprint list a",
            "buildinggadgets2 redprint remove",
            "buildinggadgets2 redprint give b",
            "buildinggadgets2 redprint give two words more",
            "buildinggadgets2 redprint save a",
            "buildinggadgets2 redprint remove bad/name",
        ] {
            assert_eq!(
                parse_command(malformed),
                Some(GadgetCommand::Invalid),
                "{malformed}"
            );
        }
    }

    #[test]
    fn redprint_step_lists_removes_and_gives() {
        let mut store = RedprintStore::default();
        store.register(template_payload("a", 3));
        store.register(template_payload("b", 3));
        assert_eq!(
            redprint_step(&RedprintCommand::List, &mut store),
            RedprintOutcome::List(vec!["a".to_owned(), "b".to_owned()])
        );
        assert_eq!(
            redprint_step(
                &RedprintCommand::Give {
                    name: "b".to_owned(),
                    target: "Steve".to_owned(),
                },
                &mut store
            ),
            RedprintOutcome::Give(template_payload("b", 3))
        );
        assert_eq!(
            redprint_step(
                &RedprintCommand::Give {
                    name: "missing".to_owned(),
                    target: "Steve".to_owned(),
                },
                &mut store
            ),
            RedprintOutcome::GiveFailed("missing".to_owned())
        );
        assert_eq!(
            redprint_step(&RedprintCommand::Remove("a".to_owned()), &mut store),
            RedprintOutcome::Removed(template_payload("a", 3))
        );
        assert!(!store.contains("a"), "remove drops the entry");
        assert_eq!(
            redprint_step(&RedprintCommand::Remove("a".to_owned()), &mut store),
            RedprintOutcome::RemoveFailed("a".to_owned())
        );
        assert_eq!(
            redprint_step(&RedprintCommand::List, &mut store),
            RedprintOutcome::List(vec!["b".to_owned()])
        );
    }

    #[test]
    fn the_redprint_replies_name_the_store() {
        assert_eq!(
            redprint_list_reply(&["a".to_owned(), "b".to_owned()]),
            "Redprints: a, b"
        );
        assert_eq!(redprint_list_reply(&[]), "Redprints: none");
        assert_eq!(
            redprint_removed_reply("a"),
            "Successfully deleted redprint: a"
        );
        assert_eq!(
            redprint_remove_failed_reply("a"),
            "Failed to delete redprint: a"
        );
        assert_eq!(
            redprint_given_reply(&template_payload("b", 3)),
            "Redprint given: b (3 cells)"
        );
        assert_eq!(
            redprint_give_failed_reply("b", "Steve"),
            "Failed to give redprint b to Steve"
        );
        assert_eq!(
            NAME_ALREADY_EXISTS,
            "This name is already in use, either delete it with commands or give a new name."
        );
    }

    #[test]
    fn saving_a_redprint_registers_its_name_and_refuses_a_duplicate() {
        let plan = [[0, 150, 0], [1, 150, 0], [2, 150, 0]];
        let save = TemplateCommand::Save("rig".to_owned());
        let empty = RedprintStore::default();
        assert_eq!(
            template_step(
                &save,
                TemplateGadget::Copy,
                Some(&plan),
                TemplateStorage::Redprint,
                None,
                &empty
            ),
            TemplateOutcome::Store {
                payload: payload_with_uuid(empty.fresh_uuid(), "rig", 3),
                replace_with_template: false,
                register_redprint: true,
            }
        );
        // A template item is not the world store's.
        assert_eq!(
            template_step(
                &save,
                TemplateGadget::Copy,
                Some(&plan),
                TemplateStorage::Template,
                None,
                &empty
            ),
            TemplateOutcome::Store {
                payload: payload_with_uuid(0, "rig", 3),
                replace_with_template: false,
                register_redprint: false,
            }
        );
        let mut taken = RedprintStore::default();
        taken.register(template_payload("rig", 1));
        assert_eq!(
            template_step(
                &save,
                TemplateGadget::Copy,
                Some(&plan),
                TemplateStorage::Redprint,
                None,
                &taken
            ),
            TemplateOutcome::Refuse(NAME_ALREADY_EXISTS.to_owned())
        );
    }

    #[test]
    fn the_same_redprint_item_cannot_be_saved_twice() {
        let plan = [[0, 150, 0], [1, 150, 0], [2, 150, 0]];
        let mut store = RedprintStore::default();
        let saved = payload_with_uuid(7, "a", 3);
        assert!(store.register(saved.clone()));
        // The same stack re-saved as b: its UUID is in the BiMap, so upstream refuses.
        assert_eq!(
            template_step(
                &TemplateCommand::Save("b".to_owned()),
                TemplateGadget::Copy,
                Some(&plan),
                TemplateStorage::Redprint,
                Some(&saved),
                &store
            ),
            TemplateOutcome::Refuse(NAME_ALREADY_EXISTS.to_owned())
        );
        // Another stack under a used name is refused too.
        assert_eq!(
            template_step(
                &TemplateCommand::Save("a".to_owned()),
                TemplateGadget::Copy,
                Some(&plan),
                TemplateStorage::Redprint,
                Some(&payload_with_uuid(8, "x", 3)),
                &store
            ),
            TemplateOutcome::Refuse(NAME_ALREADY_EXISTS.to_owned())
        );
        // A fresh stack under a fresh name is stored, carrying its own UUID.
        assert_eq!(
            template_step(
                &TemplateCommand::Save("b".to_owned()),
                TemplateGadget::Copy,
                Some(&plan),
                TemplateStorage::Redprint,
                Some(&payload_with_uuid(8, "x", 3)),
                &store
            ),
            TemplateOutcome::Store {
                payload: payload_with_uuid(8, "b", 3),
                replace_with_template: false,
                register_redprint: true,
            }
        );
    }

    #[test]
    fn loading_a_redprint_reads_the_world_store() {
        let mut store = RedprintStore::default();
        store.register(template_payload("red", 3));
        let load = TemplateCommand::Load("red".to_owned());
        assert_eq!(
            template_step(
                &load,
                TemplateGadget::Cut,
                None,
                TemplateStorage::Redprint,
                None,
                &store
            ),
            TemplateOutcome::Load {
                payload: template_payload("red", 3)
            }
        );
        // The store is the redprint's payload, not the stack's copy.
        let stale = template_payload("red", 1);
        assert_eq!(
            template_step(
                &load,
                TemplateGadget::Cut,
                None,
                TemplateStorage::Redprint,
                Some(&stale),
                &store
            ),
            TemplateOutcome::Load {
                payload: template_payload("red", 3)
            }
        );
        assert!(matches!(
            template_step(
                &load,
                TemplateGadget::Cut,
                None,
                TemplateStorage::Redprint,
                None,
                &RedprintStore::default()
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("no redprint named red")
        ));
        // A redprint still only lands on the Cut/Paste gadget.
        assert!(matches!(
            template_step(
                &load,
                TemplateGadget::Copy,
                None,
                TemplateStorage::Redprint,
                None,
                &store
            ),
            TemplateOutcome::Refuse(ref line) if line.contains("redprint loads only onto a Cut Paste")
        ));
    }

    #[test]
    fn tidy_value_matches_upstreams_thousand_suffix_format() {
        // MagicHelpers.tidyValue: below 1000 Java's String.valueOf(float), which always
        // prints one decimal; else %.1f at the largest 1000-power suffix.
        assert_eq!(tidy_value(0), "0.0");
        assert_eq!(tidy_value(100), "100.0");
        assert_eq!(tidy_value(999), "999.0");
        assert_eq!(tidy_value(1_000), "1.0k");
        // %.1f rounds half-up (Java), not to even: 1.25 is "1.3k".
        assert_eq!(tidy_value(1_250), "1.3k");
        assert_eq!(tidy_value(500_000), "500.0k");
        // Upstream's group comes from Math.log, so 999_999 is still the k group.
        assert_eq!(tidy_value(999_999), "1000.0k");
        assert_eq!(tidy_value(1_000_000), "1.0M");
        assert_eq!(tidy_value(2_000_000), "2.0M");
        assert_eq!(tidy_value(5_000_000), "5.0M");
    }

    #[test]
    fn the_grouped_value_is_javas_comma_format() {
        // String.format("%,d", value), the shift-held form.
        assert_eq!(grouped_value(0), "0");
        assert_eq!(grouped_value(100), "100");
        assert_eq!(grouped_value(500_000), "500,000");
        assert_eq!(grouped_value(5_000_000), "5,000,000");
    }

    #[test]
    fn the_energy_line_is_shortened_until_shift_is_held() {
        assert_eq!(
            energy_tooltip(100, 500_000, Details::Hidden),
            "Energy: 100.0/500.0k"
        );
        assert_eq!(
            energy_tooltip(100, 500_000, Details::Shown),
            "Energy: 100/500,000"
        );
    }

    #[test]
    fn the_shift_hint_is_only_there_while_details_are_hidden() {
        assert_eq!(
            gadget_tooltip(0, 2_000_000, Details::Hidden),
            [
                (TooltipLine::Hint, "Hold Shift for details".to_owned()),
                (TooltipLine::Energy, "Energy: 0.0/2.0M".to_owned()),
            ]
        );
        assert_eq!(
            gadget_tooltip(0, 2_000_000, Details::Shown),
            [(TooltipLine::Energy, "Energy: 0/2,000,000".to_owned())]
        );
    }

    #[test]
    fn the_preview_tint_is_opaque_green() {
        assert_eq!(PREVIEW_TINT, 0xFF00_FF00);
    }

    #[test]
    fn preview_cells_names_the_grid_destinations_as_green_ghosts() {
        let mut world = TestWorld::new();
        world.block(clicked());
        let req = request(south(), north(), false, 2);
        let expected = mode_cells(Mode::Grid, south(), false, 2);
        assert_eq!(expected.len(), 8, "grid range 2 has 8 destinations");
        assert_eq!(
            preview_cells(&mut world, Mode::Grid, &req, None, full_energy()),
            expected
                .into_iter()
                .map(|cell| Ghost {
                    cell,
                    tint: PREVIEW_TINT,
                })
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn preview_cells_caps_the_ghosts_at_the_energy_budget() {
        let mut world = TestWorld::new();
        world.block(clicked());
        let req = request(south(), north(), false, 2);
        assert_eq!(
            preview_cells(
                &mut world,
                Mode::Grid,
                &req,
                None,
                EnergyView::new(100, false)
            )
            .len(),
            2
        );
        assert_eq!(
            preview_cells(
                &mut world,
                Mode::Grid,
                &req,
                None,
                EnergyView::new(0, false)
            )
            .len(),
            0
        );
        assert_eq!(
            preview_cells(&mut world, Mode::Grid, &req, None, EnergyView::new(0, true)).len(),
            8
        );
    }

    #[test]
    fn preview_cells_replays_a_saved_anchor_list() {
        let mut world = TestWorld::new();
        let saved = [[0, 100, -2], [0, 100, -1], [0, 100, 0]];
        assert_eq!(
            preview_cells(
                &mut world,
                Mode::HorizontalRow,
                &request(south(), north(), false, 2),
                Some(&saved),
                full_energy()
            ),
            saved
                .into_iter()
                .map(|cell| Ghost {
                    cell,
                    tint: PREVIEW_TINT,
                })
                .collect::<Vec<_>>()
        );
    }
}

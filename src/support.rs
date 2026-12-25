//! Game-side glue for Building Gadgets 2 slice 1 (the building gadget's row).
//!
//! [`crate::runtime`] decides what a click does and every number it uses; this module is
//! the only place that reads the game and writes it back: the clicked block state, the
//! held stack's `buildinggadgets2:gadget_state` component, the inventory that pays for
//! the row, the blocks themselves, and the two replies.
//!
//! The 0.1.0 bundle did the same through the retired native hooks; the mapping is in
//! `notes.md` under `## Migration to the SDK format`.

use std::sync::{Mutex, OnceLock};

use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, BlockFace, BlockMetadata, BlockState,
    BlockUpdateFlags, ClientHost, ClipBlock, ClipFluid, Command, CommandArgumentValue,
    CommandInvocation, CommandSource, Component, Dist, EntityRef, EquipmentSlot, Flow, Hand,
    Holder, Host, HostBlockStates, HostSide, HostTransaction, Identifier, InteractionResult,
    ItemKey, ItemPart, ItemStack, LevelRef, ModelRef, MouseScrollingEvent, PlayerRef,
    RenderLevelStage, RenderLevelStageEvent, RunModCommandEvent, ServerHost, StandaloneModelsEvent,
    Tag, Text, TooltipEvent, UseOnEvent,
};

use crate::runtime::{
    self, COPY_GADGET, CUT_GADGET, DEFAULT_RANGE, DESTROY_GADGET, DestroyFacts, DestroyWorld,
    EXCHANGE_GADGET, GadgetCommand, MAX_RANGE, Mode, PREVIEW_TINT, PlayerView, preview_cells,
};

/// The persisted state component, upstream's `GadgetNBT` payload on the stack.
pub const COMPONENT: &str = "buildinggadgets2:gadget_state";

/// `buildinggadgets2.messages.invalidblock` (`GadgetBuilding.onShiftAction`): the action-bar
/// line a refused selection prints, verbatim from the mod's own `en_us.json`.
pub const INVALID_BLOCK: &str = "Invalid Block";

/// The main inventory's slots: the hotbar (0 to 8) and then the 27 backpack slots.
/// Equipment and the off hand are not payment, as upstream pays from the main
/// inventory first.
const MAIN_INVENTORY_END: u32 = 36;

/// The gadget's own state, as upstream keeps it in the item's components.
///
/// `selected` is the block state as `/setblock` takes it back
/// (`minecraft:oak_stairs[facing=east]`), which is what vanilla's block-state codec
/// writes into a component — the same value a relog reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GadgetState {
    /// The tool range, 1 to [`MAX_RANGE`].
    pub range: u32,
    /// The block state a sneak click selected, as upstream stores it: the clicked block's state
    /// with its transient properties at the block's default (`cleanBlockState`).
    pub selected: Option<String>,
    /// The active mode, upstream's `GADGET_MODE` component.
    pub mode: Mode,
    /// Upstream's `PLACE_ON_TOP` toggle.
    pub place_on_top: bool,
    /// Upstream's `FUZZY` toggleable setting (`GadgetNBT.ToggleableSettings.FUZZY`):
    /// the exchange's state clause. Off by default, as its component defaults.
    pub fuzzy: bool,
    /// Upstream's `AFFECT_TILES` setting: whether the exchange accepts a block-entity
    /// destination. Off by default.
    pub affect_tiles: bool,
    /// Upstream's `CONNECTED_AREA` setting (`BaseMode.removeUnConnected`): whether the
    /// exchange plan keeps only the cells reachable from the clicked one. Off by default.
    pub connected_area: bool,
    /// Slice 0.2.7: the cells the destruction gadget's last sneak click planned. The plan
    /// travels with the stack so `/buildinggadgets2` can name its count; it removes nothing.
    pub destroy_plan: Option<Vec<[i32; 3]>>,
    /// Slice 0.2.8: the same for the exchange gadget — the destinations it would swap,
    /// stored on its own stack. It places and removes nothing (the build stays held).
    pub exchange_plan: Option<Vec<[i32; 3]>>,
    /// Slice 0.2.9: the Copy/Paste gadget's Copy-mode collection, stored on its own
    /// stack. Paste's real write (`BuildingUtils.build`/`exchange`) stays held.
    pub copy_plan: Option<Vec<[i32; 3]>>,
    /// Slice 0.2.10: the Cut/Paste gadget's Cut-mode collection, stored on its own stack.
    /// The Cut and Paste writes (`removeTickHandler`, `BuildingUtils.buildWithTileData`) stay held.
    pub cut_plan: Option<Vec<[i32; 3]>>,
}

impl Default for GadgetState {
    fn default() -> Self {
        Self {
            range: DEFAULT_RANGE,
            selected: None,
            mode: runtime::DEFAULT_MODE,
            place_on_top: false,
            fuzzy: false,
            affect_tiles: false,
            connected_area: false,
            destroy_plan: None,
            exchange_plan: None,
            copy_plan: None,
            cut_plan: None,
        }
    }
}

/// The component descriptor: the id the manifest declares and the payload's codec.
pub struct GadgetStateComponent;

impl Component for GadgetStateComponent {
    type Value = Tag;

    fn id(&self) -> &str {
        COMPONENT
    }

    /// A component that is not a compound is not this gadget's state: the stack is
    /// read as a fresh gadget rather than guessed at.
    fn decode(&self, value: &Tag) -> Option<Tag> {
        match value {
            Tag::Compound(_) => Some(value.clone()),
            _ => None,
        }
    }

    fn encode(&self, value: Tag) -> Tag {
        value
    }
}

/// Upstream's `ANCHOR_POS` + `ANCHOR_LIST` data components, the anchor key's state: the
/// anchored block and the plan's cells relative to it. Its own component, as upstream keeps
/// them apart from the settings, so a plan click never rewrites the anchor.
pub const ANCHOR_COMPONENT: &str = "buildinggadgets2:anchor";

/// The anchor component's descriptor: a compound payload, refused when it is not one.
pub struct AnchorComponent;

impl Component for AnchorComponent {
    type Value = Tag;

    fn id(&self) -> &str {
        ANCHOR_COMPONENT
    }

    fn decode(&self, value: &Tag) -> Option<Tag> {
        match value {
            Tag::Compound(_) => Some(value.clone()),
            _ => None,
        }
    }

    fn encode(&self, value: Tag) -> Tag {
        value
    }
}

/// The FE buffer component, upstream's `FORGE_ENERGY` data component on the gadget stack: an
/// int, shared by the port's own reads and the item energy capability (`horizon:item_energy`)
/// an external charger reaches.
pub const GADGET_ENERGY: &str = "buildinggadgets2:gadget_energy";

/// The energy component's descriptor: an int, refused when the tag is not one.
pub struct GadgetEnergyComponent;

impl Component for GadgetEnergyComponent {
    type Value = i32;

    fn id(&self) -> &str {
        GADGET_ENERGY
    }

    fn decode(&self, value: &Tag) -> Option<i32> {
        match value {
            Tag::Int(energy) => Some(*energy),
            _ => None,
        }
    }

    fn encode(&self, value: i32) -> Tag {
        Tag::Int(value)
    }
}

/// The click's energy state for a gadget stack: its own buffer capacity and per-cell cost
/// (`Config.powerConfig`), the FE its energy component holds and whether the player is
/// creative. `None` when the stack is not one of the five gadgets (it has no buffer).
fn energy_of(
    host: &dyn ServerHost,
    player: PlayerRef,
    stack: &ItemStack,
) -> Option<runtime::EnergyView> {
    let spec = runtime::gadget_energy(&stack.item().id(host))?;
    let stored = match stack.get(&GadgetEnergyComponent) {
        Some(energy) => u32::try_from(energy).unwrap_or(0),
        None => 0,
    };
    Some(runtime::EnergyView::for_spec(
        spec,
        stored,
        player.is_creative(host).unwrap_or(false),
    ))
}

/// The place of the held stack, for the item energy capability: the player's inventory slot.
fn held_place(player: PlayerRef, slot: u32) -> Option<mod_api::ItemPlace> {
    Some(mod_api::ItemPlace::PlayerSlot {
        player: player.uuid(),
        slot: i32::try_from(slot).ok()?,
    })
}

/// Move the held gadget's buffer toward `wanted` through its item energy capability, the same
/// handler an external charger reaches, and answer the buffer afterwards: none when the
/// capability is not reachable. `spec` is that gadget's own buffer.
fn set_held_energy(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    slot: u32,
    spec: runtime::EnergySpec,
    wanted: u32,
) -> Option<runtime::EnergyView> {
    let wanted = spec.clamp(wanted);
    let place = held_place(player, slot)?;
    let handler = place.capability(host, &mod_api::ITEM_ENERGY)?;
    let held = mod_api::EnergyHandler::amount(&*handler, host);
    let delta = wanted.abs_diff(held);
    let moved = if wanted > held {
        host.transaction(|host, tx| {
            Ok::<u32, ()>(mod_api::EnergyHandler::insert(&*handler, host, tx, delta))
        })
    } else {
        host.transaction(|host, tx| {
            Ok::<u32, ()>(mod_api::EnergyHandler::extract(&*handler, host, tx, delta))
        })
    };
    moved.ok()?;
    Some(runtime::EnergyView::for_spec(
        spec,
        mod_api::EnergyHandler::amount(&*handler, host),
        false,
    ))
}

/// Take `amount` FE out of the held gadget's buffer through its item energy capability: how
/// much came (0 when the capability is not reachable).
fn charge_energy(host: &mut dyn ServerHost, player: PlayerRef, slot: u32, amount: u32) -> u32 {
    let Some(place) = held_place(player, slot) else {
        return 0;
    };
    let Some(handler) = place.capability(host, &mod_api::ITEM_ENERGY) else {
        return 0;
    };
    let want = amount.min(mod_api::EnergyHandler::amount(&*handler, host));
    let taken = host.transaction(|host, tx| {
        Ok::<u32, ()>(mod_api::EnergyHandler::extract(&*handler, host, tx, want))
    });
    taken.unwrap_or(0)
}

/// The stack's state. A missing or malformed component is a fresh gadget (default
/// range, no selection), exactly as upstream's `GadgetNBT` defaults.
fn read_state(stack: &ItemStack) -> GadgetState {
    let Some(tag @ Tag::Compound(_)) = stack.get(&GadgetStateComponent) else {
        return GadgetState::default();
    };
    let range = tag
        .get("range")
        .and_then(|tag| match tag {
            Tag::Int(value) => u32::try_from(*value).ok(),
            _ => None,
        })
        .filter(|range| (1..=MAX_RANGE).contains(range))
        .unwrap_or(DEFAULT_RANGE);
    let selected = tag.get("selected").and_then(|tag| match tag {
        Tag::String(value) => Some(value.to_string_lossy()),
        _ => None,
    });
    let mode = tag
        .get("mode")
        .and_then(|tag| match tag {
            Tag::String(value) => Mode::from_id(&value.to_string_lossy()),
            _ => None,
        })
        .unwrap_or(runtime::DEFAULT_MODE);
    let place_on_top = matches!(tag.get("place_on_top"), Some(Tag::Byte(1)));
    let fuzzy = matches!(tag.get("fuzzy"), Some(Tag::Byte(1)));
    let affect_tiles = matches!(tag.get("affect_tiles"), Some(Tag::Byte(1)));
    let connected_area = matches!(tag.get("connected_area"), Some(Tag::Byte(1)));
    let plan = |key: &str| tag.get(key).and_then(plan_cells);
    GadgetState {
        range,
        selected,
        mode,
        place_on_top,
        fuzzy,
        affect_tiles,
        connected_area,
        destroy_plan: plan("destroy_plan"),
        exchange_plan: plan("exchange_plan"),
        copy_plan: plan("copy_plan"),
        cut_plan: plan("cut_plan"),
    }
}

/// Write the state into a stack's component patch. A write the stack refuses (an
/// item whose components cannot take it) leaves the gadget as it was.
fn write_state(stack: &mut ItemStack, state: &GadgetState) {
    let range = i32::try_from(state.range).unwrap_or(i32::from(u8::MAX));
    let mut entries = vec![
        ("range", Tag::Int(range)),
        ("mode", Tag::String(state.mode.id().into())),
        ("place_on_top", Tag::Byte(i8::from(state.place_on_top))),
        ("fuzzy", Tag::Byte(i8::from(state.fuzzy))),
        ("affect_tiles", Tag::Byte(i8::from(state.affect_tiles))),
        ("connected_area", Tag::Byte(i8::from(state.connected_area))),
    ];
    if let Some(selected) = &state.selected {
        entries.push(("selected", Tag::String(selected.as_str().into())));
    }
    if let Some(plan) = &state.destroy_plan {
        entries.push(("destroy_plan", plan_rows(plan)));
    }
    if let Some(plan) = &state.exchange_plan {
        entries.push(("exchange_plan", plan_rows(plan)));
    }
    if let Some(plan) = &state.copy_plan {
        entries.push(("copy_plan", plan_rows(plan)));
    }
    if let Some(plan) = &state.cut_plan {
        entries.push(("cut_plan", plan_rows(plan)));
    }
    let _ = stack.set(&GadgetStateComponent, Tag::compound(entries));
}

/// One `[x, y, z]` int row, the component encoding a position has here.
fn plan_cell(tag: &Tag) -> Option<[i32; 3]> {
    match tag {
        Tag::List(parts) => match parts.as_slice() {
            [Tag::Int(x), Tag::Int(y), Tag::Int(z)] => Some([*x, *y, *z]),
            _ => None,
        },
        _ => None,
    }
}

/// A list of `[x, y, z]` rows: a stored plan, or the anchor's cell list. A malformed row
/// refuses the whole list rather than dropping it.
fn plan_cells(tag: &Tag) -> Option<Vec<[i32; 3]>> {
    let Tag::List(rows) = tag else {
        return None;
    };
    rows.iter().map(plan_cell).collect()
}

/// One position as its int row.
fn plan_row(cell: [i32; 3]) -> Tag {
    Tag::List(cell.iter().map(|value| Tag::Int(*value)).collect())
}

/// The tag a plan (or a list of positions) is stored as: a list of int rows.
fn plan_rows(plan: &[[i32; 3]]) -> Tag {
    Tag::List(plan.iter().map(|cell| plan_row(*cell)).collect())
}

/// The anchor's compound tag: its position, its saved cell list and its hit side, each
/// only when present (upstream keeps `ANCHOR_POS` + `ANCHOR_LIST` + `ANCHOR_SIDE` as
/// separate components; this port packs them into one).
fn anchor_tag(anchor: &runtime::Anchor) -> Tag {
    let mut entries = vec![("pos", plan_row(anchor.pos))];
    if !anchor.cells.is_empty() {
        entries.push(("list", plan_rows(&anchor.cells)));
    }
    if let Some(side) = anchor.side {
        entries.push(("side", plan_row(side)));
    }
    Tag::compound(entries)
}

/// The anchor a compound tag carries. A missing or malformed position is no anchor, as
/// upstream's defaults; a missing side reads `None`.
fn anchor_from_tag(tag: &Tag) -> Option<runtime::Anchor> {
    let pos = plan_cell(tag.get("pos")?)?;
    let cells = tag.get("list").and_then(plan_cells).unwrap_or_default();
    let side = tag.get("side").and_then(plan_cell);
    Some(runtime::Anchor { pos, cells, side })
}

/// The stack's saved anchor (`ANCHOR_POS` + `ANCHOR_LIST` + `ANCHOR_SIDE`): the anchored
/// block, the plan relative to it and the hit side. A missing or malformed component is
/// no anchor, as upstream's defaults.
fn read_anchor(stack: &ItemStack) -> Option<runtime::Anchor> {
    let tag = stack.get(&AnchorComponent)?;
    anchor_from_tag(&tag)
}

/// Save or clear the held gadget's anchor. `None` removes the component entirely, as
/// `clearAnchorPos` removes all three of upstream's keys. A write the stack refuses leaves
/// the gadget as it was.
fn write_anchor(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    anchor: Option<&runtime::Anchor>,
) -> bool {
    let Some((slot, mut stack)) = held_any_gadget(host, player) else {
        return false;
    };
    match anchor {
        Some(anchor) => {
            if stack.set(&AnchorComponent, anchor_tag(anchor)).is_err() {
                return false;
            }
        }
        None => stack.remove(&AnchorComponent),
    }
    player.set_inventory_slot(host, slot, Some(stack)).is_ok()
}

/// The main-hand gadget the player holds, with the inventory slot it is in. The
/// selected hotbar slot is the main hand's; an off-hand gadget is not read, as the
/// 0.1.0 port's `game.held()` was the main hand.
fn held_stack(host: &dyn ServerHost, player: PlayerRef) -> Option<(u32, ItemStack)> {
    let slot = u32::try_from(player.selected_slot(host)?).ok()?;
    let stack = player
        .inventory_slots(host)?
        .into_iter()
        .find(|(at, _)| *at == slot)
        .map(|(_, stack)| stack)?;
    Some((slot, stack))
}

/// The main-hand building gadget, for the build path.
fn held_gadget(host: &dyn ServerHost, player: PlayerRef) -> Option<(u32, ItemStack)> {
    held_stack(host, player).filter(|(_, stack)| stack.item().id(host) == runtime::GADGET)
}

/// Any of the five gadgets, for the shared range/command paths. The destruction,
/// exchange, Copy/Paste and Cut/Paste gadgets carry the same `gadget_state` component as the
/// building gadget, so `/buildinggadgets2 range` and the wheel step work with either held.
fn held_any_gadget(host: &dyn ServerHost, player: PlayerRef) -> Option<(u32, ItemStack)> {
    held_stack(host, player).filter(|(_, stack)| {
        let id = stack.item().id(host);
        id == runtime::GADGET
            || id == DESTROY_GADGET
            || id == EXCHANGE_GADGET
            || id == COPY_GADGET
            || id == CUT_GADGET
    })
}

/// Replace the held gadget's state: the stack is copied out, its component written,
/// and the slot set back (the component write is not visible on the borrowed stack
/// the hook is handed).
fn write_held(host: &mut dyn ServerHost, player: PlayerRef, state: &GadgetState) -> bool {
    // All five gadgets carry the same component: the destruction/exchange/copy/cut plans
    // travel on their stacks exactly as the building gadget's selection and range do.
    let Some((slot, mut stack)) = held_any_gadget(host, player) else {
        return false;
    };
    write_state(&mut stack, state);
    player.set_inventory_slot(host, slot, Some(stack)).is_ok()
}

/// Upstream's `GadgetUtils.isValidBlockState`: a real block (not air), not
/// unbreakable, not in the `buildinggadgets2:deny` tag, and a fluid only when it is a source.
///
/// The rule (and its tests) lives in [`runtime::selectable`]; this is the read. `block_in_tag`
/// is the host's `TagsHost::block_in_tag` over the world's merged block tag — the package's own
/// `data/buildinggadgets2/tags/block/deny.json` plus every data pack that extends it — and it is
/// `None` only before those tags load, which [`runtime::denied`] treats as "not tagged".
fn selectable(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3], state: BlockState) -> bool {
    let facts = host.block_states();
    let Ok(name) = facts.name(state.block()) else {
        return false;
    };
    if matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    ) {
        return false;
    }
    let fluid = fluid_at(host, level, pos, state);
    runtime::selectable(
        host.block_in_tag(state.block(), runtime::DENY_TAG),
        facts.destroy_speed(state),
        fluid,
    )
}

/// The fluid facts at one cell: a vanilla flowing water/lava state answers from its own
/// `level` property, because at pin ee172b7 `state_fluid_state` answers `None` for a
/// flowing vanilla fluid (`api_fluid_state` looks up `FlowingWater`'s five-entry vanilla
/// index 1 in the 26.4 three-fluid registry, which has no flowing entry). Every other
/// state takes the host's read.
fn fluid_at(
    host: &dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    state: BlockState,
) -> Option<runtime::FluidAt> {
    let state_fluid = host
        .block_state_string(state)
        .and_then(|text| runtime::state_liquid_fluid(&text));
    if let Some(fluid) = state_fluid {
        return Some(fluid);
    }
    level.fluid_state(host, pos).map(|fluid| runtime::FluidAt {
        amount: u32::from(fluid.amount),
        source: fluid.source,
    })
}

/// The three queryable clauses of `isValidDestroyBlockState` at one cell. Air is answered by
/// the block's own id (as in [`selectable`]); destroy speed and the deny tag are the stamped
/// `Backend::block_state_destroy_speed` and `Host::block_in_tag` reads. There is no stamped
/// `RenderBlock` query at this pin, so that fourth line is `blocked(no-render-block-surface)`
/// and is deliberately not asked here (see `runtime::NO_RENDER_BLOCK_SURFACE`).
fn destroy_facts(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<DestroyFacts> {
    let state = level.block_state(host, pos)?;
    let facts = host.block_states();
    let air = matches!(
        facts.name(state.block()).ok()?,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    );
    Some(DestroyFacts {
        air,
        destroy_speed: facts.destroy_speed(state),
        deny_tagged: host.block_in_tag(state.block(), runtime::DENY_TAG),
        fluid: fluid_at(host, level, pos, state),
        // `None` only for a state the host does not know; the state came from the level,
        // so an unanswered read is refused rather than silently allowed.
        block_entity: facts.has_block_entity(state).unwrap_or(true),
    })
}

/// The planner's world view, reading the game's own tables through the server host.
struct LevelDestroyWorld<'a> {
    host: &'a dyn ServerHost,
    level: LevelRef,
}

impl DestroyWorld for LevelDestroyWorld<'_> {
    fn facts(&mut self, pos: [i32; 3]) -> Option<DestroyFacts> {
        destroy_facts(self.host, self.level, pos)
    }
}

impl runtime::ExchangeWorld for LevelDestroyWorld<'_> {
    /// The canonical state string the selection is stored as, so the exchange's
    /// equality clause is a string comparison of codec-faithful identities.
    fn state_id(&mut self, pos: [i32; 3]) -> Option<String> {
        let state = self.level.block_state(self.host, pos)?;
        self.host.block_state_string(state)
    }
}

/// The block's name for the selection reply: the state string resolved back to its block, so the
/// line reads `Selected minecraft:oak_stairs` rather than its properties. The status reply prints
/// the stored state string itself.
fn selected_name(host: &dyn ServerHost, text: &str) -> Option<String> {
    let state = host.block_state_id(text)?;
    host.block_states()
        .name(state.block())
        .ok()
        .map(str::to_owned)
}

/// The state a sneak click stores: upstream's `GadgetUtils.setBlockState` →
/// [`runtime::clean_block_state`], through the game's own metadata — the block's default state
/// (`Block.defaultBlockState`), its property list with the value counts that tell upstream's
/// `age` instances apart, and the game's canonical serialization of the result.
///
/// A fact the host cannot answer falls back to the raw state, so a missing table stores what
/// 0.2.5 stored instead of refusing the selection.
fn stored_state(host: &dyn ServerHost, clicked: BlockState) -> Option<String> {
    let facts = host.block_states();
    let source = host.block_state_string(clicked)?;
    let cleaned = host
        .block_state_default(clicked.block())
        .and_then(|state| host.block_state_string(state))
        .and_then(|default| {
            let definition = facts
                .definition(clicked.block())
                .unwrap_or_default()
                .into_iter()
                .map(|property| runtime::PropertyFacts {
                    name: property.name,
                    values: property.values.len(),
                })
                .collect::<Vec<_>>();
            runtime::clean_block_state(&source, &default, &definition)
        })
        .and_then(|text| host.block_state_id(&text))
        .and_then(|state| host.block_state_string(state));
    Some(cleaned.unwrap_or(source))
}

/// How many items of `item` the main inventory holds. Unlike the 0.1.0 port's
/// `native_count_items`, this counts a stack that carries components too.
fn count_items(host: &dyn ServerHost, player: PlayerRef, item: ItemKey) -> u32 {
    player
        .inventory_slots(host)
        .map(|slots| {
            slots
                .into_iter()
                .filter(|(slot, stack)| *slot < MAIN_INVENTORY_END && stack.item() == item)
                .map(|(_, stack)| stack.count())
                .sum()
        })
        .unwrap_or(0)
}

/// Take up to `count` items of `item` from the main inventory, returning how many
/// left it. A slot the game refuses to write stops the take where it is.
fn take_items(host: &mut dyn ServerHost, player: PlayerRef, item: ItemKey, count: u32) -> u32 {
    let Some(slots) = player.inventory_slots(host) else {
        return 0;
    };
    let mut wanted = count;
    let mut taken = 0;
    for (slot, stack) in slots {
        if wanted == 0 {
            break;
        }
        if slot >= MAIN_INVENTORY_END || stack.item() != item {
            continue;
        }
        let take = stack.count().min(wanted);
        let left = stack.count() - take;
        let next = if left == 0 {
            None
        } else {
            let mut next = stack;
            if next.set_count(left).is_err() {
                break;
            }
            Some(next)
        };
        if player.set_inventory_slot(host, slot, next).is_err() {
            break;
        }
        taken += take;
        wanted -= take;
    }
    taken
}

/// The world the planner reads: a cell may be built in when it is replaceable, and
/// the level has it loaded inside the build height (`block_state` answers `None`
/// otherwise, as the 0.1.0 port's own bounds check did).
///
/// The 0.1.0 bundle also asked the game's own `canSurvive` for the state it was about
/// to place. The SDK exposes `canSurvive` only as a `BlockPart` hook a mod answers
/// for *its own* blocks, so a port can no longer ask another block's answer; the gap
/// is in `notes.md`. Placing through `LevelRef::set_block` is what `/setblock` does,
/// and the game's own shape updates drop a state that cannot stay.
///
/// Every destination also passes the gate vanilla applies to the player's own placement
/// ([`runtime::may_edit`]): the clicked block was checked by the game, but the row runs past
/// it, and `LevelRef::set_block` itself checks residency and height only. Without this a
/// permitted click could place a row across a spawn-protection boundary or out of the border.
struct LevelWorld<'a> {
    host: &'a mut dyn ServerHost,
    level: LevelRef,
    rights: runtime::EditRights,
}

impl runtime::World for LevelWorld<'_> {
    fn can_place(&mut self, pos: [i32; 3]) -> bool {
        if !runtime::may_edit(pos, &self.rights) {
            return false;
        }
        let Some(existing) = self.level.block_state(self.host, pos) else {
            return false;
        };
        // The deny tag's rule per destination: a cell whose block the merged
        // `buildinggadgets2:deny` names is never written into. With the carried tag this is
        // implied by the replaceable test (none of its 45 members is replaceable in any state,
        // measured in 26.3); a data pack that adds a replaceable member — the exchange gadget's
        // own rule upstream — makes it decide.
        if runtime::denied(self.host.block_in_tag(existing.block(), runtime::DENY_TAG)) {
            return false;
        }
        self.host.block_states().replaceable(existing) == Some(true)
    }

    /// `Surface`'s rule: the block behind a candidate must be the clicked block's
    /// state. The state string is the codec-faithful identity the selection stores.
    fn same_state(&mut self, a: [i32; 3], b: [i32; 3]) -> bool {
        let Some(one) = self.level.block_state(self.host, a) else {
            return false;
        };
        let Some(two) = self.level.block_state(self.host, b) else {
            return false;
        };
        match (
            self.host.block_state_string(one),
            self.host.block_state_string(two),
        ) {
            (Some(one), Some(two)) => one == two,
            _ => false,
        }
    }
}

/// Write the planned cells, paying one item of the block's kind and 50 FE per placed cell as
/// upstream does: creative pays nothing, a row stops when the supply or the buffer runs out,
/// and the last block is put back if its payment races.
fn place(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    level: LevelRef,
    cells: &[[i32; 3]],
    state: BlockState,
    item: ItemKey,
    energy: runtime::EnergyView,
) {
    let creative = energy.creative;
    // The held gadget is the main hand's, the slot the item energy capability is reached at.
    let slot = player
        .selected_slot(host)
        .and_then(|slot| u32::try_from(slot).ok())
        .unwrap_or(0);
    // `UPDATE_ALL`: neighbours and clients are told, as `native_set_block` did.
    let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
    let mut budget = if creative {
        u32::MAX
    } else {
        count_items(host, player, item)
    };
    let mut stored = energy.stored;
    for cell in cells {
        if budget == 0 || (!creative && stored < runtime::ENERGY_PER_CELL) {
            break;
        }
        if !matches!(level.set_block(host, *cell, state, flags), Ok(true)) {
            break;
        }
        if !creative {
            let charged = charge_energy(host, player, slot, runtime::ENERGY_PER_CELL);
            stored = stored.saturating_sub(charged);
            if charged < runtime::ENERGY_PER_CELL {
                if let Some(air) = host.block_state_id("minecraft:air") {
                    let _ = level.set_block(host, *cell, air, flags);
                }
                break;
            }
            if take_items(host, player, item, 1) == 0 {
                if let Some(air) = host.block_state_id("minecraft:air") {
                    let _ = level.set_block(host, *cell, air, flags);
                }
                break;
            }
            budget -= 1;
        }
    }
}

/// The player's right to build at a destination: the inputs of [`runtime::may_edit`]. Every
/// unreadable answer refuses, so a stale handle never places.
fn edit_rights(
    host: &dyn ServerHost,
    player: PlayerRef,
    level: LevelRef,
    stack: &ItemStack,
    clicked: [i32; 3],
    face: [i32; 3],
) -> runtime::EditRights {
    let dedicated = host.dist() == Dist::DedicatedServer;
    let view: &dyn Host = host;
    let in_overworld = level
        .dimension()
        .id(view)
        .is_some_and(|id| id == "minecraft:overworld");
    runtime::EditRights {
        may_build: player.may_build(view).unwrap_or(false),
        // Asked where the click landed, not at a made-up position: the engine resolves the
        // position and answers None for one it cannot place in, which refuses.
        may_use_at: player
            .may_use_item_at(view, clicked, block_face(face), stack)
            .unwrap_or(false),
        // `WorldBorder.isWithinBounds` is checked per destination in
        // [`runtime::may_edit`]; the border is the level's own.
        border: level.world_border(view),
        dedicated,
        op: player.permission_level(view).unwrap_or(0) >= runtime::LEVEL_ADMINS,
        spawn_protection: if dedicated {
            spawn_protection_radius(host)
        } else {
            0
        },
        spawn: level.respawn_data(view).map(|data| data.pos),
        in_overworld,
    }
}

/// A runtime face as the game's `BlockFace`.
const fn block_face(face: [i32; 3]) -> BlockFace {
    match face {
        [0, -1, 0] => BlockFace::Down,
        [0, 1, 0] => BlockFace::Up,
        [0, 0, -1] => BlockFace::North,
        [0, 0, 1] => BlockFace::South,
        [-1, 0, 0] => BlockFace::West,
        _ => BlockFace::East,
    }
}

/// The server's `spawn-protection`, read beside the world directory (the server root on a
/// dedicated server). A file or key it does not carry falls back to vanilla's 16.
fn spawn_protection_radius(host: &dyn ServerHost) -> i32 {
    let Some(root) = host
        .world_dir()
        .and_then(|dir| dir.parent().map(std::path::Path::to_path_buf))
    else {
        return runtime::VANILLA_SPAWN_PROTECTION;
    };
    match std::fs::read_to_string(root.join("server.properties")) {
        Ok(text) => runtime::spawn_protection_from(&text),
        Err(_) => runtime::VANILLA_SPAWN_PROTECTION,
    }
}

/// One build click's inputs from the acting player: the facing from its rotation, its
/// feet and eyes, and the given clicked cell and face. Shared by the click and the
/// anchor's saved plan, which are the same `BaseMode.collect` call upstream.
fn build_request(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    stack: &ItemStack,
    clicked: [i32; 3],
    face: [i32; 3],
) -> Option<runtime::BuildRequest> {
    let entity = EntityRef::from(player);
    let facing = entity
        .rotation(host)
        .map(|[yaw, _pitch]| runtime::facing_from_yaw(yaw))
        .unwrap_or([0, 0, 1]);
    let position = entity.position(host).unwrap_or([0.0, 0.0, 0.0]);
    let view = PlayerView {
        block: entity.block_position(host).unwrap_or([0, 0, 0]),
        y: position[1],
        eye_y: position[1] + entity.eye_height(host).unwrap_or(1.62),
    };
    let state = read_state(stack);
    Some(runtime::BuildRequest {
        clicked,
        face,
        facing,
        player: view,
        place_on_top: state.place_on_top,
        range: state.range,
    })
}

/// A right click with the gadget on a block: a sneak click selects the clicked
/// state, a plain click builds the selected state's row. The click is claimed in
/// both cases, as upstream cancels the interaction.
fn use_on_block(
    host: &mut dyn ServerHost,
    event: &mut UseOnEvent<'_>,
) -> Option<InteractionResult> {
    let player = host.player(event.player)?;
    if player.is_spectator(host) == Some(true) {
        return None;
    }
    let level = player.level(host)?;
    let state = read_state(event.stack);
    if player.is_secondary_use_active(host).unwrap_or(false) {
        let clicked = level.block_state(host, event.pos)?;
        if !selectable(host, level, event.pos, clicked) {
            // Upstream's `onShiftAction`: the invalid-block line on the action bar, then the
            // base gadget's pass-through, so the gadget keeps what it already had selected.
            let _ = player.action_bar(host, Text::literal(INVALID_BLOCK));
            return None;
        }
        let text = stored_state(host, clicked)?;
        let name = selected_name(host, &text).unwrap_or_else(|| text.clone());
        let selected = GadgetState {
            range: state.range,
            selected: Some(text),
            mode: state.mode,
            place_on_top: state.place_on_top,
            fuzzy: state.fuzzy,
            affect_tiles: state.affect_tiles,
            connected_area: state.connected_area,
            destroy_plan: state.destroy_plan,
            exchange_plan: state.exchange_plan,
            copy_plan: state.copy_plan,
            cut_plan: state.cut_plan,
        };
        if !write_held(host, player, &selected) {
            return None;
        }
        let _ = player.action_bar(host, Text::literal(format!("Selected {name}")));
        return Some(InteractionResult::SuccessServer);
    }
    let selected = state.selected.as_deref()?;
    let place_state = host.block_state_id(selected)?;
    let item = host.block_item(place_state.block())?;
    if item.id(host) == "minecraft:air" {
        return None;
    }
    // The anchor, when one is saved, decides the plan: `BaseMode.collect` returns the
    // saved cells (relative to the anchor) and `BaseGadget.getHitPos` centres the world
    // plan on the anchor's block instead of the click.
    let anchor = read_anchor(event.stack);
    let base = runtime::plan_base(anchor.as_ref(), event.pos);
    let saved = anchor.as_ref().and_then(runtime::anchored_cells);
    let energy = energy_of(host, player, event.stack)?;
    let request = build_request(host, player, event.stack, base, event.face)?;
    let cells = {
        let rights = edit_rights(host, player, level, event.stack, event.pos, event.face);
        let mut world = LevelWorld {
            host,
            level,
            rights,
        };
        runtime::build_from(&mut world, state.mode, &request, saved.as_deref(), energy)
    };
    match cells {
        runtime::Attempt::Cells(cells) => {
            place(host, player, level, &cells, place_state, item, energy);
        }
        // The pin has no placement call a protection mod can cancel per position, so the
        // click writes nothing and says why (see `runtime::placement_hold`). The planned
        // count keeps the border, protection and energy gate observable in game.
        runtime::Attempt::Held {
            allowed,
            planned,
            energy,
        } => {
            let line = runtime::held_reply(allowed, planned, energy);
            let _ = player.action_bar(host, Text::literal(line));
        }
    }
    Some(InteractionResult::SuccessServer)
}

/// A right click with the destruction gadget: a sneak click plans the destination cells and
/// stores the plan on the stack; a plain click writes nothing. The plan is the deliverable — no
/// block is removed, so the build hold stays exactly where the 0.2.4 ruling left it.
fn use_on_destroy(
    host: &mut dyn ServerHost,
    event: &mut UseOnEvent<'_>,
) -> Option<InteractionResult> {
    let player = host.player(event.player)?;
    if player.is_spectator(host) == Some(true) {
        return None;
    }
    let level = player.level(host)?;
    let state = read_state(event.stack);
    if player.is_secondary_use_active(host).unwrap_or(false) {
        // `GadgetDestruction.onAction` starts its area at `BaseGadget.getHitPos`: the
        // anchor's block when one is saved, the clicked block otherwise.
        let anchor = read_anchor(event.stack);
        let base = runtime::plan_base(anchor.as_ref(), event.pos);
        // Upstream's `GadgetDestruction.onAction` passes a click on air with no anchor: the
        // plan is centred on a real block, so an air target is not planned. A saved anchor
        // is its own centre even when the crosshair is on air.
        if anchor.is_none() {
            let clicked = level.block_state(host, event.pos)?;
            let air = host
                .block_states()
                .name(clicked.block())
                .ok()
                .is_some_and(|name| {
                    matches!(
                        name,
                        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                    )
                });
            if air {
                return None;
            }
        }
        let energy = energy_of(host, player, event.stack)?;
        let mut world = LevelDestroyWorld { host, level };
        let cells = runtime::destroy_plan(&mut world, base, state.range);
        // The removal buffer caps the plan, as `removeTickHandler` stops when the gadget
        // runs out of FE: the stored list is the cells the buffer pays for.
        let cap = runtime::EnergyCap::new(cells.len(), energy);
        let next = GadgetState {
            range: state.range,
            selected: state.selected,
            mode: state.mode,
            place_on_top: state.place_on_top,
            fuzzy: state.fuzzy,
            affect_tiles: state.affect_tiles,
            connected_area: state.connected_area,
            destroy_plan: Some(cells[..cap.allowed].to_vec()),
            exchange_plan: state.exchange_plan,
            copy_plan: state.copy_plan,
            cut_plan: state.cut_plan,
        };
        if !write_held(host, player, &next) {
            return None;
        }
        let _ = player.action_bar(host, Text::literal(runtime::destroy_reply(cap)));
        return Some(InteractionResult::SuccessServer);
    }
    // The hold: no removal call exists that names the acting player and lets a protection
    // mod veto one cell, and this slice is a plan + readout only.
    let _ = player.action_bar(
        host,
        Text::literal(format!(
            "Destruction Gadget: held (blocked: {}) - 0 removed",
            runtime::NO_CANCELLABLE_PLACEMENT
        )),
    );
    Some(InteractionResult::SuccessServer)
}

/// The tooltip's gray for the shift hint, upstream's `ChatFormatting.GRAY`, packed as the pin
/// takes a line colour (alpha, blue, green, red: `0xAABBGGRR`).
const TOOLTIP_GRAY: u32 = 0xFFAA_AAAA;

/// The tooltip's green for the energy line, upstream's `ChatFormatting.GREEN`.
const TOOLTIP_GREEN: u32 = 0xFF55_FF55;

/// Add one gadget's tooltip lines, upstream's `BaseGadget.appendHoverText`: while shift is up
/// the hint line and the shortened energy values, while it is held only the exact energy line.
/// `spec` is that gadget's own buffer (`Config.powerConfig`), so the capacity is its own.
fn append_gadget_tooltip(
    host: &dyn ClientHost,
    event: &mut TooltipEvent<'_>,
    spec: runtime::EnergySpec,
) {
    let stored = match event.stack.get(&GadgetEnergyComponent) {
        Some(energy) => u32::try_from(energy).unwrap_or(0),
        None => 0,
    };
    let details = if host.modifiers().shift() {
        runtime::Details::Shown
    } else {
        runtime::Details::Hidden
    };
    for (line, text) in runtime::gadget_tooltip(stored, spec.capacity, details) {
        let (text, color) = match line {
            runtime::TooltipLine::Hint => (
                Text::translate("buildinggadgets2.tooltips.holdshift", Vec::new()),
                TOOLTIP_GRAY,
            ),
            runtime::TooltipLine::Energy => (Text::literal(text), TOOLTIP_GREEN),
        };
        event.lines.push((text, color));
    }
}

/// The destruction gadget's behaviour, attached to `buildinggadgets2:gadget_destruction` in
/// `Hooks::register`. As a Part it is asked only for that item.
#[derive(Clone, Copy, Debug, Default)]
pub struct DestroyGadget;

#[mod_api::horizon_part]
impl ItemPart for DestroyGadget {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        if event.hand != Hand::Main {
            return None;
        }
        use_on_destroy(host, event)
    }

    /// `BaseGadget.appendHoverText`: the shift hint and this gadget's energy line.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        append_gadget_tooltip(host, event, runtime::EnergySpec::DESTRUCTION);
    }
}

/// A right click with the exchange gadget: a sneak click selects the clicked block
/// (upstream's `onShiftAction`), a plain click plans the cells `BuildingUtils.exchange`
/// would swap with that selection and stores the plan on the stack. The plan is the
/// deliverable — no block is replaced and no item is paid, so the 0.2.4 build hold
/// stays exactly where it was.
fn use_on_exchange(
    host: &mut dyn ServerHost,
    event: &mut UseOnEvent<'_>,
) -> Option<InteractionResult> {
    let player = host.player(event.player)?;
    if player.is_spectator(host) == Some(true) {
        return None;
    }
    let level = player.level(host)?;
    let state = read_state(event.stack);
    if player.is_secondary_use_active(host).unwrap_or(false) {
        // Upstream's `GadgetExchanger.onShiftAction`: a sneak click selects the clicked
        // block (the same cleaned state the building gadget stores) after
        // `GadgetUtils.isValidBlockState`; the fuzzy clause compares against it.
        let clicked = level.block_state(host, event.pos)?;
        if !selectable(host, level, event.pos, clicked) {
            let _ = player.action_bar(host, Text::literal(INVALID_BLOCK));
            return None;
        }
        let text = stored_state(host, clicked)?;
        let name = selected_name(host, &text).unwrap_or_else(|| text.clone());
        let selected = GadgetState {
            range: state.range,
            selected: Some(text),
            mode: state.mode,
            place_on_top: state.place_on_top,
            fuzzy: state.fuzzy,
            affect_tiles: state.affect_tiles,
            connected_area: state.connected_area,
            destroy_plan: state.destroy_plan,
            exchange_plan: state.exchange_plan,
            copy_plan: state.copy_plan,
            cut_plan: state.cut_plan,
        };
        if !write_held(host, player, &selected) {
            return None;
        }
        let _ = player.action_bar(host, Text::literal(format!("Selected {name}")));
        return Some(InteractionResult::SuccessServer);
    }
    // Upstream's `GadgetExchanger.onAction`: a plain click plans the cells the swap
    // would touch with the selected state; a gadget with none (air) passes the click on.
    let selected = state.selected.as_deref()?;
    let energy = energy_of(host, player, event.stack)?;
    let settings = runtime::ExchangeSettings {
        fuzzy: state.fuzzy,
        affect_tiles: state.affect_tiles,
        connected_area: state.connected_area,
        selected: Some(selected),
    };
    // The anchor, when one is saved, decides the plan: `BaseMode.collect` returns the saved
    // cells (relative to the anchor) and `BaseGadget.getHitPos` centres the world plan on
    // the anchor's block instead of the click.
    let anchor = read_anchor(event.stack);
    let base = runtime::plan_base(anchor.as_ref(), event.pos);
    let saved = anchor.as_ref().and_then(runtime::anchored_cells);
    let cells = if let Some(saved) = saved {
        saved
    } else {
        let mut world = LevelDestroyWorld { host, level };
        runtime::exchange_plan_at(&mut world, base, event.pos, state.range, settings)
    };
    // `BuildingUtils.exchange` stops when the exchange buffer cannot pay for the next
    // cell: the stored plan is what its 100 FE per cell pays for.
    let cap = runtime::EnergyCap::new(cells.len(), energy);
    let next = GadgetState {
        range: state.range,
        selected: state.selected,
        mode: state.mode,
        place_on_top: state.place_on_top,
        fuzzy: state.fuzzy,
        affect_tiles: state.affect_tiles,
        connected_area: state.connected_area,
        destroy_plan: state.destroy_plan,
        exchange_plan: Some(cells[..cap.allowed].to_vec()),
        copy_plan: state.copy_plan,
        cut_plan: state.cut_plan,
    };
    if !write_held(host, player, &next) {
        return None;
    }
    let _ = player.action_bar(host, Text::literal(runtime::exchange_reply(cap)));
    Some(InteractionResult::SuccessServer)
}

/// The exchange gadget's behaviour, attached to `buildinggadgets2:gadget_exchanging` in
/// `Hooks::register`. As a Part it is asked only for that item.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExchangeGadget;

#[mod_api::horizon_part]
impl ItemPart for ExchangeGadget {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        if event.hand != Hand::Main {
            return None;
        }
        use_on_exchange(host, event)
    }

    /// `BaseGadget.appendHoverText`: the shift hint and this gadget's energy line.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        append_gadget_tooltip(host, event, runtime::EnergySpec::EXCHANGING);
    }
}

/// A right click with the Copy/Paste gadget: a sneak click collects the Copy-mode
/// destination cells (`Copy.collectWorld`'s valid cells, restricted to the three stamped
/// queries) and stores the plan on the stack; a plain click writes nothing. Upstream's
/// Paste mode hands the stored list to `BuildingUtils.build`/`exchange`, which is the
/// held write — no block is placed, removed or swapped here.
fn use_on_copy(host: &mut dyn ServerHost, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
    let player = host.player(event.player)?;
    if player.is_spectator(host) == Some(true) {
        return None;
    }
    let level = player.level(host)?;
    let state = read_state(event.stack);
    if player.is_secondary_use_active(host).unwrap_or(false) {
        // `Copy.collectWorld` needs a real block under the crosshair: its collection
        // is centred on the clicked area, as the other two planners are.
        let clicked = level.block_state(host, event.pos)?;
        let air = host
            .block_states()
            .name(clicked.block())
            .ok()
            .is_some_and(|name| {
                matches!(
                    name,
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                )
            });
        if air {
            return None;
        }
        let mut world = LevelDestroyWorld { host, level };
        let anchor = read_anchor(event.stack);
        let cells = runtime::copy_plan(&mut world, anchor.as_ref(), event.pos, state.range);
        let next = GadgetState {
            range: state.range,
            selected: state.selected,
            mode: state.mode,
            place_on_top: state.place_on_top,
            fuzzy: state.fuzzy,
            affect_tiles: state.affect_tiles,
            connected_area: state.connected_area,
            destroy_plan: state.destroy_plan,
            exchange_plan: state.exchange_plan,
            copy_plan: Some(cells.clone()),
            cut_plan: state.cut_plan,
        };
        if !write_held(host, player, &next) {
            return None;
        }
        let _ = player.action_bar(host, Text::literal(runtime::copy_reply(cells.len())));
        return Some(InteractionResult::SuccessServer);
    }
    // The hold: Paste's real write has no call that names the acting player and lets a
    // protection mod veto one cell, and this slice is a plan + readout only.
    let _ = player.action_bar(
        host,
        Text::literal(format!(
            "Copy Paste Gadget: held (blocked: {}) - 0 placed, 0 removed",
            runtime::NO_CANCELLABLE_PLACEMENT
        )),
    );
    Some(InteractionResult::SuccessServer)
}

/// The Copy/Paste gadget's behaviour, attached to the jar's
/// `buildinggadgets2:gadget_copy_paste` in `Hooks::register`. As a Part it is asked
/// only for that item; the Java class `GadgetCopyPaste` is not the shipped id.
#[derive(Clone, Copy, Debug, Default)]
pub struct CopyGadget;

#[mod_api::horizon_part]
impl ItemPart for CopyGadget {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        if event.hand != Hand::Main {
            return None;
        }
        use_on_copy(host, event)
    }

    /// `BaseGadget.appendHoverText`: the shift hint and this gadget's energy line.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        append_gadget_tooltip(host, event, runtime::EnergySpec::COPY_PASTE);
    }
}

/// A right click with the Cut/Paste gadget: a sneak click collects the Cut-mode
/// destination cells (`GadgetCutPaste.cutAndStore`'s valid cells, restricted to the three
/// stamped queries) and stores the plan on the stack; a plain click writes nothing. Upstream's
/// Cut removal (`removeTickHandler`) and Paste write (`BuildingUtils.buildWithTileData`) are the
/// held write — no block is placed or removed, and the block-entity data copy is not carried.
fn use_on_cut(host: &mut dyn ServerHost, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
    let player = host.player(event.player)?;
    if player.is_spectator(host) == Some(true) {
        return None;
    }
    let level = player.level(host)?;
    let state = read_state(event.stack);
    if player.is_secondary_use_active(host).unwrap_or(false) {
        // `cutAndStore` collects over an AABB between two clicked corners; this slice's
        // one-layer plan still needs a real block under the crosshair to centre on.
        let clicked = level.block_state(host, event.pos)?;
        let air = host
            .block_states()
            .name(clicked.block())
            .ok()
            .is_some_and(|name| {
                matches!(
                    name,
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                )
            });
        if air {
            return None;
        }
        let energy = energy_of(host, player, event.stack)?;
        let mut world = LevelDestroyWorld { host, level };
        let anchor = read_anchor(event.stack);
        let cells = runtime::cut_plan(&mut world, anchor.as_ref(), event.pos, state.range);
        // `GadgetCutPaste` checks `hasEnoughEnergy(stack, cost)` while cutting and names
        // `notenoughenergy`: the stored plan is what its 50 FE per cell pays for.
        let cap = runtime::EnergyCap::new(cells.len(), energy);
        let next = GadgetState {
            range: state.range,
            selected: state.selected,
            mode: state.mode,
            place_on_top: state.place_on_top,
            fuzzy: state.fuzzy,
            affect_tiles: state.affect_tiles,
            connected_area: state.connected_area,
            destroy_plan: state.destroy_plan,
            exchange_plan: state.exchange_plan,
            copy_plan: state.copy_plan,
            cut_plan: Some(cells[..cap.allowed].to_vec()),
        };
        if !write_held(host, player, &next) {
            return None;
        }
        let _ = player.action_bar(host, Text::literal(runtime::cut_reply(cap)));
        return Some(InteractionResult::SuccessServer);
    }
    // The hold: neither the Cut removal nor the Paste write has a call that names the acting
    // player and lets a protection mod veto one cell, and this slice is a plan + readout only.
    let _ = player.action_bar(
        host,
        Text::literal(format!(
            "Cut Paste Gadget: held (blocked: {}) - 0 placed, 0 removed",
            runtime::NO_CANCELLABLE_PLACEMENT
        )),
    );
    Some(InteractionResult::SuccessServer)
}

/// The Cut/Paste gadget's behaviour, attached to the jar's
/// `buildinggadgets2:gadget_cut_paste` in `Hooks::register`. As a Part it is asked only
/// for that item; the Java class `GadgetCutPaste` is not the shipped id.
#[derive(Clone, Copy, Debug, Default)]
pub struct CutGadget;

#[mod_api::horizon_part]
impl ItemPart for CutGadget {
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        if event.hand != Hand::Main {
            return None;
        }
        use_on_cut(host, event)
    }

    /// `BaseGadget.appendHoverText`: the shift hint and this gadget's energy line.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        append_gadget_tooltip(host, event, runtime::EnergySpec::CUT_PASTE);
    }
}

/// The building gadget's behaviour, attached to `buildinggadgets2:gadget_building`
/// in `Hooks::register`. Being a Part, the game asks it only for that item.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gadget;

#[mod_api::horizon_part]
impl ItemPart for Gadget {
    /// `ItemStack.useOn`: the gadget's right click on a block, on the side that owns
    /// the click. Answering consumes it; the client half answers nothing, so its
    /// prediction never writes the world.
    fn use_on(&self, host: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        if event.hand != Hand::Main {
            return None;
        }
        use_on_block(host, event)
    }

    /// `BaseGadget.appendHoverText`: the shift hint and this gadget's energy line.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        append_gadget_tooltip(host, event, runtime::EnergySpec::BUILDING);
    }
}

/// Declare the state component before content (and so the item's stack codec) loads.
pub fn declare_component(types: &mut Vec<String>) {
    types.push(COMPONENT.to_owned());
    types.push(GADGET_ENERGY.to_owned());
    types.push(ANCHOR_COMPONENT.to_owned());
    types.push(TEMPLATE_COMPONENT.to_owned());
}

/// Register each gadget's FE buffer as its item energy capability (NeoForge's
/// `Capabilities.Energy.ITEM`), so a charger fills the same component the gadget's operation
/// reads: one capability per item, with that gadget's own `maxPower`.
pub fn declare_energy(registrar: &mut dyn mod_api::Registrar) {
    for (id, _name, spec) in runtime::GADGETS {
        registrar.item_capability(&mod_api::ITEM_ENERGY, id, move |_host, place| {
            let component = mod_api::ComponentId::new(GADGET_ENERGY)?;
            Some(Box::new(mod_api::ItemComponentEnergy::new(
                place.clone(),
                component,
                spec.capacity,
                spec.capacity,
                spec.capacity,
            )))
        });
    }
}

/// Declare the `/buildinggadgets2` usages: the range and mode controls, the
/// place-on-top setting, the manager's template controls and the usage lines. The
/// radial mode wheel is a client screen this slice does not port, so the mode is
/// named on the command line.
pub fn declare_commands(commands: &mut Vec<Command>) {
    commands.push(Command::new("buildinggadgets2"));
    commands.push(Command::new("buildinggadgets2 range"));
    commands.push(Command::new("buildinggadgets2 range <range:integer>"));
    commands.push(Command::new("buildinggadgets2 mode"));
    commands.push(Command::new("buildinggadgets2 mode <mode:word>"));
    commands.push(Command::new("buildinggadgets2 placeontop"));
    commands.push(Command::new("buildinggadgets2 placeontop <state:word>"));
    // The exchange's two toggleable settings, the command stand-in for the settings
    // screen upstream opens on a sneak click of the gadget in air.
    commands.push(Command::new("buildinggadgets2 fuzzy"));
    commands.push(Command::new("buildinggadgets2 fuzzy <state:word>"));
    commands.push(Command::new("buildinggadgets2 affecttiles"));
    commands.push(Command::new("buildinggadgets2 affecttiles <state:word>"));
    commands.push(Command::new("buildinggadgets2 connectedarea"));
    commands.push(Command::new("buildinggadgets2 connectedarea <state:word>"));
    // The anchor keybind's stand-in (`PacketAnchor`): save at the crosshair, clear.
    commands.push(Command::new("buildinggadgets2 anchor"));
    commands.push(Command::new("buildinggadgets2 anchor save"));
    commands.push(Command::new("buildinggadgets2 anchor clear"));
    commands.push(Command::new("buildinggadgets2 energy"));
    commands.push(Command::new("buildinggadgets2 energy <energy:integer>"));
    commands.push(Command::new("buildinggadgets2 template"));
    commands.push(Command::new("buildinggadgets2 template save <name:word>"));
    commands.push(Command::new("buildinggadgets2 template load <name:word>"));
    commands.push(Command::new("buildinggadgets2 template list"));
    // Upstream's RedprintCommand: list is LEVEL_ALL, remove and give LEVEL_ADMINS.
    commands.push(Command::new("buildinggadgets2 redprint"));
    commands.push(Command::new("buildinggadgets2 redprint list"));
    commands.push(Command::op(
        "buildinggadgets2 redprint remove <name:word>",
        2,
    ));
    commands.push(Command::op(
        "buildinggadgets2 redprint give <name:word> <targets:player>",
        2,
    ));
}

/// Rebuild the line the runtime's parser reads from the dispatcher's parsed command:
/// its literal path and the arguments the grammar spells (a word, an integer, and
/// the player a `player` argument resolved, by name).
fn command_line(host: &dyn Host, command: &CommandInvocation) -> String {
    let mut line = command.literals.join(" ");
    for argument in &command.arguments {
        match &argument.value {
            CommandArgumentValue::Integer(value) => {
                line.push(' ');
                line.push_str(&value.to_string());
            }
            CommandArgumentValue::String(value) => {
                line.push(' ');
                line.push_str(value);
            }
            CommandArgumentValue::Player(player) => {
                if let Some(name) = player.name(host) {
                    line.push(' ');
                    line.push_str(&name);
                }
            }
            _ => {}
        }
    }
    line
}

/// Answer on the action bar when a player ran the command, and through the command's
/// own feedback when anything else did (the console, a command block).
fn reply(host: &mut dyn ServerHost, player: Option<PlayerRef>, line: String) {
    let text = Text::literal(line);
    match player {
        Some(player) => {
            let _ = player.action_bar(host, text);
        }
        None => {
            let _ = host.commands().feedback(text);
        }
    }
}

/// `/buildinggadgets2 [range [n]]`: read and store the held gadget's range. The
/// runtime parses the line, so the chat path and the wheel path share one grammar.
pub fn run_command(host: &mut dyn ServerHost, event: &RunModCommandEvent<'_>) -> Flow {
    if event.command.literals.first().map(String::as_str) != Some("buildinggadgets2") {
        return Flow::Continue;
    }
    let Some(parsed) = runtime::parse_command(&command_line(host, event.command)) else {
        return Flow::Continue;
    };
    let player = match event.source {
        CommandSource::Player { player, .. } => Some(*player),
        _ => None,
    };
    match parsed {
        GadgetCommand::Status => {
            let held = player.and_then(|player| held_any_gadget(host, player));
            let energy = match (&held, player) {
                (Some((_, stack)), Some(player)) => energy_of(host, player, stack),
                _ => None,
            };
            let held_id = held.as_ref().map(|(_, stack)| stack.item().id(host));
            let state = held.map_or_else(GadgetState::default, |(_, stack)| read_state(&stack));
            // A held gadget always resolves its own buffer; the fallback only covers no gadget.
            let buffer = energy.unwrap_or_else(|| runtime::EnergyView::new(0, false));
            // The destruction, exchange, Copy/Paste and Cut/Paste gadgets' readouts name
            // their planned cell count (0 before a plan) and their own FE buffer. The building
            // gadget's readout is the state string the component holds, so the cleaned
            // selection stays observable.
            let line = match held_id.as_deref() {
                Some(id) if id == DESTROY_GADGET => runtime::destroy_status_reply(
                    state.range,
                    state.destroy_plan.as_ref().map(Vec::len),
                    buffer,
                ),
                Some(id) if id == EXCHANGE_GADGET => runtime::exchange_status_reply(
                    state.range,
                    state.exchange_plan.as_ref().map(Vec::len),
                    buffer,
                ),
                Some(id) if id == COPY_GADGET => runtime::copy_status_reply(
                    state.range,
                    state.copy_plan.as_ref().map(Vec::len),
                    buffer,
                ),
                Some(id) if id == CUT_GADGET => runtime::cut_status_reply(
                    state.range,
                    state.cut_plan.as_ref().map(Vec::len),
                    buffer,
                ),
                _ => runtime::status_reply(
                    state.mode,
                    state.range,
                    state.selected.as_deref(),
                    state.place_on_top,
                    energy,
                ),
            };
            reply(host, player, line);
        }
        GadgetCommand::SetRange(value) => {
            let Some(player) = player else {
                reply(host, None, "Hold a gadget to set its range".to_owned());
                return Flow::Cancel;
            };
            let Some(gadget) = held_any_gadget(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to set its range".to_owned(),
                );
                return Flow::Cancel;
            };
            let current = read_state(&gadget.1);
            let state = GadgetState {
                range: value,
                selected: current.selected,
                mode: current.mode,
                place_on_top: current.place_on_top,
                fuzzy: current.fuzzy,
                affect_tiles: current.affect_tiles,
                connected_area: current.connected_area,
                destroy_plan: current.destroy_plan,
                exchange_plan: current.exchange_plan,
                copy_plan: current.copy_plan,
                cut_plan: current.cut_plan,
            };
            write_held(host, player, &state);
            reply(host, Some(player), runtime::set_range_reply(value));
        }
        GadgetCommand::SetMode(mode) => {
            let Some(player) = player else {
                reply(
                    host,
                    None,
                    "Hold the building gadget to set its mode".to_owned(),
                );
                return Flow::Cancel;
            };
            let Some(gadget) = held_gadget(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Hold the building gadget to set its mode".to_owned(),
                );
                return Flow::Cancel;
            };
            let current = read_state(&gadget.1);
            let state = GadgetState {
                range: current.range,
                selected: current.selected,
                mode,
                place_on_top: current.place_on_top,
                fuzzy: current.fuzzy,
                affect_tiles: current.affect_tiles,
                connected_area: current.connected_area,
                destroy_plan: current.destroy_plan,
                exchange_plan: current.exchange_plan,
                copy_plan: current.copy_plan,
                cut_plan: current.cut_plan,
            };
            write_held(host, player, &state);
            reply(host, Some(player), runtime::set_mode_reply(mode));
        }
        GadgetCommand::SetPlaceOnTop(enabled) => {
            let Some(player) = player else {
                reply(
                    host,
                    None,
                    "Hold the building gadget to change its settings".to_owned(),
                );
                return Flow::Cancel;
            };
            let Some(gadget) = held_gadget(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Hold the building gadget to change its settings".to_owned(),
                );
                return Flow::Cancel;
            };
            let current = read_state(&gadget.1);
            let state = GadgetState {
                range: current.range,
                selected: current.selected,
                mode: current.mode,
                place_on_top: enabled,
                fuzzy: current.fuzzy,
                affect_tiles: current.affect_tiles,
                connected_area: current.connected_area,
                destroy_plan: current.destroy_plan,
                exchange_plan: current.exchange_plan,
                copy_plan: current.copy_plan,
                cut_plan: current.cut_plan,
            };
            write_held(host, player, &state);
            reply(host, Some(player), runtime::set_place_on_top_reply(enabled));
        }
        GadgetCommand::SetFuzzy(enabled) => {
            let Some(player) = player else {
                reply(
                    host,
                    None,
                    "Hold a gadget to change its settings".to_owned(),
                );
                return Flow::Cancel;
            };
            let Some(gadget) = held_any_gadget(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to change its settings".to_owned(),
                );
                return Flow::Cancel;
            };
            let current = read_state(&gadget.1);
            let state = GadgetState {
                range: current.range,
                selected: current.selected,
                mode: current.mode,
                place_on_top: current.place_on_top,
                fuzzy: enabled,
                affect_tiles: current.affect_tiles,
                connected_area: current.connected_area,
                destroy_plan: current.destroy_plan,
                exchange_plan: current.exchange_plan,
                copy_plan: current.copy_plan,
                cut_plan: current.cut_plan,
            };
            write_held(host, player, &state);
            reply(host, Some(player), runtime::set_fuzzy_reply(enabled));
        }
        GadgetCommand::SetAffectTiles(enabled) => {
            let Some(player) = player else {
                reply(
                    host,
                    None,
                    "Hold a gadget to change its settings".to_owned(),
                );
                return Flow::Cancel;
            };
            let Some(gadget) = held_any_gadget(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to change its settings".to_owned(),
                );
                return Flow::Cancel;
            };
            let current = read_state(&gadget.1);
            let state = GadgetState {
                range: current.range,
                selected: current.selected,
                mode: current.mode,
                place_on_top: current.place_on_top,
                fuzzy: current.fuzzy,
                affect_tiles: enabled,
                connected_area: current.connected_area,
                destroy_plan: current.destroy_plan,
                exchange_plan: current.exchange_plan,
                copy_plan: current.copy_plan,
                cut_plan: current.cut_plan,
            };
            write_held(host, player, &state);
            reply(host, Some(player), runtime::set_affect_tiles_reply(enabled));
        }
        GadgetCommand::SetConnectedArea(enabled) => {
            let Some(player) = player else {
                reply(
                    host,
                    None,
                    "Hold a gadget to change its settings".to_owned(),
                );
                return Flow::Cancel;
            };
            let Some(gadget) = held_any_gadget(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to change its settings".to_owned(),
                );
                return Flow::Cancel;
            };
            let current = read_state(&gadget.1);
            let state = GadgetState {
                range: current.range,
                selected: current.selected,
                mode: current.mode,
                place_on_top: current.place_on_top,
                fuzzy: current.fuzzy,
                affect_tiles: current.affect_tiles,
                connected_area: enabled,
                destroy_plan: current.destroy_plan,
                exchange_plan: current.exchange_plan,
                copy_plan: current.copy_plan,
                cut_plan: current.cut_plan,
            };
            write_held(host, player, &state);
            reply(
                host,
                Some(player),
                runtime::set_connected_area_reply(enabled),
            );
        }
        // PacketAnchor's keybind, as a command: the anchor is the looked-at block plus the
        // plan the mode collects there, saved relative to it. Every gadget with a plan
        // saves a list; the destruction gadget has no selection, so its anchor is the
        // position and the hit side and its area is re-collected around it. The Copy and
        // Cut collections read the list back through `BaseMode.collect` (a saved list is
        // the plan); upstream's PacketAnchor collects only for the building and exchange
        // gadgets, so collecting for Copy/Cut is this port's extension of the keybind's
        // command stand-in, recorded in notes.md.
        GadgetCommand::AnchorSave => {
            let Some(player) = player else {
                reply(host, None, "Hold a gadget to use its anchor".to_owned());
                return Flow::Cancel;
            };
            let Some((_, stack)) = held_any_gadget(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to use its anchor".to_owned(),
                );
                return Flow::Cancel;
            };
            let gadget = stack.item().id(host);
            if gadget != EXCHANGE_GADGET
                && gadget != runtime::GADGET
                && gadget != DESTROY_GADGET
                && gadget != runtime::COPY_GADGET
                && gadget != runtime::CUT_GADGET
            {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to use its anchor".to_owned(),
                );
                return Flow::Cancel;
            }
            let Some((block, side)) = aimed_hit(host, player, runtime::ANCHOR_REACH) else {
                reply(host, Some(player), runtime::ANCHOR_NO_BLOCK.to_owned());
                return Flow::Cancel;
            };
            let state = read_state(&stack);
            let level = player.level(host);
            let mut cells = Vec::new();
            if gadget == EXCHANGE_GADGET {
                let selected = state.selected.as_deref();
                if let Some((selected, level)) = selected.zip(level) {
                    let settings = runtime::ExchangeSettings {
                        fuzzy: state.fuzzy,
                        affect_tiles: state.affect_tiles,
                        connected_area: state.connected_area,
                        selected: Some(selected),
                    };
                    let mut world = LevelDestroyWorld { host, level };
                    cells = runtime::exchange_plan(&mut world, block, state.range, settings);
                }
            } else if gadget == runtime::GADGET
                && state.selected.is_some()
                && let (Some(level), Some(request)) =
                    (level, build_request(host, player, &stack, block, side))
            {
                let rights = edit_rights(host, player, level, &stack, block, side);
                let mut world = LevelWorld {
                    host,
                    level,
                    rights,
                };
                cells = runtime::plan(&mut world, state.mode, &request);
            } else if (gadget == runtime::COPY_GADGET || gadget == runtime::CUT_GADGET)
                && let Some(level) = level
            {
                // `BaseMode.collect` at save time: the collection at the looked-at block
                // (no anchor is read here - this click is what saves one).
                let mut world = LevelDestroyWorld { host, level };
                cells = if gadget == runtime::COPY_GADGET {
                    runtime::copy_plan(&mut world, None, block, state.range)
                } else {
                    runtime::cut_plan(&mut world, None, block, state.range)
                };
            }
            let anchor = runtime::anchor_from_plan(block, side, &cells);
            if !write_anchor(host, player, Some(&anchor)) {
                reply(
                    host,
                    Some(player),
                    "The gadget's anchor could not be written".to_owned(),
                );
                return Flow::Cancel;
            }
            reply(host, Some(player), runtime::anchor_set_reply(block));
        }
        GadgetCommand::AnchorClear => {
            let Some(player) = player else {
                reply(host, None, "Hold a gadget to clear its anchor".to_owned());
                return Flow::Cancel;
            };
            if !write_anchor(host, player, None) {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to clear its anchor".to_owned(),
                );
                return Flow::Cancel;
            }
            reply(host, Some(player), runtime::ANCHOR_CLEARED.to_owned());
        }
        GadgetCommand::SetEnergy(value) => {
            let Some(player) = player else {
                reply(host, None, "Hold a gadget to set its energy".to_owned());
                return Flow::Cancel;
            };
            let Some((slot, stack)) = held_any_gadget(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to set its energy".to_owned(),
                );
                return Flow::Cancel;
            };
            let id = stack.item().id(host);
            let spec = runtime::gadget_energy(&id);
            let name = runtime::gadget_name(&id);
            let (Some(spec), Some(name)) = (spec, name) else {
                reply(
                    host,
                    Some(player),
                    "Hold a gadget to set its energy".to_owned(),
                );
                return Flow::Cancel;
            };
            match set_held_energy(host, player, slot, spec, value) {
                Some(energy) => reply(host, Some(player), runtime::set_energy_reply(name, energy)),
                None => reply(
                    host,
                    Some(player),
                    "The gadget's energy buffer is not reachable".to_owned(),
                ),
            }
        }
        GadgetCommand::Template(command) => {
            let Some(player) = player else {
                reply(host, None, "The template command needs a player".to_owned());
                return Flow::Cancel;
            };
            let Some(manager) = aimed_template_manager(host, player) else {
                reply(
                    host,
                    Some(player),
                    "Template Manager: look at one to use this command".to_owned(),
                );
                return Flow::Cancel;
            };
            run_template_command(host, player, manager, command);
        }
        GadgetCommand::Redprint(command) => {
            let Some(player) = player else {
                reply(host, None, "The redprint command needs a player".to_owned());
                return Flow::Cancel;
            };
            // Upstream's `give <name> <targets:player>`: the dispatcher resolved
            // the player argument before the hook ran.
            let target =
                event
                    .command
                    .arguments
                    .iter()
                    .find_map(|argument| match &argument.value {
                        CommandArgumentValue::Player(target) => Some(*target),
                        _ => None,
                    });
            run_redprint_command(host, player, command, target);
        }
        GadgetCommand::Invalid => {
            reply(
                host,
                player,
                format!(
                    "Usage: /buildinggadgets2 range <1-{MAX_RANGE}> | mode <{}> | placeontop <on|off> | fuzzy <on|off> | affecttiles <on|off> | connectedarea <on|off> | anchor save|clear | energy <n>",
                    Mode::ALL.map(Mode::path).join("|"),
                ),
            );
        }
    }
    Flow::Cancel
}

/// A wheel notch in gameplay: step the held gadget's range by one per notch, clamp
/// it to 1..=15, and send the same server command the chat path uses, because only
/// the server writes the stack's component. The notch is always taken, so the hotbar
/// does not scroll while the gadget is held.
pub fn scroll(host: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
    let steps = event.accumulated[1];
    if steps == 0 {
        return Flow::Continue;
    }
    let Some(player) = host.local_player() else {
        return Flow::Continue;
    };
    let Some(slot) = player
        .selected_slot(host)
        .and_then(|slot| u32::try_from(slot).ok())
    else {
        return Flow::Continue;
    };
    let Some(stack) = player
        .inventory_slots(host)
        .and_then(|slots| slots.into_iter().find(|(at, _)| *at == slot))
        .map(|(_, stack)| stack)
    else {
        return Flow::Continue;
    };
    let id = stack.item().id(host);
    if id != runtime::GADGET
        && id != DESTROY_GADGET
        && id != EXCHANGE_GADGET
        && id != COPY_GADGET
        && id != CUT_GADGET
    {
        return Flow::Continue;
    }
    let state = read_state(&stack);
    let next = runtime::scroll_range(state.range, steps);
    if next == state.range {
        return Flow::Cancel;
    }
    let _ = host.send_chat(&format!("/buildinggadgets2 range {next}"));
    Flow::Cancel
}

// --- The held-cell preview (the client render slice) ---

/// The standalone model the ghost cubes draw: a plain white cube with `tintindex: 0` on
/// every face, so no texture bytes travel in this package.
pub const PREVIEW_MODEL: &str = "buildinggadgets2:block/preview_cell";

/// The client's preview cache: the resolved model handle (reacquired after every resource
/// reload) and the cells the last client tick planned from the held gadget's own component.
#[derive(Default)]
struct PreviewCache {
    model: Option<ModelRef>,
    cells: Vec<[i32; 3]>,
}

fn preview_cache() -> &'static Mutex<PreviewCache> {
    static CACHE: OnceLock<Mutex<PreviewCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(PreviewCache::default()))
}

/// Client-level reads for the preview's world plan: the same replaceable, height and deny-tag
/// clauses as the server's gate, without the server-only protection/border query.
struct ClientWorld<'a> {
    host: &'a dyn ClientHost,
    level: LevelRef,
}

impl runtime::World for ClientWorld<'_> {
    fn can_place(&mut self, pos: [i32; 3]) -> bool {
        let Some(existing) = self.level.block_state(self.host, pos) else {
            return false;
        };
        if runtime::denied(self.host.block_in_tag(existing.block(), runtime::DENY_TAG)) {
            return false;
        }
        self.host.block_states().replaceable(existing) == Some(true)
    }

    fn same_state(&mut self, a: [i32; 3], b: [i32; 3]) -> bool {
        let (Some(one), Some(two)) = (
            self.level.block_state(self.host, a),
            self.level.block_state(self.host, b),
        ) else {
            return false;
        };
        match (
            self.host.block_state_string(one),
            self.host.block_state_string(two),
        ) {
            (Some(one), Some(two)) => one == two,
            _ => false,
        }
    }
}

/// The client's own held main-hand stack, with its item components, at `ee172b7`.
fn local_gadget(host: &dyn ClientHost) -> Option<ItemStack> {
    let stack = host.local_equipment(EquipmentSlot::MainHand)?;
    (stack.item().id(host) == runtime::GADGET).then_some(stack)
}

/// The planned ghost cells for the client's own held gadget and crosshair, or none when no
/// gadget is held, no block is selected, or no block is aimed at within reach.
fn client_preview_cells(host: &dyn ClientHost) -> Option<Vec<[i32; 3]>> {
    let stack = local_gadget(host)?;
    let state = read_state(&stack);
    let selected = state.selected.as_deref()?;
    host.block_state_id(selected)?;
    let player = host.local_player()?;
    let level = player.level(host)?;
    let entity = EntityRef::from(player);
    let position = entity.position(host)?;
    let eye = [
        position[0],
        position[1] + entity.eye_height(host).unwrap_or(1.62),
        position[2],
    ];
    let [yaw, pitch] = entity.rotation(host)?;
    let hit = level.clip(
        host,
        eye,
        runtime::clip_end(
            eye,
            runtime::look_vector(yaw, pitch),
            runtime::PREVIEW_REACH,
        ),
        ClipBlock::Outline,
        ClipFluid::None,
    )?;
    if hit.miss {
        return Some(Vec::new());
    }
    let anchor = read_anchor(&stack);
    let base = runtime::plan_base(anchor.as_ref(), hit.block);
    let saved = anchor.as_ref().and_then(runtime::anchored_cells);
    let request = runtime::BuildRequest {
        clicked: base,
        face: face_vector(hit.face),
        facing: runtime::facing_from_yaw(yaw),
        player: PlayerView {
            block: [
                position[0].floor() as i32,
                position[1].floor() as i32,
                position[2].floor() as i32,
            ],
            y: position[1],
            eye_y: eye[1],
        },
        place_on_top: state.place_on_top,
        range: state.range,
    };
    let stored = match stack.get(&GadgetEnergyComponent) {
        Some(energy) => u32::try_from(energy).unwrap_or(0),
        None => 0,
    };
    let energy = runtime::EnergyView::new(stored, player.is_creative(host).unwrap_or(false));
    let mut world = ClientWorld { host, level };
    Some(
        preview_cells(&mut world, state.mode, &request, saved.as_deref(), energy)
            .into_iter()
            .map(|ghost| {
                debug_assert_eq!(ghost.tint, PREVIEW_TINT);
                ghost.cell
            })
            .collect(),
    )
}

/// Declare the ghost cube's model before client resources load.
pub fn standalone_models(
    _context: &mod_api::RegistrationContext,
    event: &mut StandaloneModelsEvent<'_>,
) {
    event.models.push(PREVIEW_MODEL.to_owned());
}

/// Resolve the ghost model handle on every successful resource load.
pub fn model_baking_completed(host: &dyn ClientHost) {
    let Ok(id) = Identifier::parse(PREVIEW_MODEL) else {
        return;
    };
    let model = host.render_assets().model(&id).ok();
    preview_cache()
        .lock()
        .expect("the preview cache lock is held for one load")
        .model = model;
}

/// Once every client tick: rebuild the ghost cell list from the client's own held gadget
/// component, so the read-only render hook can draw it without a player host.
pub fn client_tick_post(host: &dyn ClientHost) {
    let cells = client_preview_cells(host).unwrap_or_default();
    preview_cache()
        .lock()
        .expect("the preview cache lock is held for one tick")
        .cells = cells;
}

/// Draw the planned cells as green-tinted ghost cubes after translucent blocks.
pub fn render_level_stage(_host: &dyn ClientHost, event: &mut RenderLevelStageEvent<'_>) {
    if event.stage != RenderLevelStage::AfterTranslucentBlocks {
        return;
    }
    let cache = preview_cache()
        .lock()
        .expect("the preview cache lock is held for one frame");
    let Some(model) = cache.model else {
        return;
    };
    let instances: Vec<mod_api::ModelInstance> = cache
        .cells
        .iter()
        .map(|cell| {
            mod_api::ModelInstance::at(
                [cell[0] as f64, cell[1] as f64, cell[2] as f64],
                PREVIEW_TINT,
            )
        })
        .collect();
    if !instances.is_empty() {
        let _ = event.draw.draw_model_instances(model, &instances);
    }
}

// --- The Template Manager (the machines slice) ---

use mod_api::{
    BlockEntityEvent, BlockEntityPart, BlockEntityRef, BlockPart, CanPlaceItemEvent, Compound,
    LevelHost, LevelSide, MenuPart, MenuSlotRulesEvent, ModContainer, Registrar,
    RegistrationContext, Screen, ScreenEvent, StateForPlacementEvent, UseWithoutItemEvent,
};

/// The item keys the manager's admission rule classifies against, resolved once at
/// registration: a hook without a host cannot read an item's id off a stack, so it
/// compares the stack's key with these.
struct ManagerItems {
    copy: ItemKey,
    cut: ItemKey,
    paper: ItemKey,
    template: ItemKey,
    redprint: ItemKey,
}

static MANAGER_ITEMS: OnceLock<ManagerItems> = OnceLock::new();

/// What a stack is to the manager, from the item keys registration resolved.
fn stack_kind(stack: &ItemStack) -> runtime::TemplateStackKind {
    use runtime::TemplateStackKind;
    let Some(items) = MANAGER_ITEMS.get() else {
        return TemplateStackKind::Other;
    };
    let item = stack.item();
    if item == items.copy || item == items.cut {
        TemplateStackKind::CopyOrCutGadget
    } else if item == items.paper {
        TemplateStackKind::Paper
    } else if item == items.template {
        TemplateStackKind::Template
    } else if item == items.redprint {
        TemplateStackKind::Redprint
    } else {
        TemplateStackKind::Other
    }
}

/// The template's own payload component: a template or redprint stack carries the
/// name it was saved under and the cells it holds. Upstream keeps the name in its
/// `TEMPLATE_NAME` component and the cells in the overworld's `BG2Data` keyed by
/// the stack's UUID; this port keeps every plan on its stack, so both travel here.
pub const TEMPLATE_COMPONENT: &str = "buildinggadgets2:template_data";

/// The key names inside that component.
const TEMPLATE_NAME: &str = "name";
const TEMPLATE_CELLS: &str = "cells";
const TEMPLATE_UUID: &str = "uuid";

/// The component descriptor for the template payload.
pub struct TemplateDataComponent;

impl Component for TemplateDataComponent {
    type Value = Tag;

    fn id(&self) -> &str {
        TEMPLATE_COMPONENT
    }

    fn decode(&self, value: &Tag) -> Option<Tag> {
        match value {
            Tag::Compound(_) => Some(value.clone()),
            _ => None,
        }
    }

    fn encode(&self, value: Tag) -> Tag {
        value
    }
}

/// The payload as the tag the stack stores.
fn template_tag(payload: &runtime::TemplatePayload) -> Tag {
    let cells = Tag::List(
        payload
            .cells
            .iter()
            .map(|cell| Tag::List(cell.iter().map(|value| Tag::Int(*value)).collect()))
            .collect(),
    );
    Tag::compound(vec![
        (
            TEMPLATE_UUID,
            Tag::LongArray(vec![(payload.uuid >> 64) as i64, payload.uuid as i64]),
        ),
        (TEMPLATE_NAME, Tag::String(payload.name.as_str().into())),
        (TEMPLATE_CELLS, cells),
    ])
}

/// The payload read back from a tag; `None` when malformed (no name, a UUID
/// that is not two longs, or a cell that is not three integers), so a bad stack
/// reads as no template. A missing UUID reads as 0: entries saved before the
/// store keyed redprints by it are given a fresh one when the store decodes.
fn template_from_tag(tag: &Tag) -> Option<runtime::TemplatePayload> {
    let uuid = match tag.get(TEMPLATE_UUID) {
        Some(Tag::LongArray(parts)) => match parts.as_slice() {
            [high, low] => (u128::from(*high as u64) << 64) | u128::from(*low as u64),
            _ => return None,
        },
        Some(_) => return None,
        None => 0,
    };
    let name = match tag.get(TEMPLATE_NAME)? {
        Tag::String(name) => name.to_string_lossy(),
        _ => return None,
    };
    let Tag::List(rows) = tag.get(TEMPLATE_CELLS)? else {
        return None;
    };
    let cells = rows
        .iter()
        .map(|row| match row {
            Tag::List(parts) => match parts.as_slice() {
                [Tag::Int(x), Tag::Int(y), Tag::Int(z)] => Some([*x, *y, *z]),
                _ => None,
            },
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(runtime::TemplatePayload { uuid, name, cells })
}

/// The payload on a stack, if it carries one.
fn read_template(stack: &ItemStack) -> Option<runtime::TemplatePayload> {
    let tag @ Tag::Compound(_) = stack.get(&TemplateDataComponent)? else {
        return None;
    };
    template_from_tag(&tag)
}

/// Write the payload onto a stack's component.
fn write_template(stack: &mut ItemStack, payload: &runtime::TemplatePayload) {
    let _ = stack.set(&TemplateDataComponent, template_tag(payload));
}

/// The world's redprints, upstream's `BG2Data.redprintLookup` with the cell
/// lists it keys by UUID, as one level attachment (`Holder::Level`): the pin's
/// form of NeoForge's per-level SavedData, which the game saves into the
/// dimension's `data/horizon/attachments.dat`. Upstream keeps it in the
/// Overworld's data; the pin has no server-wide holder, so it lives on the
/// level the command runs in (the Overworld is where upstream's lives).
static REDPRINTS: AttachmentType<runtime::RedprintStore> = AttachmentType {
    namespace: "buildinggadgets2",
    name: "redprints",
    default: empty_redprints,
    codec: Some(AttachmentCodec {
        encode: encode_redprints,
        decode: decode_redprints,
    }),
    copy_on_death: false,
    sync: false,
};

/// `AttachmentType`'s default constructor: a fresh, empty store.
fn empty_redprints() -> runtime::RedprintStore {
    runtime::RedprintStore::default()
}

/// `BG2Data.save`: the name -> payload map as one compound, each entry the
/// template payload's own tag under its name.
fn encode_redprints(store: &runtime::RedprintStore) -> Result<Compound, AttachmentError> {
    let mut saved = Compound::new();
    for (name, payload) in store.iter() {
        saved.insert(name.into(), template_tag(payload));
    }
    Ok(saved)
}

/// `BG2Data.readNbt`: what [`encode_redprints`] wrote. A malformed entry is
/// skipped, as a saved data that starts over is; the key is the name. An entry
/// saved before the UUID existed is given a fresh one, and registering refuses
/// a duplicate of either key, as the BiMap does.
fn decode_redprints(saved: &Compound) -> Result<runtime::RedprintStore, AttachmentError> {
    let mut store = runtime::RedprintStore::default();
    for (name, value) in saved {
        let Some(mut payload) = template_from_tag(value) else {
            continue;
        };
        payload.name = name.to_string_lossy();
        if payload.uuid == 0 {
            payload.uuid = store.fresh_uuid();
        }
        let _ = store.register(payload);
    }
    Ok(store)
}

/// The level's redprints, empty when none were ever stored: a read never
/// writes the store.
fn redprints_of(host: &mut dyn ServerHost) -> runtime::RedprintStore {
    REDPRINTS
        .get_existing(host.attachments(), Holder::Level)
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// Replaces the level's redprints after a change.
fn store_redprints(host: &mut dyn ServerHost, store: &runtime::RedprintStore) {
    let _ = REDPRINTS.set(host.attachments(), Holder::Level, store.clone());
}

/// The Template Manager a player's crosshair reaches within
/// [`runtime::TEMPLATE_REACH`]: the block a right click would open, found with
/// the level's own block ray (`Level.clip`) from the eye along the look.
fn aimed_template_manager(host: &mut dyn ServerHost, player: PlayerRef) -> Option<BlockEntityRef> {
    let block = aimed_block(host, player, runtime::TEMPLATE_REACH)?;
    let level = player.level(host)?;
    let state = level.block_state(host, block)?;
    if host.block_states().name(state.block()).ok()? != runtime::TEMPLATE_MANAGER {
        return None;
    }
    host.block_entity(level, block)
}

/// The block and face the player's crosshair hits within `reach` blocks,
/// `VectorHelper.getLookingAt`: a ray from the eye along the look direction, tracing block
/// outlines and no fluid.
fn aimed_hit(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    reach: f64,
) -> Option<([i32; 3], [i32; 3])> {
    let level = player.level(host)?;
    let entity = EntityRef::from(player);
    let eye = entity.eye_position(host)?;
    let [yaw, pitch] = entity.rotation(host)?;
    let direction = runtime::look_vector(yaw, pitch);
    let end = runtime::clip_end(eye, direction, reach);
    let hit = level.clip(host, eye, end, ClipBlock::Outline, ClipFluid::None)?;
    if hit.miss {
        return None;
    }
    Some((hit.block, face_vector(hit.face)))
}

/// The block the player's crosshair hits within `reach` blocks.
fn aimed_block(host: &mut dyn ServerHost, player: PlayerRef, reach: f64) -> Option<[i32; 3]> {
    aimed_hit(host, player, reach).map(|(block, _side)| block)
}

/// A game face as the runtime's face normal.
const fn face_vector(face: BlockFace) -> [i32; 3] {
    match face {
        BlockFace::Down => [0, -1, 0],
        BlockFace::Up => [0, 1, 0],
        BlockFace::North => [0, 0, -1],
        BlockFace::South => [0, 0, 1],
        BlockFace::West => [-1, 0, 0],
        BlockFace::East => [1, 0, 0],
        _ => [0, 0, 0],
    }
}

/// Answer a template command on the player's action bar.
fn say(host: &mut dyn ServerHost, player: PlayerRef, line: &str) {
    let _ = player.action_bar(host, Text::literal(line.to_owned()));
}

/// Run one `/buildinggadgets2 template …` on the manager the player aims at: read
/// its two slots, let [`runtime::template_step`] decide, and write the chosen slot
/// back inside one transaction.
fn run_template_command(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    manager: BlockEntityRef,
    command: runtime::TemplateCommand,
) {
    let read = |host: &dyn ServerHost, slot: usize| {
        manager
            .item_slot(host, u32::try_from(slot).unwrap_or(u32::MAX))
            .ok()
            .flatten()
    };
    let gadget_stack = read(host, runtime::TEMPLATE_GADGET_SLOT);
    let storage_stack = read(host, runtime::TEMPLATE_STORAGE_SLOT);
    let gadget = match gadget_stack.as_ref().map(|stack| stack.item().id(host)) {
        Some(id) if id == runtime::COPY_GADGET => runtime::TemplateGadget::Copy,
        Some(id) if id == runtime::CUT_GADGET => runtime::TemplateGadget::Cut,
        _ => runtime::TemplateGadget::None,
    };
    let storage = match storage_stack.as_ref().map(stack_kind) {
        Some(runtime::TemplateStackKind::Paper) => runtime::TemplateStorage::Paper,
        Some(runtime::TemplateStackKind::Template) => runtime::TemplateStorage::Template,
        Some(runtime::TemplateStackKind::Redprint) => runtime::TemplateStorage::Redprint,
        _ => runtime::TemplateStorage::Other,
    };
    let gadget_state = gadget_stack.as_ref().map(read_state);
    let gadget_plan = gadget_state.as_ref().and_then(|state| match gadget {
        runtime::TemplateGadget::Copy => state.copy_plan.as_deref(),
        runtime::TemplateGadget::Cut => state.cut_plan.as_deref(),
        runtime::TemplateGadget::None => None,
    });
    let storage_payload = storage_stack.as_ref().and_then(read_template);
    let store = redprints_of(host);
    match runtime::template_step(
        &command,
        gadget,
        gadget_plan,
        storage,
        storage_payload.as_ref(),
        &store,
    ) {
        runtime::TemplateOutcome::Store {
            payload,
            replace_with_template,
            register_redprint,
        } => {
            let next = if replace_with_template {
                MANAGER_ITEMS
                    .get()
                    .and_then(|items| ItemStack::new(items.template, 1))
            } else {
                storage_stack.clone()
            };
            let Some(mut next) = next else {
                say(host, player, "Template Manager: slot 1 is empty");
                return;
            };
            write_template(&mut next, &payload);
            let written = host.transaction(|host, tx| {
                manager.set_item_slot(
                    host,
                    tx,
                    u32::try_from(runtime::TEMPLATE_STORAGE_SLOT).unwrap_or(u32::MAX),
                    Some(next),
                )
            });
            match written {
                Ok(_) => {
                    let _ = manager.set_changed(host);
                    // A redprint's name joins the world store with its payload
                    // (upstream's addToRedprints, inside copyData).
                    if register_redprint {
                        let mut store = store;
                        let _ = store.register(payload.clone());
                        store_redprints(host, &store);
                    }
                    say(host, player, &runtime::template_saved_reply(&payload));
                }
                Err(_) => say(host, player, "Template Manager: the save was refused"),
            }
        }
        runtime::TemplateOutcome::Load { payload } => {
            let Some(mut stack) = gadget_stack else {
                say(host, player, "Template Manager: slot 0 is empty");
                return;
            };
            let mut state = read_state(&stack);
            match gadget {
                runtime::TemplateGadget::Copy => state.copy_plan = Some(payload.cells.clone()),
                runtime::TemplateGadget::Cut => state.cut_plan = Some(payload.cells.clone()),
                runtime::TemplateGadget::None => {}
            }
            write_state(&mut stack, &state);
            let written = host.transaction(|host, tx| {
                manager.set_item_slot(
                    host,
                    tx,
                    u32::try_from(runtime::TEMPLATE_GADGET_SLOT).unwrap_or(u32::MAX),
                    Some(stack),
                )
            });
            match written {
                Ok(_) => {
                    let _ = manager.set_changed(host);
                    say(host, player, &runtime::template_loaded_reply(&payload));
                }
                Err(_) => say(host, player, "Template Manager: the load was refused"),
            }
        }
        runtime::TemplateOutcome::List(payload) => {
            say(
                host,
                player,
                &runtime::template_list_reply(payload.as_ref()),
            );
        }
        runtime::TemplateOutcome::Refuse(line) => say(host, player, &line),
    }
}

/// Run one `/buildinggadgets2 redprint …` on the level's world store: list the
/// names, remove one, or give a player a redprint carrying it. Upstream gates
/// remove/give at LEVEL_ADMINS; the declared usages carry that level, so the
/// dispatcher refuses a player below it before this runs. `target` is the
/// resolved `<targets:player>` argument of a give.
fn run_redprint_command(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    command: runtime::RedprintCommand,
    target: Option<PlayerRef>,
) {
    let target_player = target.unwrap_or(player);
    let target = target_player
        .name(host)
        .unwrap_or_else(|| "the player".to_owned());
    let mut store = redprints_of(host);
    match runtime::redprint_step(&command, &mut store) {
        runtime::RedprintOutcome::List(names) => {
            say(host, player, &runtime::redprint_list_reply(&names));
        }
        runtime::RedprintOutcome::Removed(payload) => {
            store_redprints(host, &store);
            say(
                host,
                player,
                &runtime::redprint_removed_reply(&payload.name),
            );
        }
        runtime::RedprintOutcome::RemoveFailed(name) => {
            say(host, player, &runtime::redprint_remove_failed_reply(&name));
        }
        runtime::RedprintOutcome::Give(payload) => {
            let Some(items) = MANAGER_ITEMS.get() else {
                say(host, player, "Redprint: the items did not register");
                return;
            };
            let Some(mut stack) = ItemStack::new(items.redprint, 1) else {
                say(host, player, "Redprint: the item did not register");
                return;
            };
            write_template(&mut stack, &payload);
            match target_player.give_stack(host, stack) {
                Ok(()) => say(host, player, &runtime::redprint_given_reply(&payload)),
                Err(_) => say(
                    host,
                    player,
                    &runtime::redprint_give_failed_reply(&payload.name, &target),
                ),
            }
        }
        runtime::RedprintOutcome::GiveFailed(name) => {
            say(
                host,
                player,
                &runtime::redprint_give_failed_reply(&name, &target),
            );
        }
    }
}

/// The manager's container: two slots every face reaches, as upstream's
/// `TemplateManagerHandler` is exposed through one block capability, and the
/// manager's own menu (upstream's `TemplateManagerContainer`).
fn manager_container() -> ModContainer {
    let all: Vec<usize> = (0..runtime::TEMPLATE_SLOTS).collect();
    ModContainer {
        slots: runtime::TEMPLATE_SLOTS,
        faces: std::array::from_fn(|_| all.clone()),
        inputs: all.clone(),
        outputs: all,
        menu: Some(runtime::TEMPLATE_MENU.to_owned()),
    }
}

/// The manager's screen: its two own slots at the container's positions and the
/// player inventory below. The title and the inventory label are the engine's.
fn manager_screen() -> Screen {
    Screen {
        width: runtime::TEMPLATE_SCREEN_WIDTH,
        height: runtime::TEMPLATE_SCREEN_HEIGHT,
        // At pin ee172b7 `Screen.slots` is `Vec<Option<[f32; 2]>>` again (the
        // empty-slot icons and equipment slots moved to `ScreenExtras`): this
        // port draws no icons, so each own slot is its position.
        slots: runtime::template_screen_slots(),
        inventory_y: runtime::TEMPLATE_INVENTORY_Y,
        inventory_x: runtime::TEMPLATE_INVENTORY_X,
        own_labels: false,
        own_background: false,
        ..Screen::default()
    }
}

/// Declare the Template Manager: its block entity type and Part, its menu, and its
/// two-slot container. The block and its items are content (`data/`), so the keys
/// resolve here.
pub fn declare_template_manager(registrar: &mut dyn Registrar, context: &RegistrationContext) {
    let items = ManagerItems {
        copy: registrar.item_key(runtime::COPY_GADGET),
        cut: registrar.item_key(runtime::CUT_GADGET),
        paper: registrar.item_key("minecraft:paper"),
        template: registrar.item_key(runtime::TEMPLATE_ITEM),
        redprint: registrar.item_key(runtime::REDPRINT_ITEM),
    };
    let _ = MANAGER_ITEMS.set(items);
    let block = registrar.block_key(runtime::TEMPLATE_MANAGER);
    let kind = registrar
        .block_entity_type(runtime::TEMPLATE_MANAGER)
        .blocks(&[runtime::TEMPLATE_MANAGER])
        .build();
    if let Err(error) = registrar.block_entity_part(&kind, TemplateManagerPart) {
        context.refuse(&error.to_string());
    }
    registrar.menu_part(runtime::TEMPLATE_MENU, TemplateMenu);
    registrar.block_container(&block, manager_container());
}

/// The Template Manager's behaviour. The container declaration owns the two item
/// slots; this Part answers what the block entity adds: its empty saved compound,
/// the per-slot admission of the automation paths, the placement facing and the
/// menu's screen.
pub struct TemplateManagerPart;

#[mod_api::horizon_part]
impl BlockPart for TemplateManagerPart {
    /// `TemplateManager.getStateForPlacement`: the block faces the player,
    /// `context.getHorizontalDirection().getOpposite()`.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        if level.state_block(event.state) != Some(runtime::TEMPLATE_MANAGER) {
            return None;
        }
        // `BlockPlaceContext`'s player yaw, `PlacementContext.source` since pin c666da0
        // (it was a direct `context.yaw` field before): a directional placer has no view.
        let yaw = match event.context.source {
            mod_api::PlacementSource::Player { yaw, .. } => yaw,
            _ => 0.0,
        };
        let facing = runtime::placed_facing(runtime::facing_from_yaw(yaw));
        let name = runtime::facing_name(facing)?;
        Some(level.state_with_property(event.state, "facing", name))
    }

    /// `TemplateManager.useWithoutItem`: open the manager's menu for the clicking
    /// player. The engine opens a mod block's menu only when the mod asks for it
    /// (a vanilla container's own use does it for its block), so this call is the
    /// manager's whole open path.
    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let player = host.player(event.click.player)?;
        let say = |host: &mut dyn ServerHost, line: &str| {
            let _ = player.action_bar(host, Text::literal(line.to_owned()));
        };
        let Some(level) = host.level(event.click.dimension.key().id()) else {
            say(host, "Template Manager: no level");
            return None;
        };
        let Some(entity) = host.block_entity(level, event.click.pos) else {
            say(host, "Template Manager: no block entity");
            return None;
        };
        match player.open_menu(host, entity) {
            Ok(true) => Some(InteractionResult::Success),
            Ok(false) => {
                say(host, "Template Manager: the menu was refused");
                None
            }
            Err(_) => {
                say(host, "Template Manager: the block entity is stale");
                None
            }
        }
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for TemplateManagerPart {
    /// `EntityBlock.newBlockEntity`: an empty saved compound. The slots live in the
    /// declared container, not here.
    fn block_entity(
        &self,
        _level: LevelSide,
        _event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        Some(Compound::new())
    }

    /// `TemplateManagerHandler.isItemValid`, on every shared container insertion
    /// path (a hopper, a dropper, `/loot insert`).
    fn can_place_item(&self, event: &mut CanPlaceItemEvent<'_>) -> Option<bool> {
        let slot = usize::try_from(event.slot).unwrap_or(usize::MAX);
        let occupied = event
            .entity
            .items
            .get(slot)
            .is_some_and(std::option::Option::is_some);
        // Upstream's handler caps each slot at one item for every insert path:
        // an occupied slot takes nothing and a stack of two cannot land as one.
        Some(
            runtime::template_slot_accepts(slot, stack_kind(event.stack))
                && !occupied
                && event.stack.count() == runtime::TEMPLATE_SLOT_LIMIT,
        )
    }

    /// `TemplateManagerContainer`'s screen: the two own slots and the player's
    /// inventory.
    fn screen(&self, _host: &dyn Host, _event: &mut ScreenEvent<'_>) -> Option<Screen> {
        Some(manager_screen())
    }
}

/// The manager menu's slot rules: upstream's per-slot admission and its
/// one-item limit for both own slots.
pub struct TemplateMenu;

#[mod_api::horizon_part]
impl MenuPart for TemplateMenu {
    fn menu_slot_rules(&self, _host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.menu != runtime::TEMPLATE_MENU || event.slot >= runtime::TEMPLATE_SLOTS {
            return;
        }
        event.may_place = runtime::template_slot_accepts(event.slot, stack_kind(event.stack));
        event.max_stack = runtime::TEMPLATE_SLOT_LIMIT;
    }
}

#[cfg(test)]
mod template_manager_tests {
    use super::*;

    #[test]
    fn the_manager_container_is_two_slots_reached_from_every_face() {
        let container = manager_container();
        assert_eq!(container.slots, runtime::TEMPLATE_SLOTS);
        for face in &container.faces {
            assert_eq!(*face, vec![0, 1], "a face must reach both slots");
        }
        assert_eq!(container.inputs, vec![0, 1]);
        assert_eq!(container.outputs, vec![0, 1]);
        assert_eq!(container.menu.as_deref(), Some(runtime::TEMPLATE_MENU));
    }

    #[test]
    fn a_template_payload_round_trips_through_its_tag() {
        let payload = runtime::TemplatePayload {
            uuid: 0x0123_4567_89ab_cdef_0123_4567_89ab_cdef,
            name: "rig".to_owned(),
            cells: vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
        };
        assert_eq!(
            template_from_tag(&template_tag(&payload)),
            Some(payload),
            "both halves of the UUID survive the tag encoding"
        );
    }

    #[test]
    fn a_malformed_template_tag_reads_as_no_template() {
        assert_eq!(
            template_from_tag(&Tag::compound(Vec::<(&str, Tag)>::new())),
            None
        );
        assert_eq!(
            template_from_tag(&Tag::compound(vec![
                ("name", Tag::String("rig".into())),
                ("cells", Tag::List(vec![Tag::List(vec![Tag::Int(0)])])),
            ])),
            None,
            "a cell that is not three integers is refused"
        );
    }

    #[test]
    fn the_manager_screen_is_the_two_declared_slots() {
        let screen = manager_screen();
        assert_eq!(
            (screen.width, screen.height),
            (
                runtime::TEMPLATE_SCREEN_WIDTH,
                runtime::TEMPLATE_SCREEN_HEIGHT
            )
        );
        assert_eq!(
            (screen.inventory_x, screen.inventory_y),
            (runtime::TEMPLATE_INVENTORY_X, runtime::TEMPLATE_INVENTORY_Y)
        );
        assert_eq!(
            screen.slots,
            vec![Some([132.0, 18.0]), Some([132.0, 63.0])],
            "the two own slots at the Java container's positions"
        );
        assert!(!screen.own_labels);
        assert!(!screen.own_background);
    }

    #[test]
    fn the_redprint_store_round_trips_through_its_attachment_codec() {
        let mut store = runtime::RedprintStore::default();
        store.register(runtime::TemplatePayload {
            uuid: 3,
            name: "rig".to_owned(),
            cells: vec![[0, 150, 0], [1, 150, 0], [2, 150, 0]],
        });
        store.register(runtime::TemplatePayload {
            uuid: 9,
            name: "one".to_owned(),
            cells: vec![[4, 150, 5]],
        });
        let saved = encode_redprints(&store).expect("a store encodes");
        assert_eq!(decode_redprints(&saved).expect("a store decodes"), store);
    }

    #[test]
    fn a_saved_entry_without_a_uuid_gets_a_fresh_one() {
        let saved = Tag::compound(vec![(
            "old",
            Tag::compound(vec![
                ("name", Tag::String("old".into())),
                (
                    "cells",
                    Tag::List(vec![Tag::List(vec![
                        Tag::Int(0),
                        Tag::Int(150),
                        Tag::Int(0),
                    ])]),
                ),
            ]),
        )]);
        let Tag::Compound(saved) = saved else {
            unreachable!("a compound")
        };
        let store = decode_redprints(&saved).expect("a store decodes");
        assert_eq!(store.names(), vec!["old".to_owned()]);
        assert!(store.uuid_of("old").is_some_and(|uuid| uuid != 0));
    }

    #[test]
    fn a_malformed_redprint_entry_is_skipped() {
        let good = runtime::TemplatePayload {
            uuid: 5,
            name: "good".to_owned(),
            cells: vec![[0, 150, 0]],
        };
        let saved = Tag::compound(vec![
            ("good", template_tag(&good)),
            (
                "bad",
                Tag::compound(vec![("name", Tag::String("bad".into()))]),
            ),
        ]);
        let Tag::Compound(saved) = saved else {
            unreachable!("a compound")
        };
        let store = decode_redprints(&saved).expect("a bad entry does not fail the store");
        assert_eq!(store.names(), vec!["good".to_owned()]);
        assert_eq!(store.get("good"), Some(&good));
    }
}

#[cfg(test)]
mod anchor_tests {
    use super::*;

    #[test]
    fn the_anchor_tag_round_trips_its_side() {
        let anchor = runtime::Anchor {
            pos: [1, 150, 2],
            cells: vec![[0, 0, 0], [1, 0, 0]],
            side: Some([0, 0, 1]),
        };
        assert_eq!(
            anchor_from_tag(&anchor_tag(&anchor)),
            Some(anchor),
            "the hit side survives the component encoding"
        );
    }

    #[test]
    fn an_anchor_tag_without_a_side_reads_no_side() {
        let tag = Tag::compound(vec![
            ("pos", plan_row([1, 150, 2])),
            ("list", plan_rows(&[[0, 0, 0]])),
        ]);
        assert_eq!(
            anchor_from_tag(&tag),
            Some(runtime::Anchor {
                pos: [1, 150, 2],
                cells: vec![[0, 0, 0]],
                side: None,
            }),
            "a component written before the side existed still reads its position and list"
        );
    }
}

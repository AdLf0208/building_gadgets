# Building Gadgets 2 - carried content

The package carries the mod's own assets and data beside its code (one flat
`.hmod`): 54 content files under `assets/buildinggadgets2/` and
`data/buildinggadgets2/`.

| Path | What |
|---|---|
| `data/buildinggadgets2/horizon/item/` | seven item behaviour rows: `gadget_building`, `gadget_destruction`, `gadget_exchanging`, `gadget_copy_paste`, `gadget_cut_paste`, `template`, `redprint` (templates over vanilla items, `max_stack_size` where the jar sets it) |
| `data/buildinggadgets2/horizon/block/` | `template_manager` (facing property, the jar's hardness) |
| `data/buildinggadgets2/horizon/menu/` | `template_manager` - the manager's menu type: two own slots, declared so the block's menu can open |
| `data/buildinggadgets2/horizon/creative_tab/` | the mod's creative tab |
| `data/buildinggadgets2/recipe/` | six crafting recipes (the five gadgets and the Template Manager), the jar's shapes with `c:` tags resolved to concrete items |
| `data/buildinggadgets2/advancement/recipes/misc/` | one recipe-unlock advancement per recipe |
| `data/buildinggadgets2/loot_table/blocks/` | the Template Manager's self-drop |
| `data/buildinggadgets2/tags/block/deny.json` | the mod's own `buildinggadgets2:deny` tag, carried verbatim |
| `assets/buildinggadgets2/items/` | 26.3 item definitions (eight) |
| `assets/buildinggadgets2/models/item/`, `models/block/` | item models for the five gadgets, the template, the redprint and the manager block model |
| `assets/buildinggadgets2/blockstates/` | the Template Manager's blockstate |
| `assets/buildinggadgets2/textures/` | seven 16x16 item textures, four manager block textures - all the jar's own, byte-identical (MIT) |
| `assets/buildinggadgets2/lang/en_us.json` | the item, block and message names |

Everything else the mod does is behaviour in `src/`; `notes.md` carries the
coverage table of which family is tested, not ported or blocked.

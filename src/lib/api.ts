// Typed bridge to pob-core's Session. In the desktop app it's a Tauri command; in a browser
// (`npm run dev`, and the future web version) it's the same Rust compiled to WebAssembly.

import { call, fetchBuildCode } from "./api/bridge";
import type { EngineResult } from "./api/engine";
import type { AllocMode, BuildView, ConfigValue, Conversion, ImportReport, Item, ItemData, ItemView, LoadoutPart, ModFamily, MoreCandidate, PeekedBuild, PlanTargets, PowerTargets, Preview, Rarity, RuneOption, SkillData, SkillGroup, Slot, TreeData, TreeNode, VersusView } from "./api/types";

export * from "./api/types";
export * from "./api/engine";

type Created = { view: BuildView; item: number };

export const api = {
  /** Path of Building's name for a gear slot. */
  tradeSlot: (slot: Slot) => call<string>("trade_slot", { slot }),
  /** The trade site address that opens `query` in `league`. */
  tradeUrl: (league: string, query: string) => call<string>("trade_url", { league, query }),
  engineXml: () => call<string>("engine_xml"),
  powerTargets: (set: AllocMode = 0) => call<PowerTargets>("power_targets", { set }),
  planTargets: (remove: number[], steps: number[], set: AllocMode = 0) => call<PlanTargets>("plan_targets", { remove, steps, set }),
  applyPlan: (remove: number[], steps: number[], set: AllocMode = 0) => call<BuildView>("apply_plan", { remove, steps, set }),
  engineItem: (item: Item) => call<{ slot: string | null; text: string; itemId: number }>("engine_item", { item }),
  setEngineResult: (xml: string, result: EngineResult) => call<BuildView>("set_engine_result", { xml, result }),
  setEngineCosts: (xml: string, costs: EngineResult) => call<BuildView>("set_engine_costs", { xml, costs }),
  tree: () => call<TreeData>("get_tree").then(nameClassStarts),
  linkUrl: (link: string) => call<string>("link_url", { link }),
  fetchBuildCode,
  importPreview: (code: string) => call<ImportReport>("import_preview", { code }),
  importBuild: (code: string) => call<{ view: BuildView; report: ImportReport }>("import_build", { code }),
  exportBuild: () => call<string>("export_build"),
  // Someone else's build, to compare against.
  versusLoad: (code: string) => call<{ view: VersusView; report: ImportReport }>("versus_load", { code }),
  versusGet: () => call<VersusView | null>("versus_get"),
  versusClear: () => call<null>("versus_clear"),
  /** The build as a Path of Building code (and the XML it encodes). */
  exportCode: () => call<{ code: string; xml: string }>("export_code"),
  loadBuild: (json: string) => call<BuildView>("load_build", { json }),
  build: () => call<BuildView>("get_build"),
  setClass: (cls: string, ascendancy: string | null) =>
    call<BuildView>("set_class", { class: cls, ascendancy }),
  /** `attribute`: Strength, Dexterity or Intelligence (option index) for the attribute passives
   *  the click allocates. */
  toggle: (node: number, set: AllocMode = 0, attribute?: number) =>
    call<BuildView>("toggle_node", { node, set, attribute: attribute ?? null }),
  /** One pick for every attribute passive in `nodes`: a single change to the build. */
  chooseAttribute: (nodes: number[], choice: number) =>
    call<BuildView>("choose_attribute", { nodes, choice }),
  setMeta: (name: string, level: number) => call<BuildView>("set_meta", { name, level }),
  setLevelAuto: (on: boolean) => call<BuildView>("set_level_auto", { on }),
  reset: () => call<BuildView>("reset_tree"),
  /** Add an empty build on the newest tree to the build list and open it. */
  newBuild: () => call<BuildView>("new_build"),
  /** Take back the last change to the open build, or put back the last one undone. */
  undo: () => call<BuildView>("undo"),
  redo: () => call<BuildView>("redo"),
  switchBuild: (id: string) => call<BuildView>("switch_build", { id }),
  duplicateBuild: () => call<BuildView>("duplicate_build"),
  /** `deleted` is the build's saved JSON, for restoreBuild (Undo). */
  deleteBuild: (id: string) => call<{ view: BuildView; deleted: string }>("delete_build", { id }),
  restoreBuild: (json: string) => call<BuildView>("restore_build", { json }),
  /** Another saved build's passives (tree compare). */
  peekBuild: (id: string) => call<PeekedBuild>("peek_build", { id }),
  // Loadouts.
  switchLoadout: (index: number) => call<BuildView>("switch_loadout", { index }),
  newLoadout: (name?: string) => call<BuildView>("new_loadout", { name: name ?? null }),
  renameLoadout: (index: number, name: string) => call<BuildView>("rename_loadout", { index, name }),
  deleteLoadout: (index: number) => call<BuildView>("delete_loadout", { index }),
  /** Point the active loadout's part at set `index`, or at its own new copy (null). */
  setLoadoutPart: (part: LoadoutPart, index: number | null) => call<BuildView>("set_loadout_part", { part, index }),
  peekLoadout: (index: number) => call<PeekedBuild>("peek_loadout", { index }),
  preview: (node: number, set: AllocMode = 0) => call<Preview>("preview", { node, set }),
  getMore: (template: string, set: AllocMode = 0) => call<MoreCandidate[]>("get_more", { template, set }),

  itemData: () => call<ItemData>("get_items"),
  /** The area levels of the campaign quests that give 2 passive points each, as the core counts them. */
  questPointLevels: () => call<number[]>("quest_point_levels"),
  pasteItem: (text: string, slot?: Slot) => call<Created>("paste_item", { text, slot: slot ?? null }),
  /** Created unequipped unless `slot` is given. */
  /** `made`: its name and mods (tier ids, each at `roll`, 0 to 1) from the start, as one change. */
  newItem: (base: string, rarity: Rarity, itemLevel?: number, slot?: Slot, made?: { name?: string; mods?: string[]; roll?: number }) =>
    call<Created>("new_item", { base, rarity, itemLevel: itemLevel ?? null, slot: slot ?? null, ...made }),
  newUnique: (name: string, slot?: Slot, itemLevel?: number) => call<Created>("new_unique", { name, slot: slot ?? null, itemLevel: itemLevel ?? null }),
  updateItem: (item: Item) => call<BuildView>("update_item", { item }),
  addMod: (item: number, modId: string, roll: number) => call<BuildView>("add_mod", { item, modId, roll }),
  removeLine: (item: number, index: number) => call<BuildView>("remove_line", { item, index }),
  equip: (item: number, slot: Slot) => call<BuildView>("equip", { item, slot }),
  setSockets: (item: number, count: number) => call<BuildView>("set_sockets", { item, count }),
  setRune: (item: number, index: number, rune: string | null) => call<BuildView>("set_rune", { item, index, rune }),
  runesFor: (item: number) => call<RuneOption[]>("runes_for", { item }),
  socketJewel: (node: number, item: number) => call<BuildView>("socket_jewel", { node, item }),
  unsocketJewel: (node: number) => call<BuildView>("unsocket_jewel", { node }),
  setOtherSlot: (name: string, item: number | null) => call<BuildView>("set_other_slot", { name, item }),
  unequip: (slot: Slot) => call<BuildView>("unequip", { slot }),
  /** Switch the flask or charm in `slot` on or off: Path of Building counts it only while it is on. */
  setSlotActive: (slot: Slot, on: boolean) => call<BuildView>("set_slot_active", { slot, on }),
  deleteItem: (item: number) => call<BuildView>("delete_item", { item }),
  modPool: (item: number) => call<ModFamily[]>("mod_pool", { item }),
  /** The mods any item of a base can roll. */
  basePool: (base: string) => call<ModFamily[]>("mod_pool", { base }),
  skillData: () => call<SkillData>("get_skills"),
  setQuestSpirit: (on: boolean) => call<BuildView>("set_quest_spirit", { on }),
  setMartyrPoint: (on: boolean) => call<BuildView>("set_martyr_point", { on }),
  addSkill: (gem: string, level?: number) => call<{ view: BuildView; group: number }>("add_skill", level === undefined ? { gem } : { gem, level }),
  removeSkill: (group: number) => call<BuildView>("remove_skill", { group }),
  restoreSkill: (skill: SkillGroup, index: number) => call<BuildView>("restore_skill", { skill, index }),
  setConfig: (name: string, value: ConfigValue | null) => call<BuildView>("set_config", { name, value }),
  /** `active`: which of the group's skills is main (0 = its own, 1… = socketed); omitted: unchanged. */
  setMainGroup: (group: number, active?: number) => call<BuildView>("set_main_group", { group, active: active ?? null }),
  toggleSkill: (group: number) => call<BuildView>("toggle_skill", { group }),
  /** The weapon sets a skill is used with: any of sets I, II and III (never none). */
  setSkillSets: (group: number, set1: boolean, set2: boolean, set3: boolean) => call<BuildView>("set_skill_sets", { group, set1, set2, set3 }),
  setGem: (group: number, support: number | null, level: number, quality: number, socketed: number | null = null) =>
    call<BuildView>("set_gem", { group, support, level, quality, socketed }),
  addSocketed: (group: number, gem: string) => call<BuildView>("add_socketed", { group, gem }),
  removeSocketed: (group: number, index: number) => call<BuildView>("remove_socketed", { group, index }),
  socketableSkills: (group: number) => call<string[]>("socketable_skills", { group }),
  addSupport: (group: number, gem: string) => call<BuildView>("add_support", { group, gem }),
  removeSupport: (group: number, index: number) => call<BuildView>("remove_support", { group, index }),
  /** Swap the support at `index` for `gem`, as one change. */
  replaceSupport: (group: number, index: number, gem: string) => call<BuildView>("replace_support", { group, index, gem }),
  compatibleSupports: (group: number) => call<string[]>("compatible_supports", { group }),
  convertPreview: (to?: string) => call<Conversion>("convert_preview", { to: to ?? null }),
  convertTree: (to?: string) => call<BuildView>("convert_tree", { to: to ?? null }),
  previewItem: (item: Item) => call<Record<string, number>>("preview_item", { item }),
  setWeaponSet: (set: number) => call<BuildView>("set_weapon_set", { set }),
  /** Empty weapon set III: its passives taken off, its weapon and offhand out (one undo step). */
  clearSet3: () => call<BuildView>("clear_set3"),
  /** Swap the prefix/suffix at `index` for another tier of its mod, rolled at `roll` (0..1). */
  setModTier: (item: number, index: number, modId: string, roll: number) => call<BuildView>("set_mod_tier", { item, index, modId, roll }),
  // Comparing items that aren't in the build.
  parseItem: (text: string) => call<{ item: Item; view: ItemView }>("parse_item", { text }),
  draftItem: (base: string, rarity: Rarity, itemLevel?: number) =>
    call<{ item: Item; view: ItemView }>("draft_item", { base, rarity, itemLevel: itemLevel ?? null }),
  draftUnique: (name: string) => call<{ item: Item; view: ItemView }>("draft_unique", { name }),
  /** `estimate: false` skips Doryani's own values (null) when PoB's engine will do the numbers. */
  compareItem: (item: Item, slot: Slot, estimate = true) =>
    call<{ pobSlot: string; text: string; itemId: number; values: Record<string, number> | null }>("compare_item", { item, slot, estimate }),
  values: () => call<Record<string, number>>("values"),
  /** Take an item into the build with a new id: equipped in `slot`, or unequipped. */
  addItem: (item: Item, slot?: Slot) => call<Created>("add_item", { item, slot: slot ?? null }),
  restoreItem: (item: Item, slot?: Slot) => call<BuildView>("restore_item", { item, slot: slot ?? null }),
};

/** Whose version of a passive a build gets: its class and its ascendancy. */
export type Who = { cls: string | null; asc: string | null };

/** The version of a passive `who` gets: the class's (1.0 swaps passives near a shared class
 *  start: a Duelist's Attack Damage is a Mercenary's Projectile Damage), else the ascendancy's
 *  (an Abyssal Lich's Lich passives), in the order Path of Building tries them. */
export function variantFor(n: TreeNode, who: Who) {
  const keyed = (key: string | null) => (key ? n.variants?.find((x) => x.ascendancy === key) : undefined);
  return keyed(who.cls) ?? keyed(who.asc);
}

/** A class start is named in the tree data by the PoE1 class that held it ("MARAUDER", "TEMPLAR",
 *  "SIX" for the Shadow's): name it by the classes of this tree that start there, as the chart's
 *  label does ("Shadow · Monk"), so the tooltip and search say the same (#650). */
export function nameClassStarts(tree: TreeData): TreeData {
  for (const n of tree.nodes) {
    if (n.kind !== "classStart") continue;
    const names = tree.classes.filter((c) => c.startNode === n.id).map((c) => c.name);
    if (names.length) n.name = names.join(" · ");
  }
  return tree;
}

/** Name/stats/icon as they apply to the build's class and ascendancy (class-switched passives,
 *  Abyssal Lich overrides). */
export function nodeView(n: TreeNode, who: Who, choice?: number) {
  const v = variantFor(n, who);
  const opt = choice !== undefined ? n.options?.[choice] : undefined;
  // A "choose one" passive is its picked variant, else its first (what taking it gives).
  const pick = n.choices?.length ? (n.choices[choice ?? 0] ?? n.choices[0]) : undefined;
  return {
    name: v?.name ?? n.name,
    stats: pick?.stats ?? opt?.stats ?? v?.stats ?? n.stats,
    icon: pick?.icon ?? v?.icon ?? n.icon,
  };
}

/** Does passive `n` mention `q` (lowercase) as `who` sees it? A class-switched passive is found
 *  by the build's own version only, but a "choose one" passive by every variant the player could
 *  pick (#573), the picked one (`choice`) first. Null for no match, else the variant whose name or
 *  lines matched (no variant when the passive's own name or text did). */
export function textHit(n: TreeNode, who: Who, q: string, choice?: number): { variant?: string } | null {
  const v = nodeView(n, who);
  const has = (name: string, stats: string[]) => name.toLowerCase().includes(q) || stats.some((s) => s.toLowerCase().includes(q));
  if (!n.choices || n.choices.length < 2) return has(v.name, v.stats) ? {} : null;
  if (v.name.toLowerCase().includes(q)) return {};
  const picked = n.choices[choice ?? 0] ?? n.choices[0];
  for (const c of [picked, ...n.choices.filter((c) => c !== picked)]) if (has(c.name, c.stats)) return { variant: c.name };
  return null;
}

/** Passives a 1.0 choose-one passive keeps out of sight (#566). The Master at Arms's warbands put
 *  each warband's passives (named in their icons: MasterAtArmsRedblade1…) and a "Select a Warband"
 *  placeholder in the same spots, linked to Lessons in War: as in the game, the placeholders show
 *  until it is taken, then only the warband it became (the pick, else the first). Allocated ones
 *  always show. */
export function hiddenByChoice(nodes: TreeNode[], allocated: Set<number>, picks: Record<string, number>): Set<number> {
  const hidden = new Set<number>();
  const byId = new Map(nodes.map((n) => [n.id, n]));
  for (const c of nodes) {
    if (!c.choices || c.choices.length < 2) continue;
    const linked = new Set(c.edges.map((e) => e.to));
    for (const n of nodes) if (n.edges.some((e) => e.to === c.id)) linked.add(n.id);
    const names = c.choices.map((v) => v.name.toLowerCase());
    const members = new Map<number, number>();
    for (const id of linked) {
      const n = byId.get(id);
      const file = n?.icon?.split("/").pop()?.toLowerCase() ?? "";
      const i = names.findIndex((v) => v && file.includes(v));
      if (n && n.ascendancy === c.ascendancy && i >= 0) members.set(id, i);
    }
    if (!members.size) continue;
    const spots = [...members.keys()].map((id) => byId.get(id)!);
    const taken = allocated.has(c.id);
    const pick = picks[c.id] ?? 0;
    for (const [id, i] of members) if (!(taken && i === pick)) hidden.add(id);
    if (taken)
      for (const n of nodes)
        if (n.ascendancy === c.ascendancy && n.id !== c.id && !members.has(n.id) && spots.some((m) => Math.hypot(m.x - n.x, m.y - n.y) < 4)) hidden.add(n.id);
  }
  for (const id of allocated) hidden.delete(id);
  return hidden;
}

export function availableTo(n: TreeNode, asc: string | null): boolean {
  if (!n.ascendancy) return true;
  return n.ascendancy === asc || !!n.variants?.some((v) => v.ascendancy === asc);
}

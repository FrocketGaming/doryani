// ---------------------------------------------------------------------------------------
// Gear slots
// ---------------------------------------------------------------------------------------

use super::data::{ItemBase, Items};
use super::model::{Item, Rarity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Slot {
    Weapon,
    Offhand,
    /// Weapon set II (weapon swap).
    Weapon2,
    Offhand2,
    /// Weapon set III, which a passive gives (the Master at Arms's Manifold Master): Path of
    /// Building's "Weapon 1 Set 3" and "Weapon 2 Set 3".
    Weapon3,
    Offhand3,
    Helmet,
    BodyArmour,
    Gloves,
    Boots,
    Amulet,
    Ring1,
    Ring2,
    /// The third ring a passive opens (the Ritualist's Unfurled Finger, "+1 Ring Slot"); worn
    /// only while that passive counts (`Build::worn`), as Path of Building's "Ring 3".
    Ring3,
    Belt,
    LifeFlask,
    ManaFlask,
    Charm1,
    Charm2,
    Charm3,
    /// Charms 4 to 6, the second row a character with more than three charm slots fills.
    /// Path of Building 0.25 has no such slots and counts at most three charms (`Build::worn`).
    Charm4,
    Charm5,
    Charm6,
}

impl Slot {
    pub const ALL: [Slot; 23] = [
        Slot::Weapon, Slot::Offhand, Slot::Helmet, Slot::BodyArmour, Slot::Gloves,
        Slot::Boots, Slot::Amulet, Slot::Ring1, Slot::Ring2, Slot::Ring3, Slot::Belt,
        Slot::LifeFlask, Slot::ManaFlask, Slot::Charm1, Slot::Charm2, Slot::Charm3, Slot::Charm4, Slot::Charm5, Slot::Charm6,
        Slot::Weapon2, Slot::Offhand2, Slot::Weapon3, Slot::Offhand3,
    ];

    /// A weapon set's slots only count while that set is active (0 = I, 1 = II, 2 = III).
    pub fn weapon_set(self) -> Option<u8> {
        match self {
            Slot::Weapon | Slot::Offhand => Some(0),
            Slot::Weapon2 | Slot::Offhand2 => Some(1),
            Slot::Weapon3 | Slot::Offhand3 => Some(2),
            _ => None,
        }
    }

    /// Flask and charm slots: Path of Building counts what is in one only while it is switched
    /// on (upstream ItemSlotControl's activate box).
    pub fn switchable(self) -> bool {
        matches!(
            self,
            Slot::LifeFlask | Slot::ManaFlask | Slot::Charm1 | Slot::Charm2 | Slot::Charm3 | Slot::Charm4 | Slot::Charm5 | Slot::Charm6
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Slot::Weapon => "Weapon",
            Slot::Offhand => "Offhand",
            Slot::Weapon2 => "Weapon (set II)",
            Slot::Offhand2 => "Offhand (set II)",
            Slot::Weapon3 => "Weapon (set III)",
            Slot::Offhand3 => "Offhand (set III)",
            Slot::LifeFlask => "Life Flask",
            Slot::ManaFlask => "Mana Flask",
            Slot::Charm1 => "Charm 1",
            Slot::Charm2 => "Charm 2",
            Slot::Charm3 => "Charm 3",
            Slot::Charm4 => "Charm 4",
            Slot::Charm5 => "Charm 5",
            Slot::Charm6 => "Charm 6",
            Slot::Helmet => "Helmet",
            Slot::BodyArmour => "Body Armour",
            Slot::Gloves => "Gloves",
            Slot::Boots => "Boots",
            Slot::Amulet => "Amulet",
            Slot::Ring1 => "Ring 1",
            Slot::Ring2 => "Ring 2",
            Slot::Ring3 => "Ring 3",
            Slot::Belt => "Belt",
        }
    }

    /// A one-handed weapon that can be held in the off hand to dual wield: upstream's
    /// one_hand_weapon bases, spears aside.
    pub fn dual_wielded(item_type: &str) -> bool {
        matches!(item_type, "One Hand Sword" | "One Hand Axe" | "One Hand Mace" | "Dagger" | "Claw" | "Flail")
    }

    /// Whether `base` can go in this slot.
    pub fn accepts(self, base: &ItemBase) -> bool {
        let item_type = base.item_type.as_str();
        match self {
            Slot::LifeFlask => item_type == "Flask" && base.sub_type.as_deref() == Some("Life"),
            Slot::ManaFlask => item_type == "Flask" && base.sub_type.as_deref() == Some("Mana"),
            Slot::Charm1 | Slot::Charm2 | Slot::Charm3 | Slot::Charm4 | Slot::Charm5 | Slot::Charm6 => item_type == "Charm",
            Slot::Offhand2 | Slot::Offhand3 => Slot::Offhand.accepts(base),
            Slot::Weapon2 | Slot::Weapon3 => Slot::Weapon.accepts(base),
            Slot::Helmet => item_type == "Helmet",
            Slot::BodyArmour => item_type == "Body Armour",
            Slot::Gloves => item_type == "Gloves",
            Slot::Boots => item_type == "Boots",
            Slot::Amulet => item_type == "Amulet",
            Slot::Ring1 | Slot::Ring2 | Slot::Ring3 => item_type == "Ring",
            Slot::Belt => item_type == "Belt",
            // A sceptre is a weapon that is also held in the off hand, beside a one-handed
            // weapon, and so is a one-handed weapon other than a spear, to dual wield (upstream
            // ItemsTab.lua IsItemValidForSlot; #673); `hands_ok` rules out the rest.
            Slot::Offhand => matches!(item_type, "Shield" | "Focus" | "Quiver" | "Sceptre") || Self::dual_wielded(item_type),
            Slot::Weapon => matches!(
                item_type,
                "One Hand Sword" | "Two Hand Sword" | "One Hand Axe" | "Two Hand Axe" | "One Hand Mace"
                    | "Two Hand Mace" | "Bow" | "Crossbow" | "Staff" | "Wand" | "Sceptre" | "Spear"
                    | "Flail" | "Dagger" | "Claw" | "Talisman" | "Quarterstaff" | "Fishing Rod"
            ),
        }
    }
}

/// What a character's passives and worn items let its hands hold beyond the usual (upstream's
/// GiantsBlood, InstrumentsOfPower and LordOfTheWilds flags).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    /// Two-handed axes, maces and swords are held in one hand.
    pub giants_blood: bool,
    /// A focus is held with a staff.
    pub instruments_of_power: bool,
    /// A sceptre that isn't unique is held with a talisman.
    pub lord_of_the_wilds: bool,
}

impl Hands {
    /// From the lines of the passives and worn items that count (upstream's ModParser wording).
    pub fn of<'a>(lines: impl Iterator<Item = &'a str>) -> Self {
        let mut hands = Self::default();
        for line in lines {
            match line.trim().to_ascii_lowercase().as_str() {
                "you can wield two-handed axes, maces and swords in one hand" => hands.giants_blood = true,
                "you can equip a focus while wielding a staff" => hands.instruments_of_power = true,
                "you can equip a non-unique sceptre while wielding a talisman" => hands.lord_of_the_wilds = true,
                _ => {}
            }
        }
        hands
    }
}

/// Equipped and spare items. Lives on the build so it saves with it.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Gear {
    pub items: BTreeMap<u32, Item>,
    pub slots: BTreeMap<Slot, u32>,
    pub next_id: u32,
    /// Active weapon set: 0 = I, 1 = II, 2 = III.
    #[serde(default)]
    pub weapon_set: u8,
    /// Jewels in passive tree sockets: socket node id → item id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tree_sockets: BTreeMap<u32, u32>,
    /// Items in PoB slots Doryani has no slot for yet (e.g. "Gloves Jewel Socket 1"): name → item id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub other_slots: BTreeMap<String, u32>,
    /// Flasks and charms switched on (PoB counts their effects only when active).
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub active: BTreeSet<Slot>,
    /// What the gear set holds besides its slots, as PoB wrote it: the runes socketed on the
    /// character itself (`<RuneSlot>`, which PoB counts) and trade links for tree sockets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub set_kept: Vec<String>,
    /// What PoB writes on a gear slot besides its item: a note, a trade link. PoB slot name →
    /// attributes. Per gear set, like the slots.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slot_attrs: BTreeMap<String, BTreeMap<String, String>>,
    /// Attributes of PoB's <Items> element that Doryani doesn't model (an Items tab preference).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pob: BTreeMap<String, String>,
    /// Children of PoB's <Items> element besides items and gear sets (stat weights for the
    /// trade search), as PoB wrote them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<String>,
}

impl Gear {
    pub fn alloc_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    /// Forget the switch of a flask or charm slot that holds nothing now. A switch belongs to its
    /// slot, so an item put in a switched-on slot is on, as in Path of Building; but an empty slot
    /// can't be switched there, and its switch isn't written out, so it is let go of here.
    pub fn prune_active(&mut self) {
        let slots = &self.slots;
        self.active.retain(|s| slots.contains_key(s));
    }

    /// The first slot that accepts the item, preferring an empty one.
    pub fn default_slot(&self, items: &Items, item: &Item) -> Option<Slot> {
        let base = items.base(&item.base)?;
        // Ring 3 is only there with the passive that opens it: an item is put there by choice.
        // Weapon set III is only there with the passive that gives it: an item goes there by choice.
        let mut ok: Vec<Slot> = Slot::ALL.into_iter().filter(|s| !matches!(s, Slot::Ring3 | Slot::Weapon3 | Slot::Offhand3) && s.accepts(base)).collect();
        // A sceptre fits either hand. Unasked, it goes where weapons go (upstream's primary slot
        // for it is Weapon 1), not into an off hand a two-handed weapon may be blocking.
        if ok.contains(&Slot::Weapon) {
            ok.retain(|s| !matches!(s, Slot::Offhand | Slot::Offhand2 | Slot::Offhand3));
        }
        ok.iter().copied().find(|s| !self.slots.contains_key(s)).or(ok.first().copied())
    }

    /// Items that currently affect the character (the inactive weapon set doesn't).
    /// Two-handed conflicts never reach here: equipping resolves them (`resolve_hands`).
    pub fn equipped(&self) -> impl Iterator<Item = (Slot, &Item)> {
        self.slots
            .iter()
            .filter(|(s, _)| s.weapon_set().is_none_or(|w| w == self.weapon_set))
            .filter_map(|(s, id)| self.items.get(id).map(|i| (*s, i)))
    }

    fn base_of<'a>(&self, items: &'a Items, id: u32) -> Option<&'a ItemBase> {
        items.base(&self.items.get(&id)?.base)
    }

    /// Weapon slot that pairs with an offhand slot, and vice versa.
    fn partner(slot: Slot) -> Option<Slot> {
        match slot {
            Slot::Weapon => Some(Slot::Offhand),
            Slot::Offhand => Some(Slot::Weapon),
            Slot::Weapon2 => Some(Slot::Offhand2),
            Slot::Offhand2 => Some(Slot::Weapon2),
            Slot::Weapon3 => Some(Slot::Offhand3),
            Slot::Offhand3 => Some(Slot::Weapon3),
            _ => None,
        }
    }

    /// Whether a two-handed weapon of this type is held in one hand with Giant's Blood.
    fn giants(weapon: &ItemBase) -> bool {
        matches!(weapon.item_type.as_str(), "Two Hand Sword" | "Two Hand Axe" | "Two Hand Mace")
    }

    /// Whether `weapon` and `offhand` can be held together: two-handed weapons take both
    /// hands, except a bow, which pairs with a quiver; and a quiver needs a bow. `hands` is what
    /// the character's passives allow besides (upstream ItemsTab.lua IsItemValidForSlot).
    pub fn hands_ok(weapon: Option<&ItemBase>, offhand: &ItemBase, offhand_unique: bool, hands: Hands) -> Result<(), String> {
        let quiver = offhand.item_type == "Quiver";
        match weapon {
            Some(w) if w.item_type == "Bow" => {
                if quiver {
                    Ok(())
                } else {
                    Err(format!("A bow is two-handed: only a quiver fits beside it, not a {}.", offhand.item_type))
                }
            }
            Some(w) if w.item_type == "Talisman" && hands.lord_of_the_wilds => {
                if offhand.item_type == "Sceptre" && !offhand_unique {
                    Ok(())
                } else {
                    Err("Lord of the Wilds lets a talisman be held with a sceptre that isn't unique, and nothing else.".into())
                }
            }
            Some(w) if w.item_type == "Staff" && hands.instruments_of_power => {
                if offhand.item_type == "Focus" {
                    Ok(())
                } else {
                    Err(format!("Instruments of Power lets a staff be held with a focus, not a {}.", offhand.item_type))
                }
            }
            Some(w) if hands.giants_blood && Self::giants(w) => {
                if quiver {
                    Err(format!("A quiver needs a bow, not a {}.", w.item_type))
                } else {
                    Ok(())
                }
            }
            Some(w) if w.tags.iter().any(|t| t == "twohand") => {
                Err(format!("Your {} is two-handed, so the offhand slot is blocked.", w.item_type))
            }
            Some(w) if Slot::dual_wielded(&offhand.item_type) && matches!(w.item_type.as_str(), "Wand" | "Sceptre") => {
                Err(format!("A {} can't be dual wielded beside a {}.", offhand.item_type, w.item_type))
            }
            Some(w) if quiver => Err(format!("A quiver needs a bow, not a {}.", w.item_type)),
            _ => Ok(()),
        }
    }

    /// Check that `base` (of a unique item or not) may go in `slot` given what the other hand holds.
    pub fn check_hands(&self, items: &Items, slot: Slot, base: &ItemBase, unique: bool, hands: Hands) -> Result<(), String> {
        let Some(other) = Self::partner(slot) else { return Ok(()) };
        if matches!(slot, Slot::Offhand | Slot::Offhand2 | Slot::Offhand3) {
            let weapon = self.slots.get(&other).and_then(|id| self.base_of(items, *id));
            return Self::hands_ok(weapon, base, unique, hands);
        }
        Ok(())
    }

    /// Whether the off hand beside `weapon_slot` can hold anything at all.
    pub fn offhand_open(&self, items: &Items, weapon_slot: Slot, hands: Hands) -> bool {
        let Some(w) = self.slots.get(&weapon_slot).and_then(|id| self.base_of(items, *id)) else { return true };
        match w.item_type.as_str() {
            "Bow" => true,
            "Talisman" if hands.lord_of_the_wilds => true,
            "Staff" if hands.instruments_of_power => true,
            _ if hands.giants_blood && Self::giants(w) => true,
            _ => !w.tags.iter().any(|t| t == "twohand"),
        }
    }

    /// After a weapon is equipped, move an offhand it can't be held with to "not equipped".
    /// Returns the unequipped item id.
    pub fn resolve_hands(&mut self, items: &Items, weapon_slot: Slot, hands: Hands) -> Option<u32> {
        if !matches!(weapon_slot, Slot::Weapon | Slot::Weapon2 | Slot::Weapon3) {
            return None;
        }
        let off_slot = Self::partner(weapon_slot)?;
        let weapon = self.slots.get(&weapon_slot).and_then(|id| self.base_of(items, *id));
        let off_id = *self.slots.get(&off_slot)?;
        let off = self.base_of(items, off_id)?;
        let unique = self.items.get(&off_id).is_some_and(|i| i.rarity == Rarity::Unique);
        if Self::hands_ok(weapon, off, unique, hands).is_err() {
            self.slots.remove(&off_slot);
            return Some(off_id);
        }
        None
    }
}

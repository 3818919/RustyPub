use crate::pubfile::Kind;
use serde::Serialize;

#[derive(Serialize)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub offset: usize,
    pub width: usize,
    pub group: &'static str,
    pub options: &'static [(u32, &'static str)],
}

macro_rules! field {
    ($key:ident, $label:literal, $offset:literal, $width:literal, $group:literal $(, $options:ident)?) => {
        Field { key: stringify!($key), label: $label, offset: $offset, width: $width, group: $group, options: field!(@options $($options)?) }
    };
    (@options $options:ident) => { $options };
    (@options) => { &[] };
}

const ITEM_TYPES: &[(u32, &str)] = &[
    (0, "General"),
    (2, "Currency"),
    (3, "Heal"),
    (4, "Teleport"),
    (5, "Skin change"),
    (6, "EXP reward"),
    (7, "Stat reward"),
    (8, "Skill reward"),
    (9, "Key"),
    (10, "Weapon"),
    (11, "Shield"),
    (12, "Armor"),
    (13, "Hat"),
    (14, "Boots"),
    (15, "Gloves"),
    (16, "Accessory"),
    (17, "Belt"),
    (18, "Necklace"),
    (19, "Ring"),
    (20, "Armlet"),
    (21, "Bracer"),
    (22, "Alcohol"),
    (23, "Effect potion"),
    (24, "Hair dye"),
    (25, "Cure curse"),
    (26, "Title prompt"),
    (28, "Title certificate"),
];
const ITEM_SUBTYPES: &[(u32, &str)] = &[
    (0, "None"),
    (1, "Ranged"),
    (2, "Arrows"),
    (3, "Wings"),
    (4, "Two-handed"),
];
const RARITIES: &[(u32, &str)] = &[
    (0, "Normal"),
    (1, "Rare"),
    (2, "Legendary"),
    (3, "Epic"),
    (4, "Bound"),
    (5, "Cursed"),
];
const SIZES: &[(u32, &str)] = &[
    (0, "1 × 1"),
    (1, "1 × 2"),
    (2, "1 × 3"),
    (3, "1 × 4"),
    (4, "2 × 1"),
    (5, "2 × 2"),
    (6, "2 × 3"),
    (7, "2 × 4"),
];
const ELEMENTS: &[(u32, &str)] = &[
    (0, "None"),
    (1, "Light"),
    (2, "Dark"),
    (3, "Earth"),
    (4, "Air"),
    (5, "Water"),
    (6, "Fire"),
];
const NPC_TYPES: &[(u32, &str)] = &[
    (0, "Friendly"),
    (1, "Passive"),
    (2, "Aggressive"),
    (6, "Shop"),
    (7, "Inn"),
    (9, "Bank"),
    (10, "Barber"),
    (11, "Guild"),
    (12, "Priest"),
    (13, "Law"),
    (14, "Trainer"),
    (15, "Quest"),
];
const BOOLEAN: &[(u32, &str)] = &[(0, "No"), (1, "Yes")];
const SPELL_TYPES: &[(u32, &str)] = &[(0, "Heal"), (1, "Damage"), (2, "Bard")];
const SPELL_NATURES: &[(u32, &str)] = &[(0, "Spell"), (1, "Skill")];
const TARGET_RESTRICTIONS: &[(u32, &str)] = &[(0, "NPC only"), (1, "Friendly"), (2, "Opponent")];
const TARGET_TYPES: &[(u32, &str)] = &[(0, "Normal"), (1, "Self"), (3, "Group")];

const ITEMS: &[Field] = &[
    field!(type, "Type", 2, 1, "Item", ITEM_TYPES),
    field!(subtype, "Subtype", 3, 1, "Item", ITEM_SUBTYPES),
    field!(rarity, "Rarity", 4, 1, "Item", RARITIES),
    field!(weight, "Weight", 55, 1, "Item"),
    field!(size, "Inventory size", 57, 1, "Item", SIZES),
    field!(graphic, "Item graphic ID", 0, 2, "Graphics and behavior"),
    field!(spec1, "Special value 1", 32, 3, "Graphics and behavior"),
    field!(spec2, "Special value 2", 35, 1, "Graphics and behavior"),
    field!(spec3, "Special value 3", 36, 1, "Graphics and behavior"),
    field!(hp, "HP", 5, 2, "Combat stats"),
    field!(tp, "TP", 7, 2, "Combat stats"),
    field!(min_damage, "Min damage", 9, 2, "Combat stats"),
    field!(max_damage, "Max damage", 11, 2, "Combat stats"),
    field!(accuracy, "Accuracy", 13, 2, "Combat stats"),
    field!(evade, "Evade", 15, 2, "Combat stats"),
    field!(armor, "Armor", 17, 2, "Combat stats"),
    field!(return_damage, "Return damage", 19, 1, "Combat stats"),
    field!(strength, "Strength", 20, 1, "Attributes"),
    field!(intelligence, "Intelligence", 21, 1, "Attributes"),
    field!(wisdom, "Wisdom", 22, 1, "Attributes"),
    field!(agility, "Agility", 23, 1, "Attributes"),
    field!(constitution, "Constitution", 24, 1, "Attributes"),
    field!(charisma, "Charisma", 25, 1, "Attributes"),
    field!(element, "Element", 53, 1, "Elements", ELEMENTS),
    field!(element_damage, "Element damage", 54, 1, "Elements"),
    field!(light, "Light resistance", 26, 1, "Elements"),
    field!(dark, "Dark resistance", 27, 1, "Elements"),
    field!(earth, "Earth resistance", 28, 1, "Elements"),
    field!(air, "Air resistance", 29, 1, "Elements"),
    field!(water, "Water resistance", 30, 1, "Elements"),
    field!(fire, "Fire resistance", 31, 1, "Elements"),
    field!(level_req, "Level", 37, 2, "Requirements"),
    field!(class_req, "Class", 39, 2, "Requirements"),
    field!(str_req, "Strength", 41, 2, "Requirements"),
    field!(int_req, "Intelligence", 43, 2, "Requirements"),
    field!(wis_req, "Wisdom", 45, 2, "Requirements"),
    field!(agi_req, "Agility", 47, 2, "Requirements"),
    field!(con_req, "Constitution", 49, 2, "Requirements"),
    field!(cha_req, "Charisma", 51, 2, "Requirements"),
    field!(reserved56, "Byte 56", 56, 1, "Reserved"),
];

const NPCS: &[Field] = &[
    field!(type, "Type", 7, 2, "NPC", NPC_TYPES),
    field!(race, "Race ID", 2, 1, "NPC"),
    field!(boss, "Boss", 3, 2, "NPC", BOOLEAN),
    field!(child, "Child", 5, 2, "NPC", BOOLEAN),
    field!(behavior, "Behavior / vendor ID", 9, 2, "NPC"),
    field!(graphic, "NPC graphic ID", 0, 2, "NPC"),
    field!(level, "Level", 35, 1, "Combat stats"),
    field!(experience, "Experience", 36, 3, "Combat stats"),
    field!(hp, "HP", 11, 3, "Combat stats"),
    field!(tp, "TP", 14, 2, "Combat stats"),
    field!(min_damage, "Min damage", 16, 2, "Combat stats"),
    field!(max_damage, "Max damage", 18, 2, "Combat stats"),
    field!(accuracy, "Accuracy", 20, 2, "Combat stats"),
    field!(evade, "Evade", 22, 2, "Combat stats"),
    field!(armor, "Armor", 24, 2, "Combat stats"),
    field!(return_damage, "Return damage", 26, 1, "Combat stats"),
    field!(element, "Element", 27, 2, "Elements", ELEMENTS),
    field!(element_damage, "Element damage", 29, 2, "Elements"),
    field!(weakness, "Weakness", 31, 2, "Elements", ELEMENTS),
    field!(weakness_damage, "Weakness damage", 33, 2, "Elements"),
];

const SPELLS: &[Field] = &[
    field!(nature, "Nature", 9, 1, "Spell", SPELL_NATURES),
    field!(type, "Type", 11, 3, "Spell", SPELL_TYPES),
    field!(icon, "Icon ID", 0, 2, "Spell"),
    field!(graphic, "Effect graphic ID", 2, 2, "Spell"),
    field!(cast_time, "Cast time", 8, 1, "Casting"),
    field!(tp_cost, "TP cost", 4, 2, "Casting"),
    field!(sp_cost, "SP cost", 6, 2, "Casting"),
    field!(target, "Target", 18, 1, "Casting", TARGET_TYPES),
    field!(
        target_restrict,
        "Target restriction",
        17,
        1,
        "Casting",
        TARGET_RESTRICTIONS
    ),
    field!(target_time, "Target time", 19, 1, "Casting"),
    field!(max_level, "Max skill level", 21, 2, "Casting"),
    field!(element, "Element", 14, 1, "Effects", ELEMENTS),
    field!(element_power, "Element power", 15, 2, "Effects"),
    field!(min_damage, "Min damage", 23, 2, "Effects"),
    field!(max_damage, "Max damage", 25, 2, "Effects"),
    field!(accuracy, "Accuracy", 27, 2, "Effects"),
    field!(evade, "Evade", 29, 2, "Effects"),
    field!(armor, "Armor", 31, 2, "Effects"),
    field!(return_damage, "Return damage", 33, 1, "Effects"),
    field!(hp_heal, "HP heal", 34, 2, "Effects"),
    field!(tp_heal, "TP heal", 36, 2, "Effects"),
    field!(sp_heal, "SP heal", 38, 1, "Effects"),
    field!(strength, "Strength", 39, 2, "Attributes"),
    field!(intelligence, "Intelligence", 41, 2, "Attributes"),
    field!(wisdom, "Wisdom", 43, 2, "Attributes"),
    field!(agility, "Agility", 45, 2, "Attributes"),
    field!(constitution, "Constitution", 47, 2, "Attributes"),
    field!(charisma, "Charisma", 49, 2, "Attributes"),
    field!(reserved10, "Byte 10", 10, 1, "Reserved"),
    field!(reserved20, "Byte 20", 20, 1, "Reserved"),
];

const CLASSES: &[Field] = &[
    field!(parent, "Parent class", 0, 1, "Class"),
    field!(type, "Stat group", 1, 1, "Class"),
    field!(strength, "Strength", 2, 2, "Attributes"),
    field!(intelligence, "Intelligence", 4, 2, "Attributes"),
    field!(wisdom, "Wisdom", 6, 2, "Attributes"),
    field!(agility, "Agility", 8, 2, "Attributes"),
    field!(constitution, "Constitution", 10, 2, "Attributes"),
    field!(charisma, "Charisma", 12, 2, "Attributes"),
];

pub fn fields(kind: Kind) -> &'static [Field] {
    match kind {
        Kind::Items => ITEMS,
        Kind::Npcs => NPCS,
        Kind::Spells => SPELLS,
        Kind::Classes => CLASSES,
    }
}

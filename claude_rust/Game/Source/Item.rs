#![allow(dead_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemCategory {
    Weapon,
    Consumable,
    Armor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemType {
    IronSword,
    StingSword,
    BattleAxe,
    HealthPotion,
    RangerArmor,
    PeasantArmor,
}

impl ItemType {
    pub fn name(self) -> &'static str {
        match self {
            ItemType::IronSword => "Espada de Ferro",
            ItemType::StingSword => "Espada Sting",
            ItemType::BattleAxe => "Machado de Batalha",
            ItemType::HealthPotion => "Poção de Vida",
            ItemType::RangerArmor => "Armadura Ranger",
            ItemType::PeasantArmor => "Armadura Camponês",
        }
    }

    pub fn category(self) -> ItemCategory {
        match self {
            ItemType::IronSword | ItemType::StingSword | ItemType::BattleAxe => ItemCategory::Weapon,
            ItemType::HealthPotion => ItemCategory::Consumable,
            ItemType::RangerArmor | ItemType::PeasantArmor => ItemCategory::Armor,
        }
    }

    pub fn attack_bonus(self) -> f32 {
        match self {
            ItemType::IronSword => 15.0,
            ItemType::StingSword => 28.0,
            ItemType::BattleAxe => 22.0,
            _ => 0.0,
        }
    }

    pub fn defense_bonus(self) -> f32 {
        match self {
            ItemType::RangerArmor => 10.0,
            ItemType::PeasantArmor => 5.0,
            _ => 0.0,
        }
    }

    pub fn color_rgb(self) -> [f32; 3] {
        match self {
            ItemType::IronSword => [0.78, 0.82, 0.90],
            ItemType::StingSword => [0.68, 0.86, 1.00],
            ItemType::BattleAxe => [0.65, 0.45, 0.28],
            ItemType::HealthPotion => [0.90, 0.18, 0.24],
            ItemType::RangerArmor => [0.22, 0.56, 0.30],
            ItemType::PeasantArmor => [0.58, 0.42, 0.26],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct InventorySlot {
    pub item: ItemType,
    pub quantity: u32,
}

pub const INVENTORY_SIZE: usize = 16;

pub struct Inventory {
    pub slots: [Option<InventorySlot>; INVENTORY_SIZE],
    pub equipped_weapon: Option<ItemType>,
    pub equipped_armor: Option<ItemType>,
}

impl Inventory {
    pub fn new() -> Self {
        Self {
            slots: [None; INVENTORY_SIZE],
            equipped_weapon: None,
            equipped_armor: None,
        }
    }

    pub fn add_item(&mut self, item: ItemType, amount: u32) -> bool {
        if item.category() == ItemCategory::Consumable {
            for slot in &mut self.slots {
                if let Some(s) = slot {
                    if s.item == item {
                        s.quantity += amount;
                        return true;
                    }
                }
            }
        }
        for slot in &mut self.slots {
            if slot.is_none() {
                *slot = Some(InventorySlot {
                    item,
                    quantity: amount,
                });
                return true;
            }
        }
        false
    }

    pub fn swap_slots(&mut self, a: usize, b: usize) {
        if a < INVENTORY_SIZE && b < INVENTORY_SIZE && a != b {
            self.slots.swap(a, b);
        }
    }

    pub fn take_one(&mut self, idx: usize) -> Option<ItemType> {
        let slot = self.slots.get_mut(idx)?;
        let s = (*slot)?;
        let item = s.item;
        if s.quantity > 1 {
            *slot = Some(InventorySlot {
                item,
                quantity: s.quantity - 1,
            });
        } else {
            *slot = None;
        }
        Some(item)
    }
}

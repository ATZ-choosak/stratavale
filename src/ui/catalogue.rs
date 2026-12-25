//! The tabs of the creative catalogue.

use crate::world::block::Block;

/// Slots across the catalogue and the rows it keeps room for.
pub const ACROSS: usize = 9;
pub const DOWN: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ItemTab {
    /// Things to build with and to work at.
    #[default]
    Blocks,
    /// Walls, roofs and fittings.
    Decor,
    /// Growing things and what is dug out of the ground.
    Nature,
    /// Meat, produce and seed.
    Food,
    /// Tools, weapons, clothes and vehicles.
    Gear,
    /// Things to make other things from.
    Parts,
    /// Vehicles and what they are built from.
    Build,
    /// Animals to hatch.
    Eggs,
}

impl ItemTab {
    pub const ALL: [ItemTab; 8] = [
        ItemTab::Blocks,
        ItemTab::Decor,
        ItemTab::Nature,
        ItemTab::Food,
        ItemTab::Gear,
        ItemTab::Parts,
        ItemTab::Build,
        ItemTab::Eggs,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ItemTab::Blocks => "Blocks",
            ItemTab::Decor => "Decor",
            ItemTab::Nature => "Nature",
            ItemTab::Food => "Food",
            ItemTab::Gear => "Gear",
            ItemTab::Parts => "Parts",
            ItemTab::Build => "Build",
            ItemTab::Eggs => "Eggs",
        }
    }

    pub fn of(block: Block) -> Self {
        use Block::*;
        match block {
            _ if block.food().is_some() || block.planting().is_some() => ItemTab::Food,
            _ if block.is_egg() => ItemTab::Eggs,
            _ if block.is_part() => ItemTab::Build,
            Door | Bed | JobBoard | Brick | StoneBrick | PolishedSlate | ClayTile | SlateTile | Thatch | Plaster
            | TimberFrame | Cobble | Concrete | TinRoof | SteelPlate | RustPlate | Canvas | Crate | Barrel
            | Lantern | Paving | SolarPanel | Pipes | DryGrass | RedSand | TideBrick | TideTile | ShellColumn
            | TideLamp => ItemTab::Decor,
            Wrench => ItemTab::Build,
            Cart | Boat | Motorboat | Balloon => ItemTab::Build,
            Coat | FurCoat | Arrow | Bullet | DiveMask | AirTank | Flippers | DiveSuit => ItemTab::Gear,
            _ if block.tool().is_some() || block.is_bucket() => ItemTab::Gear,
            Pearl | Rope | Gunpowder | Hide | WoodWheel | Compost | FishMeal => ItemTab::Parts,
            _ if block.is_material() => ItemTab::Parts,
            Leaves | AmberLeaves | PineLeaves | Cactus | CoalOre | CopperOre | IronOre | NiterOre | CoralRock => {
                ItemTab::Nature
            }
            _ if block.is_sea_life() => ItemTab::Nature,
            _ if block.is_plant() => ItemTab::Nature,
            _ => ItemTab::Blocks,
        }
    }

    /// What this tab lists, in the order of the inventory.
    pub fn items(self) -> impl Iterator<Item = Block> {
        Block::ITEMS.into_iter().filter(move |&b| Self::of(b) == self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tab_holds_something_and_fits() {
        for tab in ItemTab::ALL {
            let count = tab.items().count();
            assert!(count > 0 && count <= ACROSS * DOWN, "{tab:?} {count}");
        }
    }
}

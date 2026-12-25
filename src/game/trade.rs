//! Coins: what things are worth, what each stall sells and what the job board
//! asks for.

use super::folk::Role;
use super::season::Season;
use crate::noise::hash;
use crate::world::block::Block;
use crate::world::crops::Crop;
use crate::world::village::Speciality;

/// The most units handed over by one click.
pub const LOT: u32 = 10;

fn crop_of(block: Block) -> Option<Crop> {
    Crop::ALL.iter().copied().find(|c| c.produce() == block)
}

/// What one of something is worth, or None if nobody buys it.
pub fn value(block: Block) -> Option<u32> {
    use Block::*;
    if crop_of(block).is_some() {
        return Some(match block {
            Rice | Potato | Onion | Garlic | Lemongrass | MorningGlory => 3,
            Watermelon | Banana | Papaya | Strawberry => 6,
            _ => 4,
        });
    }
    Some(match block {
        Wood => 2,
        Stone => 1,
        CoalOre => 3,
        CopperOre => 6,
        IronOre => 9,
        NiterOre => 7,
        Lumen => 30,
        CopperIngot => 14,
        IronIngot => 20,
        RawFish => 5,
        Porkchop | Beef | Venison | RabbitMeat => 6,
        BearMeat => 9,
        Hide => 10,
        Pearl => 45,
        Torch => 2,
        Rope => 3,
        _ => return None,
    })
}

/// The village that has plenty of something.
fn made_by(block: Block) -> Option<Speciality> {
    use Block::*;
    match block {
        RawFish | Pearl => Some(Speciality::Fishing),
        CoalOre | CopperOre | IronOre | NiterOre | Lumen | CopperIngot | IronIngot | Stone => Some(Speciality::Mining),
        _ => crop_of(block).map(|_| Speciality::Farming),
    }
}

/// What a village pays for one more, having taken `sold` of them lately.
pub fn sell_price(block: Block, home: Speciality, sold: u32) -> Option<u32> {
    let kind = match made_by(block) {
        Some(made) if made == home => 0.7,
        Some(_) => 1.3,
        None => 1.0,
    };
    // A glut brings the price down.
    let glut = (1.0 - sold as f32 * 0.01).max(0.4);
    Some(((value(block)? as f32 * kind * glut).round() as u32).max(1))
}

/// What a village asks for one. Always more than any village pays.
pub fn buy_price(block: Block, home: Speciality, season: Season) -> u32 {
    let near = if made_by(block) == Some(home) { 0.75 } else { 1.0 };
    let time = match crop_of(block) {
        Some(crop) if crop.grows_in(season) => 0.8,
        Some(_) => 1.5,
        None => 1.0,
    };
    (value(block).unwrap_or_else(|| made_up(block)) as f32 * 2.4 * near * time).ceil() as u32
}

/// The worth of made goods, which the shops sell but do not buy back.
fn made_up(block: Block) -> u32 {
    use Block::*;
    match block {
        EngineIron => 180,
        EngineCopper => 90,
        Engine | Motorboat | Musket => 45,
        IronPick | IronAxe | BuildLift => 40,
        CopperPick | FurCoat => 25,
        Cart | Boat | Bow | Propeller | SolarPanel => 14,
        DriveWheel | Pivot | Wrench | Coat | Bucket | DriverSeat | PassengerSeat => 9,
        StonePick | StoneAxe | Hoe | WateringCan | Door | Bed | Lantern | Watermelon => 5,
        Arrow | Planks => 1,
        _ => 2,
    }
}

/// The share of the full price a shop pays: everything to a broker, and to a
/// shop for what it deals in; less for what it would only pass on.
pub fn takes(role: Role, block: Block, home: Speciality) -> f32 {
    if role == Role::Broker || stock(role, home).iter().any(|&(b, _)| b == block) { 1.0 } else { 0.6 }
}

/// A thing for sale and how many go in one purchase.
type Goods = (Block, u32);

/// What is in a shop, each with how many go in one purchase.
pub fn stock(role: Role, home: Speciality) -> Vec<Goods> {
    use Block::*;
    let (mut goods, more): (Vec<Goods>, &[Goods]) = match role {
        Role::Seeds => {
            let crops: Vec<_> = Crop::ALL.iter().map(|c| (c.produce(), 4)).collect();
            // Two rows of nine.
            (crops.into_iter().take(18).collect(), &[])
        }
        Role::Greens => (
            [Cabbage, Carrot, Tomato, Eggplant, Chili, LongBean, MorningGlory, Onion, Garlic].map(|b| (b, 4)).to_vec(),
            &[(Pumpkin, 2), (Watermelon, 1), (BakedPotato, 2), (SmokedMeat, 2)],
        ),
        Role::Armourer => {
            (vec![(Bow, 1), (Arrow, 8), (Musket, 1), (Bullet, 8), (Gunpowder, 4), (Coat, 1)], &[(FurCoat, 1)])
        }
        Role::Outfitter => (
            vec![
                (StonePick, 1),
                (CopperPick, 1),
                (IronPick, 1),
                (StoneAxe, 1),
                (IronAxe, 1),
                (Hoe, 1),
                (WateringCan, 1),
                (Bucket, 1),
                (Torch, 8),
                (Rope, 4),
                (Compost, 4),
            ],
            match home {
                Speciality::Fishing => &[(RawFish, 4), (Boat, 1)],
                Speciality::Mining => &[(IronIngot, 2), (CopperIngot, 2)],
                Speciality::Farming => &[(Cotton, 4)],
            },
        ),
        Role::Engineer => (
            vec![
                (BuildLift, 1),
                (Wrench, 1),
                (DriverSeat, 1),
                (PassengerSeat, 1),
                (Pivot, 1),
                (DriveWheel, 1),
                (Propeller, 1),
                (Engine, 1),
                (EngineCopper, 1),
                (CoalOre, 4),
            ],
            match home {
                Speciality::Mining => &[(EngineIron, 1)],
                Speciality::Fishing => &[(Motorboat, 1)],
                Speciality::Farming => &[(Cart, 1)],
            },
        ),
        Role::Builder => (
            vec![
                (Wood, 8),
                (Planks, 16),
                (Glass, 8),
                (Door, 1),
                (Bed, 1),
                (Brick, 16),
                (StoneBrick, 16),
                (ClayTile, 16),
                (SlateTile, 16),
                (Plaster, 16),
                (TimberFrame, 16),
                (Concrete, 16),
                (TinRoof, 16),
                (SteelPlate, 8),
                (Lantern, 2),
                (SolarPanel, 2),
                (Pipes, 8),
                (Canvas, 8),
                (Paving, 16),
            ],
            &[],
        ),
        Role::Broker | Role::Neighbour => (Vec::new(), &[]),
    };
    goods.extend_from_slice(more);
    goods
}

/// Work posted on a board: bring this many, be paid that much.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Job {
    pub block: Block,
    pub count: u32,
    pub reward: u32,
}

/// Jobs a board shows at once.
pub const JOBS: usize = 3;

/// The day's work in a village. Only things no stall sells cheaply.
pub fn jobs(cell: (i32, i32), day: u32) -> [Job; JOBS] {
    use Block::*;
    const ASKED: [(Block, u32); 9] = [
        (Wood, 24),
        (Stone, 32),
        (Porkchop, 6),
        (Beef, 6),
        (Venison, 5),
        (RabbitMeat, 4),
        (Hide, 4),
        (BearMeat, 4),
        (Planks, 48),
    ];
    let start = hash(u64::from(day) ^ 0x10B5, cell.0, 0, cell.1) as usize;
    std::array::from_fn(|i| {
        // Steps of two never land on the same thing twice in three.
        let (block, count) = ASKED[(start + i * 2) % ASKED.len()];
        let worth = value(block).unwrap_or(1);
        Job { block, count, reward: (worth * count * 8).div_ceil(5) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOMES: [Speciality; 3] = [Speciality::Farming, Speciality::Fishing, Speciality::Mining];

    #[test]
    fn nothing_can_be_bought_and_sold_back_at_a_profit() {
        for block in Block::ITEMS.into_iter().filter(|&b| value(b).is_some()) {
            for from in HOMES {
                for season in [Season::Summer, Season::Rainy, Season::Cool, Season::Snow] {
                    for to in HOMES {
                        let (buy, sell) = (buy_price(block, from, season), sell_price(block, to, 0).unwrap());
                        assert!(buy > sell, "{block:?} {from:?} {to:?} {season:?}: {buy} {sell}");
                    }
                }
            }
        }
    }

    #[test]
    fn prices_reward_travel_and_fall_with_a_glut() {
        let at = |home, sold| sell_price(Block::RawFish, home, sold).unwrap();
        assert!(at(Speciality::Mining, 0) > at(Speciality::Fishing, 0));
        assert!(at(Speciality::Mining, 80) < at(Speciality::Mining, 0));
        for day in 0..20 {
            let [a, b, c] = jobs((3, -1), day);
            assert!(a.block != b.block && b.block != c.block && a.block != c.block);
        }
    }
}

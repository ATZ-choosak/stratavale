use super::*;
use crate::game::vehicles;
use crate::game::{Cue, SLOTS, Stack, vitals::MAX_HEALTH};
use std::collections::HashMap;

/// Stone floor up to y = 79 plus whatever the test changes.
#[derive(Default)]
struct Flat(HashMap<IVec3, Block>);

impl Terrain for Flat {
    fn block(&self, p: IVec3) -> Block {
        self.0.get(&p).copied().unwrap_or(if p.y < 80 { Block::Stone } else { Block::Air })
    }

    fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
        self.0.extend(changes.iter().copied());
        changes.len()
    }
}

const UNDER: IVec3 = IVec3::new(0, 79, 0);

/// A player standing on the floor looking straight down.
fn standing(mode: Mode) -> (Session, Flat) {
    let mut s = Session::new(mode, Vec3::new(0.5, 80.001, 0.5));
    s.player.pitch = -1.55;
    (s, Flat::default())
}

fn hold(s: &mut Session, world: &mut Flat, buttons: Buttons, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        s.update(Input::default(), buttons, 1.0 / 60.0, world);
    }
}

const ATTACK: Buttons = Buttons { attack: true, place: false };
const PLACE: Buttons = Buttons { attack: false, place: true };

#[test]
fn mining_placing_buckets_and_pickups_are_heard() {
    let (mut s, mut world) = standing(Mode::Survival);
    world.set_block(UNDER, Block::Dirt);
    let mut heard = Vec::new();
    for (buttons, seconds) in [(Buttons { attack: true, place: false }, 1.0), (Buttons::default(), 1.5)] {
        hold(&mut s, &mut world, buttons, seconds);
    }
    heard.extend(s.cues.drain(..).map(|c| c.0));
    for expected in [Cue::Dig(Block::Dirt), Cue::Break(Block::Dirt), Cue::Pickup] {
        assert!(heard.contains(&expected), "{expected:?} missing from {heard:?}");
    }
    s.player.pitch = -0.6;
    hold(&mut s, &mut world, PLACE, 0.1);
    assert!(s.cues.iter().any(|c| matches!(c.0, Cue::Place(_))), "{:?}", s.cues);
}

#[test]
fn a_bucket_moves_water_from_place_to_place() {
    let (mut s, mut world) = standing(Mode::Survival);
    s.player.pitch = -0.6;
    let bucket = s.inventory.slots.iter().position(|x| x.is_some_and(|x| x.block == Block::Bucket));
    s.inventory.selected = bucket.expect("survival starts with a bucket");
    let pond = s.target(&world).expect("ground ahead").before;
    world.set_block(pond, Block::Water);
    hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
    assert_eq!(s.inventory.selected_block(), Some(Block::WaterBucket));
    assert!(!world.block(pond).is_water());
    hold(&mut s, &mut world, Buttons::default(), 0.1);
    hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
    assert_eq!(s.inventory.selected_block(), Some(Block::Bucket));
    assert_eq!(world.block(pond), Block::Water);
}

#[test]
fn raycast_reports_the_face_that_was_hit() {
    let world = Flat::default();
    let hit = raycast(Vec3::new(0.5, 82.5, 0.5), Vec3::new(0.3, -1.0, 0.0), 6.0, &world).unwrap();
    assert_eq!(hit.before, hit.block + IVec3::Y);
    assert_eq!(hit.block.y, 79);
    assert!(raycast(Vec3::new(0.5, 82.5, 0.5), Vec3::Y, 6.0, &world).is_none());
}

#[test]
fn creative_breaks_instantly_and_drops_nothing() {
    let (mut s, mut world) = standing(Mode::Creative);
    hold(&mut s, &mut world, ATTACK, 1.0 / 60.0);
    assert_eq!(world.block(UNDER), Block::Air);
    assert_eq!(s.broken, vec![(UNDER, Block::Stone)]);
    assert!(s.swing < 1.0, "the hand swings");
    assert!(s.drops.list.is_empty());
}

#[test]
fn survival_takes_time_and_the_drop_is_picked_up() {
    let (mut s, mut world) = standing(Mode::Survival);
    s.inventory.slots[0] = Some(Stack { block: Block::WoodPick, count: 1 });
    hold(&mut s, &mut world, ATTACK, 0.5);
    assert_eq!(world.block(UNDER), Block::Stone);
    assert!(s.mining.is_some_and(|(p, done)| p == UNDER && done > 0.4));
    hold(&mut s, &mut world, ATTACK, 0.5);
    assert_eq!(world.block(UNDER), Block::Air);
    hold(&mut s, &mut world, Buttons::default(), 1.5);
    assert!(s.drops.list.is_empty());
    assert_eq!(s.inventory.count(Block::Stone), 1);
}

#[test]
fn rock_crumbles_to_nothing_without_the_right_pick() {
    let (mut s, mut world) = standing(Mode::Survival);
    hold(&mut s, &mut world, ATTACK, 1.0);
    assert_eq!(s.missing_pick(&world), Some(1));
    hold(&mut s, &mut world, ATTACK, 1.0);
    assert_eq!(world.block(UNDER), Block::Air);
    assert!(s.drops.list.is_empty());
}

#[test]
fn a_workbench_opens_and_lets_tools_be_made() {
    use crate::game::command::{Action, Command};
    use crate::game::craft::recipe_for;
    let (mut s, mut world) = standing(Mode::Survival);
    s.player.pitch = -0.6;
    for block in [Block::Planks, Block::Planks, Block::Planks, Block::Stick, Block::Stick] {
        s.inventory.add(block);
    }
    let pick = Command { player: s.id, action: Action::Craft(recipe_for(Block::WoodPick).unwrap()) };
    s.survey(&world);
    assert!(!s.apply(pick), "no bench yet");

    let spot = s.target(&world).expect("ground ahead").before;
    world.set_block(spot, Block::Workbench);
    hold(&mut s, &mut world, PLACE, 0.5);
    assert!(std::mem::take(&mut s.open_station));
    s.survey(&world);
    assert!(s.apply(pick));
    s.work(0.4, &world);
    assert_eq!(s.inventory.count(Block::WoodPick), 0, "still at it");
    s.work(10.0, &world);
    assert_eq!(s.inventory.count(Block::WoodPick), 1);
    let slot = s.made.and_then(|m| m.slot).expect("says where it went");
    assert_eq!(s.inventory.slots[slot].map(|x| x.block), Some(Block::WoodPick));

    // Walking off before the end spoils the work but uses nothing up.
    for block in [Block::Planks, Block::Planks, Block::Planks, Block::Stick, Block::Stick] {
        s.inventory.add(block);
    }
    assert!(s.apply(pick));
    world.set_block(spot, Block::Air);
    s.work(10.0, &world);
    assert!(s.made.is_some_and(|m| m.slot.is_none()));
    assert_eq!(s.inventory.count(Block::Planks), 3);
    world.set_block(spot, Block::Workbench);
    assert!(s.progress.has(2), "made the first tool");
    assert!(!s.apply(Command { player: crate::game::command::PlayerId(1), ..pick }));

    // A tool is not something to build with.
    s.inventory.selected =
        s.inventory.slots.iter().position(|x| x.is_some_and(|x| x.block == Block::WoodPick)).unwrap();
    hold(&mut s, &mut world, Buttons::default(), 0.1);
    world.set_block(spot, Block::Air);
    hold(&mut s, &mut world, PLACE, 0.5);
    assert_eq!(world.block(spot), Block::Air);
}

#[test]
fn a_hoe_makes_a_bed_that_takes_seed_and_gives_a_harvest() {
    let (mut s, mut world) = standing(Mode::Survival);
    world.set_block(UNDER, Block::Grass);
    s.inventory.slots[0] = Some(Stack { block: Block::Hoe, count: 1 });
    s.inventory.slots[1] = Some(Stack { block: Block::Potato, count: 2 });
    hold(&mut s, &mut world, PLACE, 0.1);
    assert_eq!(world.block(UNDER), Block::Farmland);

    // Out of season it stays in the pack.
    s.inventory.selected = 1;
    s.air.day = 7;
    hold(&mut s, &mut world, Buttons::default(), 0.1);
    hold(&mut s, &mut world, PLACE, 0.5);
    assert_eq!(world.block(UNDER + IVec3::Y), Block::Air);
    assert!(s.note.as_ref().is_some_and(|n| n.0.contains("sprout")), "{:?}", s.note);

    s.air.day = 14;
    s.vitals.food = 5.0;
    hold(&mut s, &mut world, Buttons::default(), 0.1);
    hold(&mut s, &mut world, PLACE, 3.0);
    assert_eq!(world.block(UNDER + IVec3::Y), Crop::Potato.block(0));
    assert_eq!(s.inventory.count(Block::Potato), 1, "planted one, ate none");

    world.set_block(UNDER + IVec3::Y, Crop::Potato.block(2));
    s.remove(UNDER + IVec3::Y, &mut world);
    assert!(s.drops.list.len() >= 2);
    assert!(s.progress.has(9), "first harvest");
}

#[test]
fn a_night_under_a_roof_is_noticed_and_so_is_the_morning() {
    let (mut s, mut world) = standing(Mode::Survival);
    world.set_block(IVec3::new(0, 83, 0), Block::Planks);
    s.air.daylight = 0.0;
    hold(&mut s, &mut world, Buttons::default(), 0.1);
    assert!(s.progress.has(1) && !s.progress.has(0));
    s.air.daylight = 1.0;
    hold(&mut s, &mut world, Buttons::default(), 0.1);
    assert!(s.progress.has(0));
}

#[test]
fn placing_uses_up_survival_items_but_not_creative_ones() {
    for (mode, left) in [(Mode::Survival, 1), (Mode::Creative, 1)] {
        let (mut s, mut world) = standing(mode);
        s.player.pitch = -0.6;
        if mode == Mode::Survival {
            s.inventory.add(Block::Dirt);
            s.inventory.add(Block::Dirt);
        }
        hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
        assert_eq!(world.0.len(), 1, "{mode:?}");
        assert_eq!(s.inventory.slots[0].unwrap().count, left);
    }
}

#[test]
fn water_flows_into_a_dug_hole() {
    let (mut s, mut world) = standing(Mode::Creative);
    world.set_block(UNDER + IVec3::X, Block::Water);
    hold(&mut s, &mut world, ATTACK, 1.0 / 60.0);
    hold(&mut s, &mut world, Buttons::default(), 1.0);
    assert!(world.block(UNDER).is_water());
}

#[test]
fn a_block_cannot_be_placed_inside_the_player() {
    let (mut s, mut world) = standing(Mode::Creative);
    hold(&mut s, &mut world, PLACE, 0.5);
    assert!(world.0.is_empty());
}

#[test]
fn falling_hurts_survival_players_only() {
    for (mode, hurt) in [(Mode::Survival, true), (Mode::Creative, false)] {
        let mut s = Session::new(mode, Vec3::new(0.5, 92.0, 0.5));
        hold(&mut s, &mut Flat::default(), Buttons::default(), 2.0);
        assert_eq!(s.vitals.health < MAX_HEALTH, hurt, "{mode:?} {}", s.vitals.health);
    }
}

#[test]
fn drowning_and_lava_can_kill() {
    let mut v = Vitals::default();
    for _ in 0..600 {
        v.update(0.1, 0.0, false, true, false);
    }
    assert!(v.dead());
    // The same minute with a tank does no harm.
    let mut v = Vitals::default();
    for _ in 0..600 {
        v.update(0.1, 0.0, false, true, true);
    }
    assert_eq!(v.health, Vitals::default().health);
    let mut v = Vitals::default();
    for _ in 0..50 {
        v.update(0.1, 0.0, true, false, false);
    }
    assert!(v.dead());
}

#[test]
fn walking_bobs_the_head_and_standing_does_not() {
    let (mut s, mut world) = standing(Mode::Survival);
    hold(&mut s, &mut world, Buttons::default(), 0.5);
    assert_eq!(s.head_bob(), (0.0, 0.0));
    let walk = Input { forward: true, ..Default::default() };
    for _ in 0..30 {
        s.update(walk, Buttons::default(), 1.0 / 60.0, &mut world);
    }
    assert!(s.bob_amount > 0.9);
}

#[test]
fn only_creative_can_fly() {
    let (mut s, _) = standing(Mode::Survival);
    // The rainy season adds next to nothing of its own.
    s.air.day = 7;
    s.toggle_flight();
    assert!(!s.player.flying);
    s.set_mode(Mode::Creative);
    s.toggle_flight();
    assert!(s.player.flying);
    s.set_mode(Mode::Survival);
    assert!(!s.player.flying);
}

#[test]
fn a_killed_pig_leaves_pork_that_can_be_eaten() {
    let (mut s, mut world) = standing(Mode::Survival);
    s.mobs.loot.push((mobs::Kind::Pig, Vec3::new(4.5, 80.0, 0.5)));
    hold(&mut s, &mut world, Buttons::default(), 0.1);
    assert!((1..=3).contains(&s.drops.list.len()));
    assert!(s.drops.list.iter().all(|d| d.block == Block::Porkchop));

    s.inventory.slots[0] = Some(Stack { block: Block::Porkchop, count: 2 });
    hold(&mut s, &mut world, PLACE, 2.0);
    assert_eq!(s.inventory.slots[0].unwrap().count, 2, "nothing to gain on a full stomach");
    s.vitals.food = 5.0;
    hold(&mut s, &mut world, PLACE, 1.5);
    assert_eq!(s.inventory.slots[0].unwrap().count, 1);
    assert!(s.vitals.food > 10.0 && world.0.is_empty(), "{}", s.vitals.food);
    assert!(s.cues.iter().any(|c| c.0 == Cue::Eat));
}

#[test]
fn thrown_items_burn_in_lava() {
    let (mut s, mut world) = standing(Mode::Survival);
    for dx in 1..8 {
        world.set_block(UNDER + IVec3::X * dx, Block::Lava);
    }
    s.player.pitch = -0.3;
    s.inventory.slots[0] = Some(Stack { block: Block::Dirt, count: 3 });
    s.throw_held();
    assert_eq!(s.inventory.slots[0].unwrap().count, 2);
    hold(&mut s, &mut world, Buttons::default(), 2.0);
    assert!(s.drops.list.is_empty() && s.cues.iter().any(|c| c.0 == Cue::Burn));
}

#[test]
fn a_torch_needs_something_under_it() {
    let (mut s, mut world) = standing(Mode::Survival);
    s.player.pitch = -0.6;
    s.inventory.slots[0] = Some(Stack { block: Block::Torch, count: 1 });
    let spot = s.target(&world).expect("ground ahead").before;
    hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
    assert_eq!(world.block(spot), Block::Torch);
    s.remove(spot - IVec3::Y, &mut world);
    assert_eq!(world.block(spot), Block::Air);
    assert!(s.drops.list.iter().any(|d| d.block == Block::Torch));
}

#[test]
fn coal_comes_out_only_with_a_pick() {
    let (mut s, mut world) = standing(Mode::Survival);
    world.set_block(UNDER, Block::CoalOre);
    s.remove(UNDER, &mut world);
    assert!(s.drops.list.is_empty());
    s.inventory.slots[0] = Some(Stack { block: Block::WoodPick, count: 1 });
    world.set_block(UNDER, Block::CoalOre);
    s.remove(UNDER, &mut world);
    assert_eq!(s.drops.list.len(), 1);
}

/// The flat floor, in a chosen biome.
struct Land(Flat, crate::world::worldgen::Biome);

impl Terrain for Land {
    fn block(&self, p: IVec3) -> Block {
        self.0.block(p)
    }

    fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
        self.0.set_blocks(changes)
    }

    fn biome(&self, _: i32, _: i32) -> Option<crate::world::worldgen::Biome> {
        Some(self.1)
    }
}

#[test]
fn snow_chills_and_desert_noon_bakes() {
    use crate::world::worldgen::Biome;
    for (biome, sign) in [(Biome::Snowfield, -1.0), (Biome::Desert, 1.0), (Biome::Plains, 0.0)] {
        let (mut s, _) = standing(Mode::Survival);
        // The rainy season adds next to nothing of its own.
        s.air.day = 7;
        let mut land = Land(Flat::default(), biome);
        for _ in 0..60 * 60 {
            s.update(Input::default(), Buttons::default(), 1.0 / 60.0, &mut land);
        }
        let warmth = s.vitals.warmth;
        if sign == 0.0 {
            assert!(warmth.abs() < 0.1 && s.vitals.health == MAX_HEALTH, "{warmth}");
        } else {
            assert!(warmth * sign > 0.72 && s.vitals.health < MAX_HEALTH, "{biome:?} {warmth}");
        }
    }
}

/// A player at the floor's edge looking level along +x, holding `weapon`.
fn armed(weapon: Block, ammunition: Block) -> (Session, Flat) {
    let (mut s, world) = standing(Mode::Survival);
    s.player.pitch = 0.0;
    s.inventory.slots[0] = Some(Stack { block: weapon, count: 1 });
    s.inventory.slots[1] = Some(Stack { block: ammunition, count: 2 });
    s.inventory.selected = 0;
    // No strays wandering into the line of fire.
    s.mobs = mobs::Mobs::default();
    (s, world)
}

/// Puts one unmoving animal `away` blocks ahead, with no others about.
fn quarry(s: &mut Session, kind: mobs::Kind, away: f32) {
    s.mobs.list.clear();
    s.mobs.list.push(mobs::Mob::new(kind, Vec3::new(0.5 + away, 80.0, 0.5)));
}

#[test]
fn a_bow_looses_on_release_and_the_arrow_can_be_picked_up() {
    let (mut s, mut world) = armed(Block::Bow, Block::Arrow);
    hold(&mut s, &mut world, PLACE, 1.0);
    assert!(s.arrows.is_empty() && s.draw == DRAW_SECONDS, "drawn and held");
    hold(&mut s, &mut world, Buttons::default(), 1.0 / 60.0);
    assert_eq!((s.inventory.count(Block::Arrow), s.arrows.len()), (1, 1));
    hold(&mut s, &mut world, Buttons::default(), 3.0);
    assert!(s.arrows.is_empty());
    let lying = s.drops.list.iter().find(|d| d.block == Block::Arrow).expect("the arrow lies where it fell");
    assert!(lying.position.x > 8.0 && lying.position.x < 40.0, "{}", lying.position);

    // A tap is not enough to shoot, and an empty quiver cannot draw.
    hold(&mut s, &mut world, PLACE, 0.1);
    hold(&mut s, &mut world, Buttons::default(), 0.1);
    assert_eq!(s.inventory.count(Block::Arrow), 1);
    s.inventory.remove(Block::Arrow, 1);
    hold(&mut s, &mut world, PLACE, 0.5);
    assert_eq!(s.draw, 0.0);
    assert!(s.note.is_some());
}

#[test]
fn an_arrow_wounds_the_animal_it_meets() {
    let (mut s, mut world) = armed(Block::Bow, Block::Arrow);
    hold(&mut s, &mut world, PLACE, 1.0);
    quarry(&mut s, mobs::Kind::Deer, 6.0);
    s.player.pitch = -0.12;
    hold(&mut s, &mut world, Buttons::default(), 0.5);
    assert!(s.mobs.list.iter().any(|m| m.health < 12.0), "the deer was hit");
    assert!(s.cues.iter().any(|c| c.0 == Cue::Hit));
}

#[test]
fn a_musket_fells_a_near_bear_at_once_but_must_be_reloaded() {
    let (mut s, mut world) = armed(Block::Musket, Block::Bullet);
    quarry(&mut s, mobs::Kind::Bear, 5.0);
    s.player.pitch = -0.1;
    hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
    assert!(s.mobs.list[0].dying.is_some(), "one ball is enough close up");
    assert_eq!(s.inventory.count(Block::Bullet), 1);
    assert!(s.progress.has(12), "One shot is earned");
    assert_eq!(s.smoke.len(), 1);

    // Still loading: another click does nothing.
    hold(&mut s, &mut world, Buttons::default(), 1.0);
    hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
    assert_eq!(s.inventory.count(Block::Bullet), 1);
    hold(&mut s, &mut world, Buttons::default(), RELOAD_SECONDS);
    hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
    assert_eq!(s.inventory.count(Block::Bullet), 0);
}

#[test]
fn a_far_bear_survives_one_ball() {
    let (mut s, mut world) = armed(Block::Musket, Block::Bullet);
    quarry(&mut s, mobs::Kind::Bear, 40.0);
    s.player.pitch = -0.02;
    hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
    let bear = &s.mobs.list[0];
    assert!(bear.health < 30.0 && bear.dying.is_none(), "{}", bear.health);
}

#[test]
fn a_boat_is_launched_rowed_and_left() {
    let (mut s, mut world) = standing(Mode::Survival);
    for x in 2..30 {
        for z in -3..=3 {
            world.set_block(IVec3::new(x, 79, z), Block::Water);
        }
    }
    s.inventory.slots[0] = Some(Stack { block: Block::Boat, count: 1 });
    s.inventory.selected = 0;
    s.mobs = mobs::Mobs::default();
    s.player.pitch = -0.55;
    hold(&mut s, &mut world, PLACE, 0.05);
    hold(&mut s, &mut world, Buttons::default(), 0.5);
    assert_eq!((s.vehicles.len(), s.inventory.count(Block::Boat)), (1, 0));
    hold(&mut s, &mut world, PLACE, 0.05);
    assert_eq!(s.riding, Some(0), "right click again gets in");
    let start = s.vehicles[0].position;
    for _ in 0..120 {
        let input = Input { forward: true, ..Input::default() };
        s.update(input, Buttons::default(), 1.0 / 60.0, &mut world);
    }
    assert!(s.vehicles[0].position.x > start.x + 5.0, "{}", s.vehicles[0].position);
    assert!(s.player.position.distance(s.vehicles[0].position) < 1.0, "the rider goes along");
    let step_off = Input { descend: true, ..Input::default() };
    s.update(step_off, Buttons::default(), 1.0 / 60.0, &mut world);
    assert_eq!(s.riding, None);
}

#[test]
fn a_cart_takes_a_cow_and_holds_goods() {
    let (mut s, mut world) = standing(Mode::Survival);
    s.mobs = mobs::Mobs::default();
    s.vehicles.push(Vehicle::new(Craft::Cart, Vec3::new(3.5, 80.0, 0.5), 0.0));
    s.mobs.list.push(mobs::Mob::new(mobs::Kind::Cow, Vec3::new(5.5, 80.0, 0.5)));
    s.player.pitch = -0.4;
    hold(&mut s, &mut world, PLACE, 0.05);
    assert!(s.vehicles[0].ox && s.mobs.list.is_empty() && s.riding.is_none());

    s.hold_open = Some(Hold::Vehicle(0));
    s.inventory.slots[1] = Some(Stack { block: Block::Stone, count: 5 });
    s.move_stack(1, crate::game::SLOTS + 2);
    assert_eq!(s.vehicles[0].cargo[2], Some(Stack { block: Block::Stone, count: 5 }));
    assert_eq!(s.inventory.count(Block::Stone), 0);
    assert!(s.vehicles[0].loaded(), "so it cannot be packed up");
}

#[test]
fn a_chest_keeps_what_is_put_in_and_cannot_be_broken_until_empty() {
    use crate::game::command::{Action, Command};
    let (mut s, mut world) = standing(Mode::Survival);
    s.player.pitch = -0.6;
    s.inventory.slots[0] = Some(Stack { block: Block::Stone, count: 5 });
    let spot = s.target(&world).expect("ground ahead").before;
    world.set_block(spot, Block::Chest);
    hold(&mut s, &mut world, PLACE, 0.5);
    assert!(std::mem::take(&mut s.open_hold));
    assert_eq!(s.hold(), Some(("Chest", CHEST_SLOTS)));

    let player = s.id;
    s.apply(Command { player, action: Action::MoveSlot(0, SLOTS) });
    assert_eq!(s.inventory.slots[0], None);
    assert_eq!(s.stack(SLOTS), Some(Stack { block: Block::Stone, count: 5 }));
    assert!(!s.remove(spot, &mut world), "full chests stay");
    assert_eq!(world.block(spot).base(), Block::Chest);

    s.apply(Command { player, action: Action::MoveSlot(SLOTS, 3) });
    assert!(s.remove(spot, &mut world));
    assert_eq!(world.block(spot), Block::Air);
    assert!(s.chests.is_empty());
}

#[test]
fn an_egg_hatches_the_animal_it_names() {
    use crate::game::mobs::Kind;
    let (mut s, mut world) = standing(Mode::Creative);
    s.player.pitch = -0.7;
    s.inventory.slots[0] = Some(Stack { block: Block::DeerEgg, count: 1 });
    s.inventory.selected = 0;
    assert!(s.hatch(&world));
    assert_eq!(s.mobs.list.len(), 1);
    assert_eq!(s.mobs.list[0].kind, Kind::Deer);
    assert_eq!(world.block(UNDER), Block::Stone);
    hold(&mut s, &mut world, Buttons::default(), 0.1);
}

/// A plank deck of 3 by 3 with a seat and an engine, and if asked two wheels
/// on the sides, coupled to the engine, with a steering pivot.
fn build(s: &mut Session, world: &mut Flat, lift: IVec3, wheels: bool) {
    world.set_block(lift, Block::BuildLift);
    for x in -1..=1 {
        for z in -1..=1 {
            world.set_block(lift + IVec3::new(x, 1, z), Block::Planks);
        }
    }
    let (seat, engine) = (lift + IVec3::new(0, 2, 0), lift + IVec3::new(-1, 2, 0));
    world.set_block(seat, Block::DriverSeat);
    world.set_block(engine, Block::Engine);
    if wheels {
        let pivot = lift + IVec3::new(1, 2, 0);
        world.set_block(pivot, Block::Pivot);
        s.links.push((seat, pivot));
        for z in [-2, 2] {
            let wheel = lift + IVec3::new(0, 1, z);
            world.set_block(wheel, Block::DriveWheel);
            s.links.push((engine, wheel));
        }
        let front = lift + IVec3::new(2, 2, 0);
        world.set_block(front, Block::DriveWheel);
        s.links.push((engine, front));
    }
}

#[test]
fn a_machine_drops_off_the_lift_drives_and_goes_back() {
    let (mut s, mut world) = standing(Mode::Survival);
    let lift = IVec3::new(4, 80, 0);
    build(&mut s, &mut world, lift, true);
    // Up a block and down again, everything with it.
    assert!(s.use_lift(lift, &mut world));
    assert_eq!(world.block(lift), Block::LiftPost);
    assert_eq!(world.block(lift + IVec3::Y * 3), Block::DriverSeat);
    assert!(s.links.iter().all(|&(a, _)| a.y == lift.y + 3), "couplings ride up too");
    s.sneaking = true;
    assert!(s.use_lift(lift + IVec3::Y, &mut world));
    s.sneaking = false;
    assert_eq!(world.block(lift + IVec3::Y * 2), Block::DriverSeat);

    assert!(s.remove(lift, &mut world));
    assert_eq!(s.vehicles.len(), 1);
    assert_eq!(world.block(lift + IVec3::Y * 2), Block::Air);
    assert!(s.links.is_empty());
    assert!(vehicles::steerable(&s.vehicles[0]));
    hold(&mut s, &mut world, Buttons::default(), 3.0);
    assert!(s.vehicles[0].position.y < 81.0, "it falls to the ground");

    s.vehicles[0].fuel = 100.0;
    s.riding = Some(0);
    let start = s.vehicles[0].position;
    for _ in 0..150 {
        s.update(Input { forward: true, ..Default::default() }, Buttons::default(), 1.0 / 60.0, &mut world);
    }
    assert!(s.vehicles[0].position.distance(start) > 6.0);

    s.riding = None;
    let again = s.vehicles[0].position.floor().as_ivec3() + IVec3::new(0, 0, 6);
    let again = again.with_y(79);
    world.set_block(again, Block::BuildLift);
    // The lift that was picked up again must not be in the hand.
    s.inventory.slots = [None; SLOTS];
    assert!(s.use_lift(again, &mut world));
    assert!(s.vehicles.is_empty());
    assert_eq!(s.links.len(), 4, "couplings come back with the blocks");
}

#[test]
fn uncoupled_engines_and_wheels_do_not_drive() {
    let (mut s, mut world) = standing(Mode::Creative);
    let lift = IVec3::new(4, 80, 0);
    build(&mut s, &mut world, lift, true);
    s.links.clear();
    assert!(s.remove(lift, &mut world));
    let machine = &s.vehicles[0];
    assert!(!vehicles::steerable(machine));
    assert!(machine.top_speed(&world, false, false) < 2.0);
}

#[test]
fn a_machine_needs_a_seat() {
    let (mut s, mut world) = standing(Mode::Creative);
    let lift = IVec3::new(4, 80, 0);
    world.set_block(lift, Block::BuildLift);
    world.set_block(lift + IVec3::Y, Block::Planks);
    assert!(s.remove(lift, &mut world));
    assert!(s.vehicles.is_empty());
    assert_eq!(world.block(lift + IVec3::Y), Block::Planks);
}

/// Water four deep over the stone floor.
fn pool(world: &mut Flat) {
    for x in -20..=40 {
        for z in -12..=12 {
            for y in 76..80 {
                world.set_block(IVec3::new(x, y, z), Block::Water);
            }
        }
    }
}

#[test]
fn hulls_float_and_engines_outrun_oars() {
    use crate::game::vehicles::{Part, Vehicle};
    let (mut s, mut world) = standing(Mode::Creative);
    pool(&mut world);
    let at = |x: f32| Vec3::new(x, 82.0, 0.5);
    s.vehicles = vec![Vehicle::new(Craft::Boat, at(0.5), 0.0), Vehicle::new(Craft::Motorboat, at(0.5), 0.0)];
    s.vehicles[1].position.z = 6.0;
    let mut raft = Vehicle::new(Craft::Built, at(0.5), 0.0);
    raft.position.z = -6.0;
    for x in -1..=1 {
        for z in -1..=1 {
            raft.parts.push(Part { at: Vec3::new(x as f32, 0.5, z as f32), block: Block::Planks });
        }
    }
    let stone = Part { at: Vec3::new(0.0, 0.5, 0.0), block: Block::Stone };
    let mut rock = Vehicle::new(Craft::Built, at(8.0), 0.0);
    rock.parts = vec![stone];
    s.vehicles.push(raft);
    s.vehicles.push(rock);
    hold(&mut s, &mut world, Buttons::default(), 6.0);
    for (i, vehicle) in s.vehicles.iter().take(3).enumerate() {
        let y = vehicle.position.y;
        assert!((78.6..80.2).contains(&y), "{i}: {y}");
    }
    assert!(s.vehicles[3].position.y < 76.5, "stone sinks");

    let mut run = |index: usize| {
        let start = s.vehicles[index].position.x;
        s.riding = Some(index);
        let forward = Input { forward: true, ..Default::default() };
        for _ in 0..150 {
            s.update(forward, Buttons::default(), 1.0 / 60.0, &mut world);
        }
        let went = s.vehicles[index].position.x - start;
        let wakes = !s.splashes.is_empty();
        s.splashes.clear();
        s.riding = None;
        (went, wakes)
    };
    let (rowed, wake) = run(0);
    let (powered, churn) = run(1);
    assert!(rowed > 4.0 && wake, "{rowed}");
    assert!(powered > rowed + 3.0 && churn, "{powered} {rowed}");
}

fn a_village(s: &mut Session) -> crate::world::village::Village {
    use crate::world::village::{Setting, Speciality, Village};
    let village =
        Village { cell: (0, 0), centre: IVec3::new(0, 79, 0), speciality: Speciality::Fishing, setting: Setting::Open };
    s.air.day = 0;
    village
}

#[test]
fn a_stall_buys_and_sells_for_coins() {
    use crate::game::folk::Role;
    let (mut s, _) = standing(Mode::Survival);
    let village = a_village(&mut s);
    s.trading = Some(village::Trading { village, role: Some(Role::Engineer), bounty: None });
    assert!(!s.buy(0), "no coins yet");
    s.inventory.slots = [None; SLOTS];
    s.inventory.slots[0] = Some(Stack { block: Block::Hide, count: 14 });
    assert!(s.sell(0));
    assert_eq!(s.inventory.count(Block::Hide), 4);
    let earned = s.coins;
    assert!(earned >= 50, "a shop that does not deal in hides pays less: {earned}");
    let goods = crate::game::trade::stock(Role::Engineer, village.speciality);
    let coal = goods.iter().position(|&(b, _)| b == Block::CoalOre).unwrap();
    assert!(s.buy(coal));
    assert_eq!(s.inventory.count(Block::CoalOre), 4);
    assert!(s.coins < earned);
    s.inventory.slots[2] = Some(Stack { block: Block::Stick, count: 3 });
    assert!(!s.sell(2), "sticks are worth nothing");
}

#[test]
fn a_job_is_paid_once() {
    let (mut s, _) = standing(Mode::Survival);
    let village = a_village(&mut s);
    s.trading = Some(village::Trading { village, role: None, bounty: None });
    let job = crate::game::trade::jobs(village.cell, 0)[0];
    s.inventory.slots = [None; SLOTS];
    assert!(!s.deliver(0));
    for _ in 0..job.count * 2 {
        s.inventory.add(job.block);
    }
    assert!(s.deliver(0));
    assert!(!s.deliver(0));
    assert_eq!(s.coins, job.reward);
    assert_eq!(s.inventory.count(job.block), job.count);
}

#[test]
fn villagers_move_in_and_go_home_at_night() {
    let (mut s, mut world) = standing(Mode::Creative);
    let village = a_village(&mut s);
    for x in -20..=20 {
        for z in -20..=20 {
            world.set_block(IVec3::new(x, 79, z), Block::Stone);
        }
    }
    struct Home<'a>(&'a Flat, crate::world::village::Village);
    impl Terrain for Home<'_> {
        fn block(&self, p: IVec3) -> Block {
            self.0.block(p)
        }
        fn set_blocks(&mut self, _: &[(IVec3, Block)]) -> usize {
            0
        }
        fn villages(&self, _: i32, _: i32, _: i32) -> Vec<crate::world::village::Village> {
            vec![self.1]
        }
    }
    let land = Home(&world, village);
    let at = Vec3::new(0.5, 80.0, 0.5);
    for _ in 0..600 {
        s.folk.update(1.0 / 30.0, &land, &[at], 1.0);
    }
    assert_eq!(s.folk.list.len(), 12);
    let day = s.folk.list[0].position;
    for _ in 0..1800 {
        s.folk.update(1.0 / 30.0, &land, &[at], 0.0);
    }
    assert!(s.folk.list[0].position.distance(day) > 4.0, "went home");
}

#[test]
fn only_the_plank_of_a_shut_door_is_in_the_way() {
    use crate::game::player::Player;
    // Quarter 0 hangs on the low x side of its cell.
    let door = Block::door(0, false, false);
    let at = |x: f32| Player::collides(Vec3::new(x, 0.0, 0.5), &|p| if p == IVec3::ZERO { door } else { Block::Air });
    assert!(at(0.3), "against the plank");
    assert!(!at(0.8), "the rest of the cell is free");
    let open = Block::door(0, true, false);
    assert!(!Player::collides(Vec3::new(0.3, 0.0, 0.5), &|p| if p == IVec3::ZERO { open } else { Block::Air }));
}

#[test]
fn villagers_open_a_door_before_going_through_and_shut_it_after() {
    let (mut s, mut world) = standing(Mode::Creative);
    let village = a_village(&mut s);
    for x in -20..=20 {
        for z in -20..=20 {
            world.set_block(IVec3::new(x, 79, z), Block::Stone);
        }
    }
    // Walls with a door across the way home of the first house.
    let (hx, hz) = crate::world::village::HOUSES[0];
    let door = IVec3::new(hx, 80, hz + 2);
    for x in -3..=3 {
        for y in 80..83 {
            world.set_block(IVec3::new(hx + x, y, hz + 2), Block::Stone);
        }
    }
    world.set_block(door, Block::door(3, false, false));
    world.set_block(door + IVec3::Y, Block::door(3, false, true));
    struct Home<'a>(&'a Flat, crate::world::village::Village);
    impl Terrain for Home<'_> {
        fn block(&self, p: IVec3) -> Block {
            self.0.block(p)
        }
        fn set_blocks(&mut self, _: &[(IVec3, Block)]) -> usize {
            0
        }
        fn villages(&self, _: i32, _: i32, _: i32) -> Vec<crate::world::village::Village> {
            vec![self.1]
        }
    }
    let at = Vec3::new(0.5, 80.0, 0.5);
    let (mut opened, mut shut) = (false, false);
    for tick in 0..2400 {
        let daylight = if tick < 600 { 1.0 } else { 0.0 };
        s.folk.update(1.0 / 30.0, &Home(&world, village), &[at], daylight);
        for &(_, open) in &s.folk.doors {
            opened |= open;
            shut |= !open && opened;
        }
        s.folk_doors(&mut world);
    }
    assert!(opened && shut, "{opened} {shut}");
}

#[test]
fn bandits_attack_and_a_cleared_camp_gives_up_its_chest_and_bounty() {
    use crate::world::camp::Camp;
    let (mut s, mut world) = standing(Mode::Survival);
    let camp = Camp { cell: (0, 0), centre: IVec3::new(0, 79, 0) };
    for x in -20..=20 {
        for z in -20..=20 {
            world.set_block(IVec3::new(x, 79, z), Block::Stone);
        }
    }
    world.set_block(camp.loot(), Block::Chest);
    struct Raid<'a>(&'a mut Flat, Camp);
    impl Terrain for Raid<'_> {
        fn block(&self, p: IVec3) -> Block {
            self.0.block(p)
        }
        fn set_blocks(&mut self, edits: &[(IVec3, Block)]) -> usize {
            self.0.set_blocks(edits)
        }
        fn camps(&self, _: i32, _: i32, _: i32) -> Vec<Camp> {
            vec![self.1]
        }
    }
    let land = Raid(&mut world, camp);
    s.player.teleport(Vec3::new(0.5, 80.0, 0.5));
    for _ in 0..300 {
        s.live_bandits(1.0 / 30.0, &land);
    }
    assert_eq!(s.bandits.list.len(), 5);
    assert!(s.vitals.health < Vitals::default().health, "nobody struck");
    assert!(!s.unlock(camp.loot(), &land), "the chest is watched");
    for i in 0..s.bandits.list.len() {
        s.wound_bandit(i, 100.0);
    }
    assert!(s.camp_is(camp.cell, CLEARED));
    assert!(s.unlock(camp.loot(), &land));
    assert!(s.chests[&camp.loot()].iter().any(Option::is_some));
    let coins = s.coins;
    let village = a_village(&mut s);
    let bounty = Some(village::Bounty { camp: camp.cell, way: String::new() });
    s.trading = Some(village::Trading { village, role: None, bounty });
    assert!(s.deliver(crate::game::trade::JOBS));
    assert!(!s.deliver(crate::game::trade::JOBS), "paid once");
    assert_eq!(s.coins, coins + BOUNTY);
}

fn floor(world: &mut Flat) {
    for x in -40..=40 {
        for z in -40..=40 {
            world.set_block(IVec3::new(x, 79, z), Block::Stone);
        }
    }
}

#[test]
fn a_chest_lid_swings_open_and_shut() {
    let (mut s, mut world) = standing(Mode::Survival);
    let at = IVec3::new(2, 80, 0);
    world.set_block(at, Block::Chest.turned(2));
    s.hold_open = Some(Hold::Chest(at));
    for _ in 0..30 {
        s.swing_lids(1.0 / 30.0, &mut world);
    }
    assert_eq!(world.block(at), Block::ChestOpen);
    assert_eq!(s.lids[0].lift, 1.0);
    s.hold_open = None;
    for _ in 0..30 {
        s.swing_lids(1.0 / 30.0, &mut world);
    }
    assert_eq!(world.block(at), Block::Chest.turned(2));
    assert!(s.lids.is_empty());
}

#[test]
fn a_bed_marks_home_and_is_slept_in_only_after_dark() {
    let (mut s, mut world) = standing(Mode::Survival);
    let foot = IVec3::new(2, 80, 0);
    world.set_block(foot, Block::bunk(0, false));
    world.set_block(foot + IVec3::X, Block::bunk(0, true));
    s.air.daylight = 1.0;
    s.lie_down(foot + IVec3::X, &world);
    assert_eq!(s.home, Some(foot));
    assert!(!s.slept, "too light");
    s.air.daylight = 0.0;
    s.lie_down(foot, &world);
    assert!(s.nap.is_some() && !s.slept, "lies down first");
    for _ in 0..150 {
        s.doze_off(1.0 / 30.0);
    }
    assert!(s.slept && s.nap.is_none());
    assert!(s.waking(Vec3::ZERO).distance(foot.as_vec3()) < 2.0);
    assert!(s.remove(foot + IVec3::X, &mut world));
    assert_eq!(world.block(foot), Block::Air);
    assert_eq!(s.home, None);
}

#[test]
fn raiders_rob_the_house_and_give_it_back_when_beaten() {
    let (mut s, mut world) = standing(Mode::Survival);
    floor(&mut world);
    let home = IVec3::new(0, 80, 0);
    let chest = IVec3::new(3, 80, 0);
    let mut inside = [None; CHEST_SLOTS];
    inside[0] = Some(Stack { block: Block::IronIngot, count: 5 });
    s.chests.insert(chest, inside);
    s.player.teleport(Vec3::new(0.5, 80.0, 30.5));
    s.air.daylight = 0.0;
    s.start_raid(None, home, &world);
    assert!(s.raid.is_some());
    for _ in 0..600 {
        s.live_bandits(1.0 / 30.0, &world);
        if s.chests[&chest][0].is_none() {
            break;
        }
    }
    assert!(s.chests[&chest][0].is_none(), "nothing was taken");
    for i in 0..s.bandits.list.len() {
        s.wound_bandit(i, 100.0);
    }
    assert!(s.raid.is_none());
}

#[test]
fn idle_bandits_stroll_about_their_camp() {
    use crate::world::camp::Camp;
    let (mut s, mut world) = standing(Mode::Creative);
    floor(&mut world);
    let camp = Camp { cell: (0, 0), centre: IVec3::new(0, 79, 0) };
    struct Land<'a>(&'a Flat, Camp);
    impl Terrain for Land<'_> {
        fn block(&self, p: IVec3) -> Block {
            self.0.block(p)
        }
        fn set_blocks(&mut self, _: &[(IVec3, Block)]) -> usize {
            0
        }
        fn camps(&self, _: i32, _: i32, _: i32) -> Vec<Camp> {
            vec![self.1]
        }
    }
    s.live_bandits(1.0 / 30.0, &Land(&world, camp));
    let before: Vec<Vec3> = s.bandits.list.iter().map(|b| b.position).collect();
    let mut walked = vec![0.0_f32; before.len()];
    for _ in 0..600 {
        s.live_bandits(1.0 / 30.0, &Land(&world, camp));
        for (i, b) in s.bandits.list.iter().enumerate() {
            walked[i] = walked[i].max(b.position.distance(before[i]));
        }
    }
    assert!(walked.iter().filter(|&&d| d > 1.5).count() >= 3, "{walked:?}");
}

#[test]
fn a_placed_part_faces_the_way_the_placer_looks() {
    for quarter in 0..4_u8 {
        let (mut s, mut world) = standing(Mode::Survival);
        floor(&mut world);
        s.player.yaw = f32::from(quarter) * std::f32::consts::FRAC_PI_2;
        s.player.pitch = -0.6;
        s.inventory.slots[0] = Some(Stack { block: Block::DriverSeat, count: 1 });
        let spot = s.target(&world).expect("ground ahead").before;
        hold(&mut s, &mut world, PLACE, 0.5);
        assert_eq!(world.block(spot), Block::DriverSeat.turned(quarter));
    }
}

/// A board on a floor with a chest of food and a roofed, lamp-lit bed.
fn a_homestead(world: &mut Flat) -> IVec3 {
    floor(world);
    let board = IVec3::new(0, 80, 0);
    world.set_block(board, Block::JobBoard);
    world.set_block(IVec3::new(3, 80, 0), Block::Chest);
    world.set_block(IVec3::new(-4, 80, 0), Block::bunk(0, false));
    world.set_block(IVec3::new(-3, 80, 0), Block::bunk(0, true));
    world.set_block(IVec3::new(-4, 80, 1), Block::Lantern);
    world.set_block(IVec3::new(-4, 83, 0), Block::Planks);
    board
}

#[test]
fn a_settler_moves_in_once_there_is_a_bed_and_food_and_works_each_day() {
    let (mut s, mut world) = standing(Mode::Survival);
    let board = a_homestead(&mut world);
    let chest = IVec3::new(3, 80, 0);
    s.open_colony(board, &world);
    assert_eq!(s.free_beds.len(), 1);
    assert!(!s.invite(), "no food yet");
    let mut inside = [None; CHEST_SLOTS];
    inside[0] = Some(Stack { block: Block::SmokedMeat, count: 8 });
    inside[1] = Some(Stack { block: Block::Wood, count: 2 });
    s.chests.insert(chest, inside);
    assert!(s.invite());
    s.look_over(&world);
    assert!(s.free_beds.is_empty());
    assert!(s.progress.earned > 0);

    s.air.day = 2;
    s.live_colony(0.1, &world);
    assert_eq!(s.colony.as_ref().unwrap().day, 2);
    assert_eq!(s.colony_stores().0, 6);

    s.folk.keep_settlers(s.colony.as_ref().unwrap(), &world, s.player.position, false);
    assert_eq!(s.folk.list.len(), 1);
    for _ in 0..30 * 30 {
        s.folk.update(1.0 / 30.0, &world, &[s.player.position], 0.0);
    }
    assert!(s.folk.list[0].asleep, "walks to bed at night: {}", s.folk.list[0].position);

    world.set_block(board, Block::Air);
    s.look_over(&world);
    assert!(s.colony.is_none());
}

#[test]
fn a_balloon_climbs_on_coal_holds_its_height_and_comes_down_softly() {
    let (mut s, mut world) = standing(Mode::Survival);
    floor(&mut world);
    s.vehicles.push(Vehicle::new(Craft::Balloon, Vec3::new(0.5, 80.0, 0.5), 0.0));
    s.riding = Some(0);
    for _ in 0..3 {
        s.inventory.add(Block::CoalOre);
    }
    let fly = |s: &mut Session, world: &Flat, input: Input, secs: f32| {
        for _ in 0..(secs * 30.0) as usize {
            s.keys = input;
            s.roll_vehicles(1.0 / 30.0, world);
        }
    };
    let up = Input { jump: true, ..Default::default() };
    let on = Input { forward: true, ..Default::default() };
    let down = Input { descend: true, ..Default::default() };
    fly(&mut s, &world, on, 1.0);
    assert!(
        (s.vehicles[0].position - Vec3::new(0.5, 80.0, 0.5)).length() < 0.1,
        "goes nowhere on the ground: {}",
        s.vehicles[0].position
    );
    fly(&mut s, &world, up, 5.0);
    let high = s.vehicles[0].position.y;
    assert!(high > 88.0 && s.vehicles[0].aloft(), "{high}");
    assert!(s.inventory.count(Block::CoalOre) < 3, "burns coal");
    fly(&mut s, &world, on, 6.0);
    let held = s.vehicles[0].position;
    assert!((held.y - high).abs() < 4.0, "holds height: {high} {held}");
    assert!(held.x > 8.0, "steers where asked: {held}");
    fly(&mut s, &world, down, 12.0);
    assert!(!s.vehicles[0].aloft(), "lands: {}", s.vehicles[0].position);
    assert_eq!(s.vehicles[0].health, 16.0, "softly");
}

/// Deep water over the usual floor, with a sunken town in it.
struct Sea(HashMap<IVec3, Block>, crate::world::deep::Hold);

impl Terrain for Sea {
    fn block(&self, p: IVec3) -> Block {
        self.0.get(&p).copied().unwrap_or(if p.y < 80 { Block::Stone } else { Block::Water })
    }

    fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
        self.0.extend(changes.iter().copied());
        changes.len()
    }

    fn holds(&self, _: i32, _: i32, _: i32) -> Vec<crate::world::deep::Hold> {
        vec![self.1]
    }
}

fn drowned() -> (Session, Sea) {
    let mut s = standing(Mode::Survival).0;
    s.mobs.list.clear();
    s.inventory.slots = [None; SLOTS];
    let hold = crate::world::deep::Hold { cell: (2, 3), centre: IVec3::new(0, 79, 0) };
    (s, Sea(HashMap::new(), hold))
}

fn dive(s: &mut Session, sea: &mut Sea, buttons: Buttons, seconds: f32) {
    for _ in 0..(seconds * 60.0) as u32 {
        s.update(Input::default(), buttons, 1.0 / 60.0, sea);
    }
}

#[test]
fn a_sunken_town_is_noticed_and_gives_up_its_treasure_once() {
    let (mut s, mut sea) = drowned();
    dive(&mut s, &mut sea, Buttons::default(), 0.1);
    assert!(s.progress.has(20), "nobody noticed the town");
    let chest = sea.1.loot();
    assert!(s.sealed(chest, &sea));
    sea.set_block(chest, Block::Chest);
    assert!(!s.remove(chest, &mut sea), "broken unopened");
    s.salvage(chest, &sea);
    let pearls = |s: &Session| s.chests[&chest].iter().flatten().any(|stack| stack.block == Block::Pearl);
    assert!(pearls(&s) && s.coins >= 80 && !s.sealed(chest, &sea));
    let coins = s.coins;
    s.salvage(chest, &sea);
    assert_eq!(s.coins, coins, "found twice");
}

#[test]
fn the_sea_people_trade_for_pearls_and_come_to_no_harm() {
    let (mut s, sea) = drowned();
    s.player.pitch = 0.0;
    s.mobs.list.push(mobs::Mob::new(mobs::Kind::Merfolk, Vec3::new(2.5, 80.4, 0.5)));
    assert!(s.barter(&sea));
    assert!(s.inventory.slots.iter().all(Option::is_none), "something for nothing");
    s.inventory.add(Block::Pearl);
    assert!(s.barter(&sea));
    assert_eq!(s.inventory.count(Block::Pearl), 0);
    assert!(s.inventory.slots.iter().any(Option::is_some));
    s.mobs.strike(0, s.player.position);
    assert!(s.mobs.list[0].dying.is_none());
}

#[test]
fn diving_gear_works_by_being_carried() {
    let (mut s, mut sea) = drowned();
    s.vitals.warmth = 0.0;
    dive(&mut s, &mut sea, Buttons::default(), 4.0);
    let bare = (s.vitals.air, s.vitals.wet);
    let (mut s, mut sea) = drowned();
    for block in [Block::AirTank, Block::DiveSuit, Block::Flippers, Block::DiveMask] {
        s.inventory.add(block);
    }
    dive(&mut s, &mut sea, Buttons::default(), 4.0);
    assert!(s.vitals.air > bare.0 + 3.0 && s.vitals.wet < bare.1);
    assert!(s.player.fins > 1.0 && s.gear().mask);
}

#[test]
fn kelp_comes_down_from_where_it_is_cut_and_leaves_water() {
    let (mut s, mut sea) = drowned();
    let foot = IVec3::new(3, 80, 0);
    for y in 0..5 {
        sea.set_block(foot + IVec3::Y * y, Block::Kelp);
    }
    assert!(s.remove(foot + IVec3::Y * 2, &mut sea));
    let left: Vec<Block> = (0..5).map(|y| sea.block(foot + IVec3::Y * y)).collect();
    assert_eq!(left, [Block::Kelp, Block::Kelp, Block::Water, Block::Water, Block::Water]);
}

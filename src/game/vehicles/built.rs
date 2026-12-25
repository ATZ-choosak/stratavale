//! Machines put together from blocks: taking them off a build lift, how they
//! float, drive and sail, and setting them back.

use glam::{IVec3, Mat3, Vec3};

use super::{Craft, GRAVITY, Vehicle, surface_at};
use crate::game::Terrain;
use crate::world::block::Block;
use crate::world::chunk::HEIGHT;

/// The most blocks a machine can be made of.
pub const MAX_PARTS: usize = 256;
/// How far from the lift's column it may reach.
const SPREAD: i32 = 8;

/// One block of a machine.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    /// Its centre: forward, up and right of the machine's bottom centre.
    pub at: Vec3,
    pub block: Block,
}

/// How heavy a block is beside the water it pushes aside.
fn weight(block: Block) -> f32 {
    match block.base() {
        Block::Planks | Block::Workbench | Block::Chest => 0.45,
        Block::Wood => 0.6,
        Block::Leaves | Block::AmberLeaves | Block::PineLeaves => 0.2,
        Block::DriverSeat | Block::PassengerSeat => 0.3,
        Block::Pivot => 0.7,
        Block::Canvas | Block::Thatch => 0.2,
        Block::Crate | Block::Barrel | Block::Door | Block::TimberFrame => 0.5,
        Block::DriveWheel => 0.6,
        Block::Propeller => 0.8,
        Block::Glass => 1.2,
        Block::Engine => 1.8,
        Block::EngineCopper => 2.1,
        Block::EngineIron => 2.6,
        Block::Dirt | Block::Grass | Block::DryGrass | Block::Sand | Block::RedSand | Block::Gravel | Block::Snow => {
            1.6
        }
        Block::Anvil => 4.0,
        _ => 2.5,
    }
}

fn mass(parts: &[Part]) -> f32 {
    parts.iter().map(|p| weight(p.block)).sum::<f32>().max(0.1)
}

fn count(parts: &[Part], block: Block) -> usize {
    parts.iter().filter(|p| p.block.base() == block).count()
}

/// Height of the underside above the machine's position.
pub(super) fn bottom(parts: &[Part]) -> f32 {
    let low = parts.iter().map(|p| p.at.y - 0.5).fold(f32::MAX, f32::min);
    if parts.is_empty() { 0.0 } else { low }
}

pub(super) fn size(parts: &[Part]) -> (f32, f32) {
    let reach = |p: &Part| p.at.x.abs().max(p.at.z.abs()) + 0.5;
    let half = parts.iter().map(reach).fold(0.5, f32::max);
    let height = parts.iter().map(|p| p.at.y + 0.5).fold(1.0, f32::max);
    (half, height)
}

/// Whether enough of it is wet to sail.
pub(super) fn afloat(v: &Vehicle, terrain: &impl Terrain) -> bool {
    submerged(v, terrain) > mass(&v.parts) * 0.3
}

/// The volume under water, in blocks.
fn submerged(v: &Vehicle, terrain: &impl Terrain) -> f32 {
    v.parts
        .iter()
        .filter_map(|p| {
            let centre = v.place(p.at);
            surface_at(centre - Vec3::Y * 0.45, terrain).map(|s| (s - (centre.y - 0.5)).clamp(0.0, 1.0))
        })
        .sum()
}

/// The new rate of rising: weight pulls down, the water under it pushes up.
pub(super) fn buoyancy(v: &Vehicle, dt: f32, terrain: &impl Terrain) -> f32 {
    let wet = submerged(v, terrain);
    let lift = (wet / mass(&v.parts)).min(2.0);
    let mut rise = v.rise + GRAVITY * 0.6 * (lift - 1.0) * dt;
    if wet > 0.0 {
        rise -= rise * (3.0 * dt).min(1.0);
    }
    rise.clamp(-20.0, 4.0)
}

/// Whether the part can be driven: a wheel set to roll the way the machine
/// faces, or a screw.
fn drivable(block: Block) -> bool {
    match block.base() {
        Block::DriveWheel => block.quarter().is_multiple_of(2),
        Block::Propeller => true,
        _ => false,
    }
}

/// Each engine that is coupled to something it can turn.
fn working(v: &Vehicle) -> impl Iterator<Item = f32> {
    v.parts.iter().enumerate().filter_map(|(i, p)| {
        let coupled = v.links.iter().any(|&(from, to)| {
            usize::from(from) == i && v.parts.get(usize::from(to)).is_some_and(|t| drivable(t.block))
        });
        p.block.engine_power().filter(|_| coupled)
    })
}

/// Engines pushing against weight.
fn power(v: &Vehicle) -> f32 {
    working(v).sum::<f32>() * 12.0 / mass(&v.parts)
}

/// Whether an engine is coupled to the screw at `index`.
fn screw_driven(v: &Vehicle, index: usize) -> bool {
    v.links.iter().any(|&(from, to)| {
        usize::from(to) == index && v.parts.get(usize::from(from)).is_some_and(|p| p.block.engine_power().is_some())
    })
}

/// Whether the wheel at `index` sits on a pivot that the driver's seat works,
/// and which way it is turned: front wheels with the turn, back ones against.
pub fn steered(v: &Vehicle, index: usize) -> Option<f32> {
    let wheel = v.parts.get(index)?;
    v.links.iter().find_map(|&(from, to)| {
        let (seat, pivot) = (v.parts.get(usize::from(from))?, v.parts.get(usize::from(to))?);
        let works = seat.block.base() == Block::DriverSeat && pivot.block == Block::Pivot;
        let beside = usize::from(to) == index || pivot.at.distance(wheel.at) < 1.1;
        (works && beside).then_some(if pivot.at.x >= seat.at.x - 0.5 { 1.0 } else { -1.0 })
    })
}

/// Whether the driver can turn it: steered wheels, or a driven screw.
pub fn steerable(v: &Vehicle) -> bool {
    v.free_steer
        || (0..v.parts.len()).any(|i| {
            let part = v.parts[i].block.base();
            part == Block::DriveWheel && steered(v, i).is_some() || part == Block::Propeller && screw_driven(v, i)
        })
}

/// Whether a screw is under water.
fn screw_wet(v: &Vehicle, terrain: &impl Terrain) -> bool {
    let mut screws =
        v.parts.iter().enumerate().filter(|&(i, p)| p.block.base() == Block::Propeller && screw_driven(v, i));
    screws.any(|(_, p)| surface_at(v.place(p.at) - Vec3::Y * 0.3, terrain).is_some_and(|s| v.place(p.at).y - 0.4 < s))
}

/// Whether it stands on its wheels.
fn on_wheels(v: &Vehicle) -> bool {
    let low = bottom(&v.parts);
    v.parts.iter().any(|p| p.block.base() == Block::DriveWheel && p.at.y - 0.5 < low + 0.1)
}

pub(super) fn top_speed(v: &Vehicle, terrain: &impl Terrain) -> f32 {
    let driven = if v.fuel > 0.0 { power(v) } else { 0.0 };
    // Better engines also raise the speed it tops out at.
    let best = working(v).fold(1.0, f32::max);
    if screw_wet(v, terrain) && driven > 0.0 {
        let screws = count(&v.parts, Block::Propeller).min(4) as f32;
        (3.0 + driven * 2.0 + screws).min(9.0 + 3.0 * best)
    } else if on_wheels(v) {
        if driven > 0.0 { (4.0 + driven * 2.5).min(10.0 + 3.0 * best) } else { 1.4 }
    } else if afloat(v, terrain) {
        // Poled along.
        1.2
    } else {
        0.3
    }
}

/// How quickly it takes up a new speed.
pub(super) fn ease(v: &Vehicle, afloat: bool) -> f32 {
    let quick = 0.5 + power(v);
    if afloat { quick.min(1.2) } else { quick.clamp(1.0, 3.0) }
}

/// Long machines swing round slowly.
pub(super) fn turn_rate(v: &Vehicle) -> f32 {
    (2.4 / (1.0 + size(&v.parts).0 * 0.35)).clamp(0.6, 1.8)
}

/// Quarter turns that bring the world into the frame of a machine heading
/// `quarter`.
fn into_frame(quarter: i32) -> Mat3 {
    Mat3::from_rotation_y(quarter as f32 * std::f32::consts::FRAC_PI_2)
}

/// Whole and half numbers come out of quarter turns a hair off.
fn tidy(v: Vec3) -> Vec3 {
    (v * 2.0).round() * 0.5
}

/// Every block built on the lift at `lift`.
pub fn structure(lift: IVec3, terrain: &impl Terrain) -> Result<Vec<IVec3>, &'static str> {
    let start = lift + IVec3::Y;
    let belongs = |c: IVec3| {
        let block = terrain.block(c);
        c.y > lift.y
            && c.y < HEIGHT
            && (c.x - lift.x).abs() <= SPREAD
            && (c.z - lift.z).abs() <= SPREAD
            && (block.is_solid() || block.door_state().is_some())
            && !matches!(block, Block::Bedrock | Block::BuildLift | Block::LiftPost)
    };
    if !belongs(start) {
        return Err("Build on top of the lift first");
    }
    let mut cells = vec![start];
    let mut next = 0;
    while next < cells.len() {
        let here = cells[next];
        next += 1;
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
            let there = here + d;
            if belongs(there) && !cells.contains(&there) {
                cells.push(there);
            }
        }
        if cells.len() > MAX_PARTS {
            return Err("Too big, or it touches the hillside: keep it clear of the ground");
        }
    }
    Ok(cells)
}

/// The blocks standing on the lift, as a machine whose front is the way the
/// driver's seat looks, and the cells they were taken from. `links` are the
/// couplings made with the wrench. Says why if there is nothing to drive.
pub fn assemble(
    lift: IVec3,
    links: &[(IVec3, IVec3)],
    terrain: &impl Terrain,
) -> Result<(Vehicle, Vec<IVec3>), &'static str> {
    let cells = structure(lift, terrain)?;
    let seat = cells.iter().map(|&c| terrain.block(c)).find(|b| b.base() == Block::DriverSeat);
    let Some(seat) = seat else { return Err("It needs a driver seat") };
    let lo = cells.iter().fold(IVec3::MAX, |a, &c| a.min(c));
    let hi = cells.iter().fold(IVec3::MIN, |a, &c| a.max(c));
    let mut pivot = (lo + hi + IVec3::ONE).as_vec3() * 0.5;
    pivot.y = lo.y as f32;
    let quarter = i32::from(seat.quarter());
    let turn = into_frame(quarter);
    let parts = cells
        .iter()
        .map(|&c| {
            let block = terrain.block(c);
            let at = tidy(turn * (c.as_vec3() + 0.5 - pivot));
            Part { at, block: facing(block, i32::from(block.quarter()) - quarter) }
        })
        .collect();
    let mut machine = Vehicle::new(Craft::Built, pivot, quarter as f32 * std::f32::consts::FRAC_PI_2);
    machine.parts = parts;
    let index = |c: IVec3| cells.iter().position(|&x| x == c).map(|i| i as u16);
    machine.links = links.iter().filter_map(|&(a, b)| Some((index(a)?, index(b)?))).collect();
    Ok((machine, cells))
}

/// `block` facing `quarter`, if it is one that faces a way.
fn facing(block: Block, quarter: i32) -> Block {
    if block.is_directional() { block.turned(quarter.rem_euclid(4) as u8) } else { block }
}

/// A machine set back into blocks.
pub struct Pieces {
    pub cells: Vec<(IVec3, Block)>,
    pub links: Vec<(IVec3, IVec3)>,
}

/// The cells a machine fills when set back on the lift at `lift`, squared up,
/// or None if something is in the way.
pub fn take_apart(machine: &Vehicle, lift: IVec3, terrain: &impl Terrain) -> Option<Pieces> {
    let quarter = (machine.yaw / std::f32::consts::FRAC_PI_2).round() as i32;
    let turn = into_frame(-quarter);
    let offsets: Vec<(Vec3, Block)> = machine
        .parts
        .iter()
        .map(|p| (tidy(turn * p.at), facing(p.block, i32::from(p.block.quarter()) + quarter)))
        .collect();
    let lo = offsets.iter().fold(Vec3::MAX, |a, &(o, _)| a.min(o));
    let hi = offsets.iter().fold(Vec3::MIN, |a, &(o, _)| a.max(o));
    // Over the lift's column, moved only as far as keeps to whole cells.
    let first = offsets.first()?.0;
    let middle = lift.as_vec3() + 0.5 - (lo + hi) * 0.5;
    let pivot_x = (middle.x + first.x).floor() + 0.5 - first.x;
    let pivot_z = (middle.z + first.z).floor() + 0.5 - first.z;
    let pivot = Vec3::new(pivot_x, lift.y as f32 + 1.5 - lo.y, pivot_z);
    let cells: Vec<(IVec3, Block)> = offsets.iter().map(|&(o, b)| ((pivot + o).floor().as_ivec3(), b)).collect();
    // One of them must rest on the lift, so it can be taken up again.
    let shift = if cells.iter().any(|&(c, _)| c == lift + IVec3::Y) {
        IVec3::ZERO
    } else {
        let low = cells.iter().filter(|(c, _)| c.y == lift.y + 1);
        let near = low.min_by_key(|(c, _)| (c.x - lift.x).abs() + (c.z - lift.z).abs())?.0;
        lift + IVec3::Y - near
    };
    let cells: Vec<(IVec3, Block)> = cells.into_iter().map(|(c, b)| (c + shift, b)).collect();
    let at = |i: u16| cells.get(usize::from(i)).map(|&(c, _)| c);
    let links = machine.links.iter().filter_map(|&(a, b)| Some((at(a)?, at(b)?))).collect();
    let free = cells.iter().all(|&(c, _)| c.y < HEIGHT && terrain.block(c) == Block::Air);
    free.then_some(Pieces { cells, links })
}

/// Couples every engine to every wheel and screw, for machines saved before
/// there was a wrench.
pub fn couple_all(machine: &mut Vehicle) {
    let of = |wanted: fn(Block) -> bool| -> Vec<u16> {
        let parts = machine.parts.iter().enumerate();
        parts.filter(|(_, p)| wanted(p.block)).map(|(i, _)| i as u16).collect()
    };
    let engines = of(|b| b.engine_power().is_some());
    let turned = of(drivable);
    machine.links = engines.iter().flat_map(|&e| turned.iter().map(move |&w| (e, w))).collect();
    machine.free_steer = true;
}

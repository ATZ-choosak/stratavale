//! The bed that marks home, and chest lids that swing.

use super::*;

/// Seconds of watching the sleeper before the dark comes over, and how long
/// it takes to do so.
pub const NAP_WATCH: f32 = 2.6;
pub const NAP_FADE: f32 = 0.9;
/// Seconds the screen takes to clear after sleeping.
pub const DOZE: f32 = 1.6;
/// How quickly a lid swings, in turns of its whole way a second.
const LID_SPEED: f32 = 4.0;

/// Lying in bed, on the way to morning.
#[derive(Clone, Copy, Debug)]
pub struct Nap {
    pub foot: IVec3,
    pub ahead: IVec3,
    pub age: f32,
}

/// A chest whose lid is up or moving.
#[derive(Clone, Copy, Debug)]
pub struct Lid {
    pub at: IVec3,
    pub quarter: u8,
    /// 0 shut to 1 wide open.
    pub lift: f32,
    /// Whether its contents have been shown since it was last shut.
    shown: bool,
}

impl Session {
    pub(super) fn swing_lids(&mut self, dt: f32, terrain: &mut impl Terrain) {
        if let Some(Hold::Chest(at)) = self.hold_open
            && !self.lids.iter().any(|l| l.at == at)
        {
            let block = terrain.block(at);
            if block.base() == Block::Chest {
                self.lids.push(Lid { at, quarter: block.quarter(), lift: 0.0, shown: false });
            }
        }
        let held = self.hold_open;
        let show = &mut self.open_hold;
        self.lids.retain_mut(|lid| {
            let block = terrain.block(lid.at);
            if block.base() != Block::Chest {
                return false;
            }
            let open = held == Some(Hold::Chest(lid.at));
            lid.lift = (lid.lift + if open { dt } else { -dt } * LID_SPEED).clamp(0.0, 1.0);
            if !open {
                lid.shown = false;
            } else if lid.lift >= 1.0 && !lid.shown {
                lid.shown = true;
                *show = true;
            }
            if lid.lift > 0.0 {
                if block != Block::ChestOpen {
                    terrain.set_block(lid.at, Block::ChestOpen);
                }
                return true;
            }
            terrain.set_block(lid.at, Block::Chest.turned(lid.quarter));
            false
        });
    }

    /// Puts every chest back as it is kept, before the world is saved.
    pub fn shut_lids(&mut self, terrain: &mut impl Terrain) {
        for lid in &self.lids {
            if terrain.block(lid.at) == Block::ChestOpen {
                terrain.set_block(lid.at, Block::Chest.turned(lid.quarter));
            }
        }
    }

    /// Right button on a bed: it becomes home, and at night the player sleeps
    /// until morning.
    pub(super) fn lie_down(&mut self, at: IVec3, terrain: &impl Terrain) {
        let Some((quarter, head)) = terrain.block(at).bed_state() else { return };
        let foot = if head { at - ahead(quarter) } else { at };
        let new_home = self.home != Some(foot);
        self.home = Some(foot);
        if self.air.daylight >= 0.3 {
            self.say(
                if new_home { "Home is here now. Sleep when it is dark" } else { "It is too light to sleep" }.into(),
            );
            return;
        }
        let near = |p: Vec3| p.distance(self.player.position) < 24.0;
        if self.raid.is_some() || self.bandits.list.iter().any(|b| b.dying.is_none() && near(b.position)) {
            self.say("Not with bandits about".into());
            return;
        }
        self.nap = Some(Nap { foot, ahead: ahead(quarter), age: 0.0 });
    }

    /// Lets the night go by once the sleeper has settled.
    pub(super) fn doze_off(&mut self, dt: f32) {
        self.doze = (self.doze - dt).max(0.0);
        let Some(nap) = &mut self.nap else { return };
        nap.age += dt;
        if nap.age >= NAP_WATCH + NAP_FADE {
            self.nap = None;
            self.slept = true;
            self.doze = DOZE;
            self.say("You slept until morning".into());
        }
    }

    /// Where to wake after dying: beside the bed, if there is one.
    pub fn waking(&self, spawn: Vec3) -> Vec3 {
        self.home.map_or(spawn, |bed| bed.as_vec3() + Vec3::new(0.5, 0.6, 0.5))
    }
}

/// One cell the way of `quarter`.
pub(super) fn ahead(quarter: u8) -> IVec3 {
    [IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Z][usize::from(quarter % 4)]
}

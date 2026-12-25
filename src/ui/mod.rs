//! On-screen interface: drawing primitives, the HUD and the menu screens.

mod canvas;
mod catalogue;
mod colony;
mod craft;
pub mod font;
mod hud;
mod overlay;
mod screens;
mod trade;

use bytemuck::{Pod, Zeroable};

pub use catalogue::ItemTab;
pub use craft::CraftView;

use crate::game::craft::{Category, recipe_for};
use crate::game::sky::Weather;
use crate::game::{
    CAN_HOLDS, DRAW_SECONDS, FELT, HOTBAR, HUNGRY, Inventory, MAX_AIR, MAX_FOOD, Mode, RELOAD_SECONDS, Session,
};
use crate::net::{Found, NAME_LIMIT as NAME_LIMIT_ONLINE};
use crate::noise;
use crate::storage::keys::Bind;
use crate::storage::settings::{Setting, Settings};
use crate::world::block::Block;
use canvas::Canvas;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct UiVertex {
    /// Clip-space position.
    pub position: [f32; 2],
    pub color: [u8; 4],
    /// Where on the sheet of icons, or below zero for plain colour.
    pub uv: [f32; 2],
}

pub type Color = [u8; 4];

// A field kit: oiled canvas, brass, paper notes and rust.
const WHITE: Color = [234, 226, 206, 255];
const DIM: Color = [170, 160, 138, 255];
const SHADOW: Color = [8, 6, 4, 170];
const PANEL: Color = [34, 32, 25, 238];
const EDGE: Color = [128, 108, 70, 255];
const STITCH: Color = [176, 156, 112, 130];
const SLOT: Color = [54, 50, 38, 236];
const BUTTON: Color = [64, 59, 42, 242];
const BUTTON_HOVER: Color = [104, 84, 48, 252];
const DANGER: Color = [156, 60, 42, 245];
const ACCENT: Color = [224, 138, 54, 255];
const PAPER: Color = [206, 190, 154, 238];
const INK: Color = [50, 40, 28, 255];
pub const WORLDS_PER_PAGE: usize = 5;
pub const NAME_LIMIT: usize = 22;
pub const SEED_LIMIT: usize = 20;
/// An address with a port, like 192.168.100.100:27430.
const ADDRESS_LIMIT: usize = 21;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Worlds,
    Create,
    /// Finding someone else's game on the local network.
    Join,
    Settings,
    /// Choosing keys.
    Controls,
    Playing,
    Paused,
    Inventory,
    Crafting,
    Achievements,
    /// What a cart or boat carries.
    Cargo,
    /// A village stall or job board.
    Trade,
    /// The player's own colony.
    Colony,
    Dead,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Name,
    Seed,
    /// Who this is, and whom to join.
    Player,
    Address,
}

/// A name over another player's head, by its place on the screen from 0 to 1.
#[derive(Clone, Debug)]
pub struct Label {
    pub name: String,
    pub at: (f32, f32),
    pub distance: f32,
}

/// Playing with others, as far as it shows.
pub struct Lan {
    /// Where this world can be joined, while it is open to others.
    pub address: Option<String>,
    /// This is someone else's world.
    pub guest: bool,
    pub players: Vec<String>,
    pub labels: Vec<Label>,
    pub found: Vec<Found>,
    /// What has been typed on the join screen.
    pub name: String,
    pub typed: String,
    pub focus: Field,
    pub calling: bool,
}

impl Default for Lan {
    fn default() -> Self {
        Self {
            address: None,
            guest: false,
            players: Vec::new(),
            labels: Vec::new(),
            found: Vec::new(),
            name: String::new(),
            typed: String::new(),
            focus: Field::Address,
            calling: false,
        }
    }
}

impl Lan {
    pub fn type_text(&mut self, text: &str) {
        let (target, limit) = match self.focus {
            Field::Player => (&mut self.name, NAME_LIMIT_ONLINE),
            _ => (&mut self.typed, ADDRESS_LIMIT),
        };
        type_into(target, limit, text);
    }

    pub fn backspace(&mut self) {
        match self.focus {
            Field::Player => self.name.pop(),
            _ => self.typed.pop(),
        };
    }
}

/// Adds typed characters, skipping ones the font lacks.
fn type_into(target: &mut String, limit: usize, text: &str) {
    for c in text.chars() {
        if target.len() < limit && (c == ' ' || (c.is_ascii() && font::glyph(c) != [0; 7])) {
            target.push(c);
        }
    }
}

/// What has been entered on the "new world" screen.
#[derive(Clone, Debug)]
pub struct CreateForm {
    pub name: String,
    pub seed: String,
    pub mode: Mode,
    pub focus: Field,
}

impl Default for CreateForm {
    fn default() -> Self {
        Self { name: String::new(), seed: String::new(), mode: Mode::Survival, focus: Field::Name }
    }
}

impl CreateForm {
    /// Adds typed characters to the focused box, skipping ones the font lacks.
    pub fn type_text(&mut self, text: &str) {
        let (target, limit) = match self.focus {
            Field::Seed => (&mut self.seed, SEED_LIMIT),
            _ => (&mut self.name, NAME_LIMIT),
        };
        type_into(target, limit, text);
    }

    pub fn backspace(&mut self) {
        match self.focus {
            Field::Seed => self.seed.pop(),
            _ => self.name.pop(),
        };
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Continue,
    Worlds,
    NewForm,
    OpenSettings,
    Back,
    Quit,
    Load(usize),
    Delete(usize),
    Page(i32),
    Focus(Field),
    FormMode,
    Create,
    Resume,
    ToggleMode,
    ToggleWeather,
    SkipTime,
    SaveAndQuit,
    /// The screen for joining a game, and calling one: typed or found.
    JoinGame,
    Join,
    JoinFound(usize),
    OpenToLan,
    Respawn,
    Adjust(Setting, i32),
    Controls,
    Rebind(Bind),
    ResetKeys,
    /// An inventory slot.
    Slot(usize),
    /// A block in the creative catalogue.
    Take(Block),
    ItemTab(ItemTab),
    OpenCrafting,
    CraftTab(Category),
    /// Show a recipe.
    Recipe(usize),
    /// Switch between all recipes and those that can be made.
    CraftReady,
    Craft,
    /// Keep the shown recipe on screen, or stop.
    Pin,
    Achievements,
    /// Creative: jump to the next season.
    NextSeason,
    /// Buy what is in this place on a stall.
    Buy(usize),
    SellSlot(usize),
    /// Hand in a job.
    Deliver(usize),
    Invite,
    NextJob(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// What is being dragged across the inventory.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drag {
    Slot(usize),
    /// A fresh block from the creative catalogue.
    New(Block),
}

/// Everything the interface shows.
pub struct UiState<'a> {
    pub screen: Screen,
    pub session: &'a Session,
    pub settings: &'a Settings,
    /// Saved worlds as (name, mode), newest first.
    pub worlds: &'a [(String, Mode)],
    pub page: usize,
    /// World whose delete button was pressed once.
    pub armed: Option<usize>,
    pub form: &'a CreateForm,
    pub lan: &'a Lan,
    pub mouse: (f32, f32),
    /// Survival slot picked up and waiting to be swapped.
    pub dragging: Option<Drag>,
    /// The action waiting for its new key.
    pub rebinding: Option<Bind>,
    /// Seconds since the program started.
    pub time: f32,
    pub weather: Weather,
    pub time_name: &'a str,
    /// 1 just after being hurt, fading to 0.
    pub hurt: f32,
    pub crosshair: bool,
    /// Something that went wrong, shown on menus.
    pub message: &'a str,
    pub craft: CraftView,
    /// The open tab of the creative catalogue.
    pub item_tab: ItemTab,
    /// The pick the block being mined needs, if the held one will not do.
    pub missing_pick: Option<u8>,
}

pub struct Frame {
    pub vertices: Vec<UiVertex>,
    pub buttons: Vec<(Rect, Action)>,
    /// The inventory window, so a drop outside it can be told apart.
    pub panel: Option<Rect>,
}

impl Frame {
    pub fn action_at(&self, point: (f32, f32)) -> Option<Action> {
        self.buttons.iter().find(|(r, _)| r.contains(point)).map(|&(_, a)| a)
    }
}

pub fn draw(state: &UiState, width: u32, height: u32) -> Frame {
    let (width, height) = (width as f32, height as f32);
    let unit = (height / 360.0).min(width / 520.0).floor().clamp(1.0, 5.0);
    let mut c = Canvas {
        frame: Frame { vertices: Vec::new(), buttons: Vec::new(), panel: None },
        width,
        height,
        unit,
        mouse: state.mouse,
    };
    let full = Rect { x: 0.0, y: 0.0, w: width, h: height };
    let shade = match state.screen {
        Screen::Playing => None,
        Screen::Title => Some([20, 16, 8, 70]),
        Screen::Dead => Some([60, 10, 6, 185]),
        _ => Some([12, 10, 6, 165]),
    };
    if let Some(shade) = shade {
        c.rect(full, shade);
    }

    match state.screen {
        Screen::Playing => {
            if state.session.mode == Mode::Survival {
                let vitals = &state.session.vitals;
                let beyond = |x: f32| ((x - (FELT - 0.1)) / 0.4).clamp(0.0, 1.0);
                c.frost(beyond(-vitals.warmth));
                c.heat(beyond(vitals.warmth), state.time);
                c.droplets(vitals.wet, state.time);
            }
            c.blood(state.hurt);
            c.names(&state.lan.labels);
            if state.crosshair {
                c.crosshair();
            }
            c.hud(state);
            c.guidance(state);
            // The hotbar is not clickable while playing.
            c.frame.buttons.clear();
            if let Some((_, progress)) = state.session.mining {
                let r =
                    Rect { x: width / 2.0 - 20.0 * unit, y: height / 2.0 + 9.0 * unit, w: 40.0 * unit, h: 4.0 * unit };
                c.bar(r, progress, ACCENT);
            }
        }
        Screen::Inventory => c.inventory_screen(state),
        Screen::Cargo => c.cargo_screen(state),
        Screen::Trade => c.trade_screen(state),
        Screen::Colony => c.colony_screen(state),
        Screen::Crafting => c.crafting_screen(state),
        Screen::Achievements => c.achievements_screen(state),
        Screen::Title => c.title_screen(state),
        Screen::Worlds => c.worlds_screen(state),
        Screen::Create => c.create_screen(state),
        Screen::Join => c.join_screen(state),
        Screen::Settings => c.settings_screen(state),
        Screen::Controls => c.controls_screen(state),
        Screen::Paused => c.pause_screen(state),
        Screen::Dead => {
            c.heading("You did not make it");
            c.menu_button(2, "Respawn", Action::Respawn);
            let leave = if state.lan.guest { "Leave the game" } else { "Save and quit to title" };
            c.menu_button(3, leave, Action::SaveAndQuit);
        }
    }
    if !state.message.is_empty() && state.screen != Screen::Playing {
        c.centered(height - 28.0 * unit, unit, state.message, ACCENT);
    }
    c.frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn frame(screen: Screen, mode: Mode, width: u32, height: u32) -> Frame {
        tabbed(screen, mode, width, height, ItemTab::default())
    }

    fn tabbed(screen: Screen, mode: Mode, width: u32, height: u32, item_tab: ItemTab) -> Frame {
        let session = Session::new(mode, Vec3::ZERO);
        let worlds: Vec<(String, Mode)> = (0..7).map(|i| (format!("World {i}"), mode)).collect();
        let found = Found { address: "10.0.0.5:27430".into(), world: "Home base".into(), players: 2, fits: true };
        let lan = Lan { found: vec![found; 3], ..Lan::default() };
        let state = UiState {
            screen,
            session: &session,
            settings: &Settings::default(),
            worlds: &worlds,
            page: 0,
            armed: Some(1),
            form: &CreateForm::default(),
            lan: &lan,
            mouse: (-1.0, -1.0),
            dragging: Some(Drag::New(Block::Stone)),
            rebinding: None,
            time: 1.0,
            weather: Weather::Clear,
            time_name: "Noon",
            hurt: 0.5,
            crosshair: true,
            message: "",
            craft: CraftView::default(),
            item_tab,
            missing_pick: None,
        };
        draw(&state, width, height)
    }

    #[test]
    fn menus_fit_on_screen_and_buttons_do_not_overlap() {
        use Screen::*;
        for (w, h) in [(640, 360), (1280, 720), (1920, 1080), (800, 900)] {
            for screen in [
                Title,
                Worlds,
                Create,
                Join,
                Settings,
                Controls,
                Paused,
                Inventory,
                Crafting,
                Achievements,
                Cargo,
                Trade,
                Dead,
            ] {
                for mode in [Mode::Survival, Mode::Creative] {
                    let f = frame(screen, mode, w, h);
                    for (i, (a, _)) in f.buttons.iter().enumerate() {
                        assert!(a.x >= 0.0 && a.y >= 0.0, "{screen:?} {w}x{h}");
                        assert!(a.x + a.w <= w as f32 && a.y + a.h <= h as f32, "{screen:?} {w}x{h} {a:?}");
                        for (b, _) in &f.buttons[i + 1..] {
                            let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                            assert!(apart, "{screen:?} {w}x{h}: {a:?} {b:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn creative_inventory_offers_every_block() {
        let mut offered = 0;
        for tab in ItemTab::ALL {
            let f = tabbed(Screen::Inventory, Mode::Creative, 1280, 720, tab);
            assert!(f.buttons.iter().any(|(_, a)| *a == Action::ItemTab(tab)));
            for (r, a) in &f.buttons {
                if let Action::Take(block) = *a {
                    assert_eq!(ItemTab::of(block), tab);
                    assert_eq!(f.action_at((r.x + 1.0, r.y + 1.0)), Some(Action::Take(block)));
                    offered += 1;
                }
            }
        }
        assert_eq!(offered, Block::ITEMS.len());
    }

    #[test]
    fn typing_respects_the_font_and_the_limits() {
        let mut form = CreateForm::default();
        form.type_text("Hi\t~ there_1");
        assert_eq!(form.name, "Hi there_1");
        form.type_text(&"x".repeat(100));
        assert_eq!(form.name.len(), NAME_LIMIT);
        form.focus = Field::Seed;
        form.type_text("42");
        form.backspace();
        assert_eq!(form.seed, "4");
    }

    #[test]
    fn the_hud_has_nothing_to_click() {
        assert!(frame(Screen::Playing, Mode::Survival, 1280, 720).buttons.is_empty());
    }
}

//! The roll of the player's own colony.

use super::canvas::Canvas;
use super::*;
use crate::game::colony::fire_each;

impl Canvas {
    pub(super) fn colony_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let session = state.session;
        let top = (self.height * 0.5 - 145.0 * u).round();
        let panel = Rect { x: (self.width / 2.0 - 132.0 * u).round(), y: top, w: 264.0 * u, h: 290.0 * u };
        self.window(panel);
        self.frame.panel = Some(panel);
        let Some(colony) = &session.colony else {
            self.centered(top + 9.0 * u, u, "No colony here", WHITE);
            return;
        };
        let title = format!("YOUR {}", colony.tier().name().to_uppercase());
        self.centered(top + 9.0 * u, u, &title, WHITE);
        let (food, fire) = session.colony_stores();
        let people = colony.settlers.len() as u32;
        let wanted = people * fire_each(session.air.season());
        self.centered(top + 21.0 * u, u, &format!("Food {food}   Fire {fire}"), ACCENT);
        let daily = format!("A day takes {people} food and {wanted} fire");
        self.centered(top + 32.0 * u, u, &daily, DIM);
        let plots: u32 = colony.plots.iter().map(|&(_, n)| n).sum();
        let ground = format!("Planted cells {plots}   Spare beds {}", session.free_beds.len());
        self.centered(top + 43.0 * u, u, &ground, DIM);

        let left = panel.x + 16.0 * u;
        for (i, settler) in colony.settlers.iter().enumerate() {
            let y = top + (58.0 + i as f32 * 18.0) * u;
            self.text(left, y + 4.0 * u, u, &format!("{}. {}", i + 1, settler.job.name()), WHITE);
            let (how, color) = match settler.hungry {
                0 => ("Well", DIM),
                1 => ("Going without", ACCENT),
                _ => ("About to leave", ACCENT),
            };
            self.text(left + 76.0 * u, y + 4.0 * u, u, how, color);
            let button = Rect { x: left + 176.0 * u, y, w: 56.0 * u, h: 15.0 * u };
            self.button(button, "Change", Action::NextJob(i));
        }
        if colony.settlers.is_empty() {
            self.centered(top + 110.0 * u, u, "Nobody lives here yet", DIM);
        }

        let button = Rect { x: (self.width / 2.0 - 45.0 * u).round(), y: top + 244.0 * u, w: 90.0 * u, h: 18.0 * u };
        self.button(button, "Invite", Action::Invite);
        let why = session.no_room();
        if why.is_some() {
            self.rect(button, [0, 0, 0, 120]);
        }
        let line = why.unwrap_or_else(|| "Someone is ready to move in".to_string());
        self.centered(top + 270.0 * u, u, &line, WHITE);
    }
}

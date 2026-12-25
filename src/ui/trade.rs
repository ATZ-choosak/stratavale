//! The village stall and the job board.

use super::canvas::Canvas;
use super::*;
use crate::game::folk::Role;
use crate::game::{BOUNTY, CLEARED, PAID};
use crate::game::{SLOTS, trade};
use crate::world::block::Block;

impl Canvas {
    pub(super) fn trade_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let session = state.session;
        let top = (self.height * 0.5 - 140.0 * u).round();
        let panel = Rect { x: (self.width / 2.0 - 132.0 * u).round(), y: top, w: 264.0 * u, h: 280.0 * u };
        self.window(panel);
        self.frame.panel = Some(panel);
        let coins = format!("Coins: {}", session.coins);
        let Some(trading) = session.trading.clone() else {
            self.centered(top + 9.0 * u, u, &coins, WHITE);
            return;
        };
        let village = trading.village;
        let who = trading.role.map_or("Job board", |r| r.name());
        self.centered(top + 9.0 * u, u, &format!("{} - {who}", village.name().to_uppercase()), WHITE);
        self.centered(top + 21.0 * u, u, &coins, ACCENT);
        let left = ((self.width - 9.0 * 24.0 * u - 8.0 * 3.0 * u) / 2.0).round();

        let Some(role) = trading.role else {
            let day = session.day();
            for (i, job) in trade::jobs(village.cell, day).into_iter().enumerate() {
                let y = top + (40.0 + i as f32 * 46.0) * u;
                self.block_icon(left, y, 22.0 * u, job.block);
                let have = session.inventory.count(job.block);
                let wanted = format!("Bring {} {}", job.count, job.block.name().to_lowercase());
                self.text(left + 30.0 * u, y + 2.0 * u, u, &wanted, WHITE);
                let pay = format!("{} coins - you have {have}", job.reward);
                self.text(left + 30.0 * u, y + 13.0 * u, u, &pay, if have >= job.count { ACCENT } else { DIM });
                let done = session.market.done.contains(&(village.cell, day, i));
                let button = Rect { x: left + 180.0 * u, y: y + 3.0 * u, w: 60.0 * u, h: 18.0 * u };
                self.button(button, if done { "Done" } else { "Hand in" }, Action::Deliver(i));
                if done || have < job.count {
                    self.rect(button, [0, 0, 0, 120]);
                }
            }
            if let Some(bounty) = &trading.bounty {
                let y = top + 182.0 * u;
                self.block_icon(left, y, 22.0 * u, Block::RustPlate);
                let cleared = session.camp_is(bounty.camp, CLEARED);
                let paid = session.camp_is(bounty.camp, PAID);
                self.text(left + 30.0 * u, y + 2.0 * u, u, "Bounty: bandit camp", WHITE);
                let line = format!("{BOUNTY} coins, {}", bounty.way.replace(" blocks", ""));
                self.text(left + 30.0 * u, y + 13.0 * u, u, &line, if cleared { ACCENT } else { DIM });
                let button = Rect { x: left + 180.0 * u, y: y + 3.0 * u, w: 60.0 * u, h: 18.0 * u };
                self.button(button, if paid { "Done" } else { "Claim" }, Action::Deliver(trade::JOBS));
                if paid || !cleared {
                    self.rect(button, [0, 0, 0, 120]);
                }
            }
            self.centered(top + 236.0 * u, u, "New work is posted every day", DIM);
            return;
        };

        let season = session.air.season();
        let free = session.mode == Mode::Creative;
        let mut hint = None;
        for (i, (block, count)) in trade::stock(role, village.speciality).into_iter().enumerate() {
            let r = Rect {
                x: left + (i % 9) as f32 * 27.0 * u,
                y: top + (46.0 + (i / 9) as f32 * 36.0) * u,
                w: 24.0 * u,
                h: 24.0 * u,
            };
            let cost = if free { 0 } else { trade::buy_price(block, village.speciality, season) * count };
            self.slot(r, Some((block, Some(count))), false);
            let price = cost.to_string();
            let color = if cost <= session.coins { WHITE } else { DIM };
            self.text(r.x + ((r.w - Self::text_width(&price, u)) / 2.0).round(), r.y + 26.0 * u, u, &price, color);
            self.frame.buttons.push((r, Action::Buy(i)));
            if r.contains(self.mouse) {
                hint = Some(format!("Buy {count} {} for {cost}", block.name().to_lowercase()));
            }
        }

        if role == Role::Broker {
            self.centered(top + 70.0 * u, u, "The broker buys anything at the full price", DIM);
        }
        self.centered(top + 124.0 * u, u, "Your backpack - click to sell", DIM);
        for i in 0..SLOTS {
            // The hotbar sits apart at the bottom.
            let (column, row) = (i % 9, if i < 9 { 3 } else { i / 9 - 1 });
            let y = top + (136.0 + row as f32 * 27.0 + if i < 9 { 5.0 } else { 0.0 }) * u;
            let r = Rect { x: left + column as f32 * 27.0 * u, y, w: 24.0 * u, h: 24.0 * u };
            let stack = session.inventory.slots[i];
            self.slot(r, stack.map(|s| (s.block, Some(s.count))), false);
            self.frame.buttons.push((r, Action::SellSlot(i)));
            if r.contains(self.mouse)
                && let Some(stack) = stack
            {
                let sold = session.market.sold.get(&(village.cell, stack.block as u16)).copied().unwrap_or(0);
                let name = stack.block.name().to_lowercase();
                hint = Some(match trade::sell_price(stack.block, village.speciality, sold) {
                    Some(full) => {
                        let share = trade::takes(role, stack.block, village.speciality);
                        let each = ((full as f32 * share).round() as u32).max(1);
                        format!("Sell {} {name}, {each} each", stack.count.min(trade::LOT))
                    }
                    None => format!("Nobody here buys {name}"),
                });
            }
        }
        if let Some((note, _)) = &session.note
            && hint.is_none()
        {
            hint = Some(note.clone());
        }
        let line = hint.unwrap_or_else(|| "Point at something to see its price".to_string());
        self.centered(top + 262.0 * u, u, &line, WHITE);
    }
}

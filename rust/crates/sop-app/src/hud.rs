//! Source main HUD numbers only. No HTML, locale formatting, fonts or controls.
use sop_core::{
    clock::Clock,
    health::{Health, MAX_HEALTH},
    money::{TicketKind, Wallet, js_round},
};

/// money.ts validity, shared by purchase prompts and receipts. The
/// remaining time on an active ticket uses a different HUD threshold.
pub fn ticket_label(kind: TicketKind) -> (f64, &'static str) {
    if kind.minutes < 180. {
        (kind.minutes, "min")
    } else {
        (js_round(kind.minutes / 60.), "h")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketUnit {
    Minutes,
    Hours,
}
#[derive(Clone, Copy, Debug)]
pub struct TicketValidity {
    pub amount: f64,
    pub unit: TicketUnit,
}
#[derive(Clone, Copy, Debug)]
pub struct HudSnapshot {
    pub rounded_money: f64,
    pub paid: f64,
    pub got: f64,
    pub paid_visible: bool,
    pub got_visible: bool,
    pub ticket: Option<TicketValidity>,
    pub ticket_expired: bool,
    pub hp: f64,
    pub health_visible: bool,
    pub health_low: bool,
    pub hurt_opacity: f64,
}
/// Source HUD explicitly calls ticketLeft. Sampling may expire the live ticket;
/// return that transition so the host can record TicketCapture::Expired exactly
/// once. The snapshot owns only numbers and allocates nothing.
pub fn sample_hud(wallet: &mut Wallet, health: &Health, clock: &Clock) -> HudSnapshot {
    let held = wallet.held().is_some();
    let paid = if wallet.paid_t > 0.0 {
        wallet.paid
    } else {
        0.0
    };
    let got = if wallet.got_t > 0.0 { wallet.got } else { 0.0 };
    let left = wallet.ticket_left(clock.t);
    let ticket = if left > 0.0 {
        Some(if left < 5400.0 {
            TicketValidity {
                amount: (left / 60.0).ceil(),
                unit: TicketUnit::Minutes,
            }
        } else {
            TicketValidity {
                amount: (left / 3600.0).ceil(),
                unit: TicketUnit::Hours,
            }
        })
    } else {
        None
    };
    let hp = health.value.ceil();
    let health_visible = hp < MAX_HEALTH;
    HudSnapshot {
        rounded_money: js_round(wallet.balance),
        paid,
        got,
        paid_visible: paid != 0.0 && !paid.is_nan(),
        got_visible: got != 0.0 && !got.is_nan(),
        ticket,
        ticket_expired: held && wallet.held().is_none(),
        hp,
        health_visible,
        health_low: health_visible && hp <= 30.0,
        hurt_opacity: js_round(health.flash * 50.0) / 50.0,
    }
}

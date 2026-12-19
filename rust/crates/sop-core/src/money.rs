//! Source `src/money.ts` state and fixed-cell currency formatting.
//! Per-step methods allocate nothing. Callbacks are synchronous and observe the
//! already-mutated wallet, before a ticket purchase stores its new ticket.

use crate::clock::week_wrap;

/// Source money.ts kc, for fixed-cell text in both hosts. Czech nonbreaking
/// spaces occupy ordinary space cells. Each HUD row is already unbreakable.
/// Preserve bounded scientific display for extreme externally supplied values.
pub fn kc(value: f64, czech: bool) -> impl std::fmt::Display {
    struct Amount(f64, bool);
    impl std::fmt::Display for Amount {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let value = self.0;
            if !value.is_finite() {
                return f.write_str("-- Kč");
            }
            if value.abs() > 9_007_199_254_740_991. {
                return write!(f, "{value:.3e} Kč");
            }
            if value.is_sign_negative() {
                f.write_str("-")?;
            }
            let n = value.abs() as u64;
            let separator = if self.1 { ' ' } else { ',' };
            let mut divisor = 1;
            while divisor <= n / 1000 {
                divisor *= 1000;
            }
            write!(f, "{}", n / divisor)?;
            while divisor > 1 {
                divisor /= 1000;
                write!(f, "{separator}{:03}", (n / divisor) % 1000)?;
            }
            f.write_str(" Kč")
        }
    }
    Amount(js_round(value), czech)
}

#[test]
fn money_cells_follow_source_intl_rounding_and_grouping() {
    for (v, en) in [
        (999.49, "999 Kč"),
        (999.5, "1,000 Kč"),
        (1200., "1,200 Kč"),
        (1234.5, "1,235 Kč"),
        (999999.5, "1,000,000 Kč"),
        (-1234.5, "-1,234 Kč"),
    ] {
        assert_eq!(kc(v, false).to_string(), en);
        assert_eq!(kc(v, true).to_string(), en.replace(',', " "));
    }
    assert!(kc(f64::MAX, false).to_string().len() < 20);
}


pub const START_MONEY: f64 = 10_000.0;
pub const GRACE: f64 = 10.0;
pub const FINE: f64 = 1_200.0;
pub const FINE_LATE: f64 = 1_500.0;
pub const CHECK_STOP: f64 = 0.05;
pub const CHECK_METRO: f64 = 0.15;
pub const DECIDE: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TicketKind {
    pub minutes: f64,
    pub price: f64,
}
pub const TICKETS: [TicketKind; 4] = [
    TicketKind {
        minutes: 30.0,
        price: 36.0,
    },
    TicketKind {
        minutes: 90.0,
        price: 46.0,
    },
    TicketKind {
        minutes: 1_440.0,
        price: 140.0,
    },
    TicketKind {
        minutes: 4_320.0,
        price: 340.0,
    },
];
pub const TICKET: TicketKind = TICKETS[1];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldTicket {
    pub from: f64,
    pub minutes: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyKind {
    Spend,
    Earn,
}

#[derive(Clone, Copy, Debug)]
pub struct MoneyEvent<'a> {
    pub kind: MoneyKind,
    pub what: &'a str,
    pub amount: f64,
}

/// Closed list of Source onSpend categories. Never retain a caller's string.
pub const SPEND_KINDS:[&str;5]=["ticket","taxi","fine","shared bike","shared bike left outside a station"];
pub type Spending=[(u32,f64);SPEND_KINDS.len()];

// Only an explicitly observed wallet owns storage. Keep borrowed event names
// bounded and copy before the synchronous callback can re-enter the wallet.
#[derive(Clone, Copy, Debug)]
struct Write {
    name: [u8; 64],
    len: usize,
    delta: f64,
}

#[derive(Clone, Debug)]
struct Journal {
    sequence: u64,
    writes: [Write; 64],
    used: usize,
    refused: bool,
}

impl Journal {
    fn record(&mut self, name: &str, delta: f64) {
        if delta == 0. { return; }
        self.sequence = self.sequence.saturating_add(1);
        if self.refused || self.sequence > 9_007_199_254_740_991 || !delta.is_finite()
            || name.is_empty() || name.len() > 64 || self.used == self.writes.len()
        {
            self.refused = true;
            return;
        }
        let row = &mut self.writes[self.used];
        row.name[..name.len()].copy_from_slice(name.as_bytes());
        row.len = name.len();
        row.delta = delta;
        self.used += 1;
    }
}

#[derive(Clone, Debug)]
pub struct Wallet {
    spending: Option<Spending>,
    journal: Option<Box<Journal>>,
    pub balance: f64,
    pub paid: f64,
    pub paid_t: f64,
    pub got: f64,
    pub got_t: f64,
    ticket: Option<HeldTicket>,
}

#[test]
fn wallet_writes_are_ordered_even_when_callbacks_reverse_the_balance() {
    let mut wallet = Wallet::new(Some(35.));
    assert_eq!(wallet.drain_writes(|_, _| unreachable!()), None);
    assert_eq!(wallet.observe_writes(), 0);
    wallet.take_with(45., "taxi", |wallet, _| {
        assert_eq!(wallet.observe_writes(), 1);
        assert_eq!(wallet.take(5., "ticket"), 0.);
        wallet.give(35., "výplata");
    });
    assert_eq!(wallet.balance, 35.);
    let mut changes = Vec::new();
    assert_eq!(wallet.drain_writes(|k, d| changes.push((k.to_owned(), d))), Some(2));
    assert_eq!(changes, [("taxi".to_owned(), -35.), ("výplata".to_owned(), 35.)]);
    assert_eq!(wallet.drain_writes(|_, _| unreachable!()), Some(2));
    for _ in 0..65 { wallet.give(1., "tip"); }
    assert_eq!(wallet.observe_writes(), 67);
    assert_eq!(wallet.drain_writes(|_, _| unreachable!()), None);
    assert_eq!(wallet.balance, 100.);
    wallet.take(45., "taxi");
    assert_eq!(wallet.observe_writes(), 68);
    assert_eq!(wallet.drain_writes(|_, _| unreachable!()), None);
}

impl Default for Wallet {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Wallet {
    /// Already-parsed, nonempty `?money` value; None means missing/empty.
    pub fn new(money: Option<f64>) -> Self {
        Self {
            balance: money
                .filter(|n| n.is_finite() && *n >= 0.0)
                .map_or(START_MONEY, f64::floor),
            spending:None,
            journal: None,
            paid: 0.0,
            paid_t: 0.0,
            got: 0.0,
            got_t: 0.0,
            ticket: None,
        }
    }

    pub fn from_money_param(raw: Option<&str>) -> Self {
        Self::new(raw.filter(|raw| !raw.is_empty()).map(number_from_string))
    }

    pub fn has(&self, n: f64) -> bool {
        self.balance >= n
    }

    /// A new opt-in interval discards the previous counters, also on opt-out.
    pub fn observe_spending(&mut self,on:bool){
        self.spending=on.then(Spending::default);
    }
    pub fn drain_spending(&mut self)->Option<Spending>{
        self.spending.as_mut().map(std::mem::take)
    }

    /// Begin once per observed wallet. Status polling must not reset history.
    pub fn observe_writes(&mut self) -> u64 {
        self.journal.get_or_insert_with(|| Box::new(Journal {
            sequence: 0,
            writes: [Write { name: [0; 64], len: 0, delta: 0. }; 64],
            used: 0,
            refused: false,
        })).sequence
    }

    /// None means evidence is unavailable. Never emit a truncated interval.
    pub fn drain_writes(&mut self, mut emit: impl FnMut(&str, f64)) -> Option<u64> {
        let journal = self.journal.as_deref_mut()?;
        if journal.refused { return None; }
        for row in &journal.writes[..journal.used] {
            emit(std::str::from_utf8(&row.name[..row.len]).expect("copied event name"), row.delta);
        }
        journal.used = 0;
        Some(journal.sequence)
    }

    pub fn take(&mut self, n: f64, what: &str) -> f64 {
        self.take_with(n, what, |_, _| {})
    }

    pub fn take_with<'a>(
        &mut self,
        n: f64,
        what: &'a str,
        on_spend: impl FnOnce(&mut Self, MoneyEvent<'a>),
    ) -> f64 {
        let got = js_max(0.0, js_min(self.balance, js_round(n)));
        let before = self.balance;
        self.balance -= got;
        if let Some(journal) = &mut self.journal { journal.record(what, self.balance - before); }
        if got > 0.0 {
            if let Some(rows)=self.spending.as_mut()
                && let Some(i)=SPEND_KINDS.iter().position(|&s|s==what) {
                rows[i].0=rows[i].0.saturating_add(1);
                rows[i].1+=got;
            }
            self.paid = got;
            self.paid_t = 3.0;
            on_spend(
                self,
                MoneyEvent {
                    kind: MoneyKind::Spend,
                    what,
                    amount: got,
                },
            );
        }
        got
    }

    pub fn give(&mut self, n: f64, what: &str) -> f64 {
        self.give_with(n, what, |_, _| {})
    }

    pub fn give_with<'a>(
        &mut self,
        n: f64,
        what: &'a str,
        on_earn: impl FnOnce(&mut Self, MoneyEvent<'a>),
    ) -> f64 {
        let got = js_max(0.0, js_round(n));
        let before = self.balance;
        self.balance += got;
        if let Some(journal) = &mut self.journal { journal.record(what, self.balance - before); }
        if got > 0.0 {
            self.got = got;
            self.got_t = 4.0;
            on_earn(
                self,
                MoneyEvent {
                    kind: MoneyKind::Earn,
                    what,
                    amount: got,
                },
            );
        }
        got
    }

    pub fn ticket_left(&mut self, now: f64) -> f64 {
        let Some(ticket) = self.ticket else {
            return 0.0;
        };
        let left = ticket.minutes * 60.0 - week_wrap(now - ticket.from);
        if left <= 0.0 {
            self.ticket = None;
            return 0.0;
        }
        left
    }

    pub fn has_ticket(&mut self, now: f64) -> bool {
        self.ticket_left(now) > 0.0
    }
    pub fn held(&self) -> Option<HeldTicket> {
        self.ticket
    }
    pub fn set_held(&mut self, ticket: Option<HeldTicket>) {
        self.ticket = ticket;
    }

    pub fn buy_ticket(&mut self, now: f64, kind: TicketKind) -> bool {
        self.buy_ticket_with(now, kind, |_, _| {})
    }

    pub fn buy_ticket_with(
        &mut self,
        now: f64,
        kind: TicketKind,
        on_spend: impl FnOnce(&mut Self, MoneyEvent<'_>),
    ) -> bool {
        if !self.has(kind.price) {
            return false;
        }
        self.take_with(kind.price, "ticket", on_spend);
        self.ticket = Some(HeldTicket {
            from: now,
            minutes: kind.minutes,
        });
        true
    }

    pub fn update(&mut self, dt: f64) {
        if self.paid_t > 0.0 {
            self.paid_t = js_max(0.0, self.paid_t - dt);
        }
        if self.got_t > 0.0 {
            self.got_t = js_max(0.0, self.got_t - dt);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PidState {
    Ticket,
    Grace,
    Dodging,
    Checked,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PidRide {
    pub state: Option<PidState>,
    pub left: f64,
}

impl PidRide {
    pub fn on(&self) -> bool {
        self.state.is_some()
    }
    pub fn board(&mut self, wallet: &mut Wallet, now: f64) {
        if wallet.has_ticket(now) {
            self.state = None;
            return;
        }
        self.state = Some(PidState::Grace);
        self.left = GRACE;
    }
    pub fn buy(&mut self, wallet: &mut Wallet, now: f64, kind: TicketKind) -> bool {
        self.buy_with(wallet, now, kind, |_, _| {})
    }
    pub fn buy_with(
        &mut self,
        wallet: &mut Wallet,
        now: f64,
        kind: TicketKind,
        on_spend: impl FnOnce(&mut Wallet, MoneyEvent<'_>),
    ) -> bool {
        if !matches!(self.state, Some(PidState::Grace | PidState::Dodging)) {
            return false;
        }
        if !wallet.buy_ticket_with(now, kind, on_spend) {
            return false;
        }
        self.state = None;
        true
    }
    pub fn update(&mut self, real_dt: f64) {
        if self.state != Some(PidState::Grace) {
            return;
        }
        self.left -= real_dt;
        if self.left <= 0.0 {
            self.state = Some(PidState::Dodging);
        }
    }
    pub fn check(&mut self, chance: f64, roll: f64) -> bool {
        if !matches!(self.state, Some(PidState::Grace | PidState::Dodging)) || roll >= chance {
            return false;
        }
        self.state = Some(PidState::Checked);
        true
    }
    pub fn leave(&mut self) {
        self.state = None;
    }
}

/// Applied resume state from `src/main.ts`. The original SaveData stays separate.
#[derive(Clone, Copy, Debug)]
pub struct ResumeVitals {
    pub money: f64,
    pub health: f64,
    pub heat: f64,
}
impl ResumeVitals {
    pub fn from_source(money: f64, health: f64, heat: f64) -> Self {
        Self {
            money: js_max(0.0, money.floor()),
            health: js_max(1.0, js_min(100.0, health)),
            heat: js_max(0.0, js_min(40.0, heat)),
        }
    }
}

// JS Math.round ties toward +infinity and preserves -0. Avoid (n + .5).floor(),
// which rounds the addition itself at large magnitudes and near .5.
pub fn js_round(n: f64) -> f64 {
    if !n.is_finite() || n == 0.0 {
        return n;
    }
    if (-0.5..0.0).contains(&n) {
        return -0.0;
    }
    let floor = n.floor();
    if n - floor < 0.5 { floor } else { floor + 1.0 }
}

pub(crate) fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() || b.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else {
        a.min(b)
    }
}
pub(crate) fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_positive() || b.is_sign_positive() {
            0.0
        } else {
            -0.0
        }
    } else {
        a.max(b)
    }
}

/// ECMAScript Number(string), used only for URL initialization. NaN denotes an
/// invalid string. No allocation or arbitrary-size integer dependency required.
pub fn number_from_string(raw: &str) -> f64 {
    let raw = raw.trim_matches(|c: char| matches!(c, '\u{9}'..='\u{d}' | '\u{20}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'));
    if raw.is_empty() {
        return 0.0;
    }
    match raw {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    for (prefix, bits) in [
        ("0x", 4),
        ("0X", 4),
        ("0o", 3),
        ("0O", 3),
        ("0b", 1),
        ("0B", 1),
    ] {
        if let Some(digits) = raw.strip_prefix(prefix) {
            return radix_number(digits, bits);
        }
    }
    let bytes = raw.as_bytes();
    let mut i = usize::from(matches!(bytes[0], b'+' | b'-'));
    let start = i;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let mut digits = i - start;
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        digits += i - start;
    }
    if digits == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return f64::NAN;
        }
    }
    if i != bytes.len() {
        return f64::NAN;
    }
    raw.parse().unwrap_or(f64::NAN)
}

fn radix_number(digits: &str, bits_per_digit: usize) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    let mut length = 0usize;
    let mut top = 0u64;
    let mut sticky = false;
    for byte in digits.bytes() {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => return f64::NAN,
        };
        if usize::from(digit) >= 1 << bits_per_digit {
            return f64::NAN;
        }
        for bit in (0..bits_per_digit).rev() {
            let bit = (digit >> bit) & 1;
            if length == 0 && bit == 0 {
                continue;
            }
            if length < 54 {
                top = (top << 1) | u64::from(bit);
            } else {
                sticky |= bit != 0;
            }
            length = length.saturating_add(1);
        }
    }
    if length <= 53 {
        return top as f64;
    }
    if length > 1_024 {
        return f64::INFINITY;
    }
    let mut significant = top >> 1;
    if top & 1 != 0 && (sticky || significant & 1 != 0) {
        significant += 1;
    }
    significant as f64 * 2.0f64.powi(length as i32 - 53)
}

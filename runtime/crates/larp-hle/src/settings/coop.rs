//! The F7 menu of KXR co-op (`bin\mods\kxr-coop.asi`), a mod with a project of its own whose `HOOK.md` has
//! what is used here. Without the mod F7 is the
//! title's. The mod's work runs on the game's script thread, called by VISE's KXR plugin; VISE is loaded at
//! the first press of F7, as by the F8 menu.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use larp_gpu::overlay::{self, OtherMenu, SettingsCard};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

use super::devmenu::{self, LINE, Mood};
use super::menu::{went_down, wrap};
use super::{BACK, CONFIRM, DOWN, TOGGLE, UP};

const PROTOCOL: u32 = 2;
const START: u32 = 1;
const STOP: u32 = 2;
const HOST: u32 = 3;
const JOIN: u32 = 4;
const PRACTICE: u32 = 5;
const LEAVE: u32 = 6;
const COPY: u32 = 7;
/// The port the mod tries first (its `net.rs`).
const PORT: u16 = 37_210;

/// The mod's `Status` (its `play.rs`, whose modules name the numbers).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Status {
    test: Test,
    /// 0 none, 1 getting ready, 2 in.
    session: u32,
    /// 1 host, 2 guest, 3 practice.
    role: u32,
    players: u32,
    shown: u32,
    word: u32,
    missing: u32,
    router: u32,
    code: [[u8; 20]; 2],
}

/// The traffic test's (`traffic.rs`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Test {
    ready: u32,
    phase: u32,
    seconds_left: u32,
    people: u32,
    cars: u32,
    most_people: u32,
    most_cars: u32,
    usual_us: u32,
    slow_us: u32,
    kbit: u32,
    off_cm: u32,
    off_slow_cm: u32,
    left_people: u32,
    left_cars: u32,
}

#[derive(Clone, Copy)]
struct Mod {
    send: unsafe extern "C" fn(u32),
    read: unsafe extern "C" fn(*mut Status) -> u32,
}

/// What is in the mods folder.
#[derive(Clone, Copy)]
enum Found {
    Nothing,
    /// The mod, made for another KXR version.
    Other,
    Here(Mod),
}

#[derive(Default)]
struct Menu {
    open: bool,
    f7: bool,
    held: u32,
    swallow: bool,
    started: Option<Instant>,
    said: bool,
    cursor: usize,
    /// The session as last written to the log.
    told: [u32; 5],
    drawn: Option<(SettingsCard, Instant)>,
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);

/// The mod, if it was there when first asked for: mods are loaded before the title starts.
fn the_mod() -> Found {
    static MOD: OnceLock<Found> = OnceLock::new();
    *MOD.get_or_init(|| look().unwrap_or(Found::Other))
}

fn look() -> Option<Found> {
    {
        let name: Vec<u16> = "kxr-coop.asi\0".encode_utf16().collect();
        // SAFETY: names that end in a zero; the exports have these signatures at this protocol, asked first.
        // Mods stay loaded until the game ends.
        unsafe {
            let module = GetModuleHandleW(name.as_ptr());
            if module.is_null() {
                return Some(Found::Nothing);
            }
            let protocol: unsafe extern "C" fn() -> u32 =
                std::mem::transmute(GetProcAddress(module, c"kxr_coop_protocol".as_ptr().cast())?);
            if protocol() != PROTOCOL {
                tracing::warn!("co-op: kxr-coop.asi is from another KXR version");
                return None;
            }
            let send = GetProcAddress(module, c"kxr_coop_send".as_ptr().cast())?;
            let read = GetProcAddress(module, c"kxr_coop_read".as_ptr().cast())?;
            Some(Found::Here(Mod {
                send: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn(u32)>(send),
                read: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn(*mut Status) -> u32>(read),
            }))
        }
    }
}

/// As `devmenu::input`, before it. True if nobody else is to get this poll.
pub fn input(held: u32, f7: bool, anything: bool) -> bool {
    let found = the_mod();
    let mut status = Status::default();
    let status = match found {
        Found::Nothing => return false,
        Found::Other => None,
        // SAFETY: the mod's export, found at this protocol, and a `Status` of its layout.
        Found::Here(m) => (unsafe { (m.read)(&raw mut status) } != 0).then_some(status),
    };
    let mut guard = MENU.lock().unwrap_or_else(PoisonError::into_inner);
    let menu = guard.get_or_insert_with(Menu::default);
    let now = Instant::now();
    if let Some(s) = status {
        tell(menu, &s);
    }
    let (taken, command) = poll(menu, held, f7, anything, status, now);
    if let (Some(command), Found::Here(m)) = (command, found) {
        menu.said &= command != START;
        // SAFETY: as above.
        unsafe { (m.send)(command) };
    }
    if menu.open {
        let waited = menu.started.map_or(Duration::ZERO, |at| now.duration_since(at));
        let other = matches!(found, Found::Other).then_some("this co-op mod is for another KXR version");
        let card = card(status, other.or(devmenu::failed()), waited, menu.cursor);
        // The numbers of the traffic test change all the time, and each picture takes work: four a second do.
        let due = menu.drawn.as_ref().is_none_or(|(old, at)| {
            *old != card && (old.selected != card.selected || old.title != card.title || now.duration_since(*at) > Duration::from_millis(250))
        });
        if due {
            menu.drawn = Some((card.clone(), now));
            overlay::show_settings_card(card);
        }
    }
    taken
}

fn poll(m: &mut Menu, held: u32, f7: bool, anything: bool, status: Option<Status>, now: Instant) -> (bool, Option<u32>) {
    let pressed = went_down(&mut m.f7, f7);
    let fresh = held & !std::mem::replace(&mut m.held, held);
    let close = |m: &mut Menu| {
        m.open = false;
        m.swallow = true;
        super::set_menu_open(false);
        overlay::hide();
    };
    if !m.open {
        if pressed && !super::menu_open() {
            m.open = true;
            m.drawn = None;
            m.started.get_or_insert(now);
            super::set_menu_open(true);
            devmenu::start();
            return (true, None);
        }
        m.swallow &= anything;
        return (m.swallow, None);
    }
    if pressed || fresh & (BACK | TOGGLE) != 0 {
        close(m);
        return (true, None);
    }
    let Some(s) = status else { return (true, None) };
    let items = items(&s);
    m.cursor = m.cursor.min(items.len() - 1);
    if fresh & UP != 0 {
        m.cursor = (m.cursor + items.len() - 1) % items.len();
    }
    if fresh & DOWN != 0 {
        m.cursor = (m.cursor + 1) % items.len();
    }
    if fresh & CONFIRM == 0 || s.test.ready == 0 {
        return (true, None);
    }
    let command = items[m.cursor].0;
    match command {
        // The player drives on while these run.
        START | PRACTICE => close(m),
        HOST | JOIN | LEAVE => m.cursor = 0,
        _ => {}
    }
    (true, Some(command))
}

/// What Enter can do now, and what is said about it.
fn items(s: &Status) -> Vec<(u32, &'static str, &'static str)> {
    if matches!(s.test.phase, 1 | 2) {
        return vec![(STOP, "Stop the traffic test", "The streets fill up again by themselves.")];
    }
    if s.session != 0 {
        let mut all = vec![(LEAVE, if s.role == 1 { "Stop hosting" } else { "Leave" }, "Your own game goes on.")];
        if s.role == 1 && s.code[0][0] != 0 {
            all.insert(0, (COPY, "Copy the code", "Send it to your friends. Only people with this code can join."));
        }
        return all;
    }
    vec![
        (HOST, "Host a game", "You get a code for up to 3 friends. Your router opens a port while you host."),
        (JOIN, "Join with a code", "First copy your friend's code (Ctrl+C), then press Enter here."),
        (PRACTICE, "Practice with a pretend player", "It joins like a friend and goes along beside you."),
        (START, "Traffic test", "Drive through a busy street for 60 seconds. It measures what sharing costs."),
    ]
}

/// The end of the last session, or the answer to the last command.
fn word(word: u32) -> Option<(&'static str, Mood)> {
    Some(match word {
        1 => ("The session has ended.", Mood::Plain),
        2 => ("That game is full: 4 players is the most.", Mood::Bad),
        3 => ("You and the host have different versions of the needed mods.", Mood::Bad),
        4 => ("No answer. Ask for a new code, and check that both have the same KXR.", Mood::Bad),
        5 => ("The connection was lost.", Mood::Bad),
        6 => ("There is no code on your clipboard. Copy the whole code first.", Mood::Bad),
        7 => ("Code copied.", Mood::Good),
        8 => ("You need all three mods to play together.", Mood::Bad),
        9 => ("Windows did not give a network connection.", Mood::Bad),
        _ => return None,
    })
}

fn code(s: &Status) -> String {
    s.code.as_flattened().iter().take_while(|b| **b != 0).map(|b| char::from(*b)).collect()
}

/// Changes go to the log, without the code or an address.
fn tell(menu: &mut Menu, s: &Status) {
    let t = &s.test;
    if t.phase == 3 && !menu.said {
        menu.said = true;
        println!(
            "co-op test     most {} cars and {} people; one look {} us, slow {} us; {} kbit/s to a friend; off by {} cm, slow {} cm; emptied: {} cars and {} people left",
            t.most_cars, t.most_people, t.usual_us, t.slow_us, t.kbit, t.off_cm, t.off_slow_cm, t.left_cars, t.left_people
        );
    }
    let now = [s.session, s.role, s.players, s.shown, s.word];
    if std::mem::replace(&mut menu.told, now) != now {
        println!("co-op          session {} role {} players {} shown {} word {} router {}", s.session, s.role, s.players, s.shown, s.word, s.router);
    }
}

/// How things stand, in one line.
fn line(status: Option<Status>, failed: Option<&str>, waited: Duration) -> (String, Mood) {
    if let Some(why) = failed {
        return (format!("Not available: {why}."), Mood::Bad);
    }
    let Some(s) = status else {
        return if waited > devmenu::START {
            ("Did not start. It needs game version 1.0.2.1.".into(), Mood::Bad)
        } else {
            ("Starting...".into(), Mood::Plain)
        };
    };
    if s.word == 7 && s.session != 0 {
        return ("Code copied. Send it to your friends.".into(), Mood::Good);
    }
    let (text, mood) = match (s.test.phase, s.session, s.role) {
        (1, ..) => return (format!("Measuring your traffic. {} seconds left, keep driving.", s.test.seconds_left), Mood::Good),
        (2, ..) => return (format!("Emptying the streets. {} seconds left, keep driving.", s.test.seconds_left), Mood::Good),
        _ if s.test.ready == 0 => ("Waiting until you are in the game world.", Mood::Plain),
        (_, 1, 1) => ("Getting your game ready for friends...", Mood::Plain),
        (_, 1, _) => ("Joining...", Mood::Plain),
        (_, 2, 1) => ("You are hosting.", Mood::Good),
        (_, 2, 3) if s.shown == 0 => ("The pretend player is on its way. Walk or drive around.", Mood::Good),
        (_, 2, 3) => ("The pretend player is beside you.", Mood::Good),
        (_, 2, _) => ("You are in a friend's game.", Mood::Good),
        (4, ..) => ("The traffic test stopped: the game did not answer.", Mood::Bad),
        _ => word(s.word).unwrap_or(("You are playing alone.", Mood::Plain)),
    };
    (text.into(), mood)
}

fn card(status: Option<Status>, failed: Option<&str>, waited: Duration, cursor: usize) -> SettingsCard {
    let (text, mood) = line(status, failed, waited);
    let mut other = OtherMenu { heading: "CO-OP", key: "F7", keys: "F7    CLOSE", good: mood == Mood::Good, ..OtherMenu::default() };
    let mut card = SettingsCard { title: "PLAY TOGETHER".into(), status: text, warning: mood == Mood::Bad, ..SettingsCard::default() };
    let Some(s) = status.filter(|_| failed.is_none()) else {
        card.other = Some(other);
        return card;
    };
    let items = items(&s);
    card.selected = cursor.min(items.len() - 1);
    card.rows = items.iter().map(|(_, name, _)| ((*name).into(), String::new())).collect();
    card.details = wrap(items[card.selected].2, LINE);
    other.keys = "UP / DOWN    MOVE          ENTER    DO IT          F7    CLOSE";
    let mut fact = |name: &str, value: String, warns: bool| other.facts.push((name.into(), value, warns));
    if s.session == 2 {
        card.title = ["CONNECTED", "HOSTING", "IN A FRIEND'S GAME", "PRACTICE"][s.role.min(3) as usize].into();
        card.page = format!("{} / 4", s.players);
        fact("Friends near you", s.shown.to_string(), false);
        if s.role == 1 {
            fact("Code", code(&s), false);
            if s.router == 2 {
                fact("Router", "No port opened".into(), true);
                card.details = wrap(&format!("Only people in your home can join. For others, open UDP port {PORT} to this PC in your router."), LINE);
            }
        }
    }
    if s.session == 0 && s.missing != 0 {
        for (i, name) in ["Homestead", "Real Car Logos (carswap)", "ViceGarageBoats"].iter().enumerate() {
            if s.missing & 1 << i != 0 {
                fact(name, "Missing or off".into(), true);
            }
        }
        if card.selected < 2 {
            card.details = wrap("Add these on the Mods page in KXR first, then you can host or join.", LINE);
        }
    }
    let t = s.test;
    if s.session == 0 && matches!(t.phase, 1..=3) {
        card.title = "TRAFFIC TEST".into();
        fact("Cars and people within 200 m now", format!("{} and {}", t.cars, t.people), false);
        fact("Most at once", format!("{} and {}", t.most_cars, t.most_people), false);
        fact("Upload per friend", format!("{} kbit/s", t.kbit), false);
        if t.phase != 1 {
            let ms = |us: u32| f64::from(us) / 1000.0;
            fact("Time per look, 20 a second", format!("{:.2} ms, slow {:.2} ms", ms(t.usual_us), ms(t.slow_us)), false);
            fact("Moving cars drawn off by", format!("{} cm, worst 5% {} cm", t.off_cm, t.off_slow_cm), false);
            fact("Left after emptying the streets", format!("{} and {}", t.left_cars, t.left_people), false);
        }
    }
    card.other = Some(other);
    card
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: [[u8; 20]; 2] = [*b"9G0E-J31C-0A0B-KC0M-", *b"4AH5-6T8R-V7WX-Y2Z3\0"];

    fn press(m: &mut Menu, key: u32, s: Status) -> Option<u32> {
        m.held = 0;
        poll(m, key, false, true, Some(s), Instant::now()).1
    }

    #[test]
    fn enter_does_what_the_cursor_is_on() {
        let mut m = Menu { open: true, ..Menu::default() };
        let ready = Status { test: Test { ready: 1, ..Test::default() }, ..Status::default() };
        assert_eq!(press(&mut m, CONFIRM, Status::default()), None);
        assert_eq!(press(&mut m, CONFIRM, ready), Some(HOST));
        // Held, it does not ask again.
        assert_eq!(poll(&mut m, CONFIRM, false, true, Some(ready), Instant::now()), (true, None));
        assert_eq!((press(&mut m, DOWN, ready), press(&mut m, CONFIRM, ready)), (None, Some(JOIN)));
        press(&mut m, UP, ready);
        assert_eq!((m.cursor, press(&mut m, CONFIRM, ready), m.open), (3, Some(START), false));
        m.open = true;
        let hosting = Status { session: 2, role: 1, players: 1, code: CODE, ..ready };
        assert_eq!((press(&mut m, UP, hosting), press(&mut m, CONFIRM, hosting)), (None, Some(COPY)));
        press(&mut m, DOWN, hosting);
        assert_eq!(press(&mut m, CONFIRM, hosting), Some(LEAVE));
        let testing = Status { test: Test { ready: 1, phase: 2, ..Test::default() }, ..Status::default() };
        assert_eq!(press(&mut m, CONFIRM, testing), Some(STOP));
        assert_eq!(size_of::<Status>(), 14 * 4 + 7 * 4 + 40);
    }

    /// The plugin that gives the mod its turn and this menu each hold the number; one left behind and nothing
    /// of the mod runs. The mod's own is asked when it is loaded.
    #[test]
    fn both_sides_of_the_hook_speak_the_same_protocol() {
        let bridge = include_str!("../../../../apps/devmenu/src/lib.rs");
        assert!(bridge.contains(&format!("\nconst COOP_PROTOCOL: u32 = {PROTOCOL};")));
    }

    #[test]
    fn f7_opens_and_closes_every_time() {
        let _one = super::super::menu::ONE_MENU.lock().unwrap_or_else(PoisonError::into_inner);
        let mut m = Menu::default();
        for round in 0..3 {
            for (down, open) in [(true, true), (true, true), (false, true), (true, false), (true, false), (false, false)] {
                poll(&mut m, 0, down, down, None, Instant::now());
                assert_eq!(m.open, open, "round {round}");
            }
        }
        // Escape closes it, and F7 opens it again.
        for (held, f7, open) in [(0, true, true), (0, false, true), (BACK, false, false), (0, false, false), (0, true, true), (0, false, true), (0, true, false)] {
            poll(&mut m, held, f7, f7 || held != 0, None, Instant::now());
            assert_eq!(m.open, open);
        }
    }

    /// `KXR_PANELS=<folder>`: the menu in some states, as raw RGB files named by their size.
    #[test]
    #[ignore = "writes pictures"]
    fn cards_to_look_at() {
        let dir = std::path::PathBuf::from(std::env::var("KXR_PANELS").unwrap());
        let ready = Status { test: Test { ready: 1, ..Test::default() }, ..Status::default() };
        let test = Test { ready: 1, phase: 3, most_people: 61, most_cars: 48, people: 12, cars: 20, usual_us: 420, slow_us: 1310, kbit: 310, off_cm: 4, off_slow_cm: 31, ..Test::default() };
        for (name, status, failed, cursor) in [
            ("1-alone", Some(ready), None, 1),
            ("2-missing", Some(Status { missing: 5, word: 8, ..ready }), None, 0),
            ("3-hosting", Some(Status { session: 2, role: 1, players: 3, shown: 2, router: 2, code: CODE, word: 7, ..ready }), None, 0),
            ("4-practice", Some(Status { session: 2, role: 3, players: 2, shown: 1, ..ready }), None, 0),
            ("5-other", None, Some("this co-op mod is for another KXR version"), 0),
            ("6-test", Some(Status { test, ..Status::default() }), None, 3),
        ] {
            let (w, h, rgb) = overlay::preview_card(card(status, failed, Duration::ZERO, cursor), (3440, 1440)).unwrap();
            std::fs::write(dir.join(format!("{name}-{w}x{h}.rgb")), rgb.concat()).unwrap();
        }
    }

    #[test]
    fn every_state_has_a_card_whose_lines_fit() {
        let test = Test { ready: 1, seconds_left: 60, ..Test::default() };
        for n in 0..5 * 3 * 4 * 10u32 {
            let s = Status { test: Test { phase: n % 5, ..test }, session: n / 5 % 3, role: n / 15 % 4, players: 4, shown: 3, word: n / 60, missing: 7, router: 2, code: CODE };
            for cursor in 0..4 {
                let c = card(Some(s), None, Duration::ZERO, cursor);
                assert!(c.selected < c.rows.len() && c.details.len() <= 2 && !c.title.is_empty());
                assert!(c.status.len() <= 76, "{}", c.status);
            }
        }
    }
}

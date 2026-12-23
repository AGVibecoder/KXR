//! What the menu's commands do in the game. The argument layouts were read from the handlers in game version
//! 1.0.2.1, the one VISE has a profile for: an entity and a vector take two slots each, everything else one.

use crate::{MAX_RETURNS, Status, log};

/// The commands (`larp-hle` `settings/devmenu.rs` has the same numbers).
pub mod command {
    /// To the waypoint on the map.
    pub const TELEPORT: u32 = 1;
    /// The clock to this hour.
    pub const HOUR: u32 = 2;
    /// Whether the clock stands still.
    pub const HOLD_TIME: u32 = 3;
    /// The weather by its name's hash; 0 gives it back to the game.
    pub const WEATHER: u32 = 4;
    pub const LIGHTNING: u32 = 5;
    /// How many people, in percent of the game's own number.
    pub const PEOPLE: u32 = 6;
    /// How many cars, driving and parked, in percent.
    pub const CARS: u32 = 7;
}

/// What [`Status::note`] says.
pub mod note {
    pub const TELEPORTING: u32 = 1;
    pub const ARRIVED: u32 = 2;
    pub const NO_WAYPOINT: u32 = 3;
    pub const TELEPORT_FAILED: u32 = 4;
    pub const HALTED: u32 = 5;
}

pub trait Natives {
    fn call(&mut self, hash: u64, args: &[u64]) -> Option<[u64; MAX_RETURNS]>;
    /// A command faulted: none runs any more.
    fn halted(&self) -> bool;
}

const PLAYER_ID: u64 = 0xBE0F_39BF_DF49_C015;
const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
const IS_SCREEN_FADED_IN: u64 = 0x0430_B50D_C806_5BD9;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const IS_WAYPOINT_ACTIVE: u64 = 0x3954_A11B_DFD4_E440;
const GET_WAYPOINT_COORDS: u64 = 0x3C08_78C4_D64C_F2F8;
const START_PLAYER_TELEPORT: u64 = 0xA122_59A4_2077_DD3A;
const UPDATE_PLAYER_TELEPORT: u64 = 0x8D34_043E_3C62_31B9;
const IS_PLAYER_TELEPORT_ACTIVE: u64 = 0x787C_014A_F7A1_1514;
const STOP_PLAYER_TELEPORT: u64 = 0xB99F_E417_F7A7_479E;
const SET_CLOCK_TIME: u64 = 0x04D2_1127_C5AD_3A60;
const PAUSE_CLOCK: u64 = 0x6D40_C881_B2E5_A6F3;
const GET_CLOCK_HOURS: u64 = 0x3D4E_6E66_37D3_0DF7;
const GET_CLOCK_MINUTES: u64 = 0x47DC_2440_B1E9_DDCE;
const SET_WEATHER_TYPE: u64 = 0x01F6_A4A5_A6E8_B0E5;
const SET_WEATHER_TYPE_FROZEN: u64 = 0x247E_EB50_28B5_3208;
const CLEAR_OVERRIDE_WEATHER: u64 = 0x9001_C33C_7F5C_670E;
const CLEAR_WEATHER_TYPE_PERSIST: u64 = 0xECE1_B516_27A2_01A3;
const GET_NEXT_WEATHER_TYPE_HASH_NAME: u64 = 0x09D5_557C_AEFD_E2C9;
const GET_RAIN_LEVEL: u64 = 0x3ECF_DDB4_6CE4_A0B3;
const FORCE_LIGHTNING_FLASH: u64 = 0xAEF0_5F7F_C962_4A4D;
/// Each takes a share for this frame only: people walking, people doing something at a spot, wandering ones.
const PEOPLE: [u64; 3] = [0x20E1_0293_D13A_DD21, 0x5E3F_C767_85AA_9EBC, 0x1DF5_91DA_54F2_AAC0];
/// The same for cars: all, random, parked.
const CARS: [u64; 3] = [0x03D8_4ECC_9F9C_8B14, 0x6F1E_15F3_E06E_2BBB, 0xC729_E2B5_0120_5689];

/// The weather blends over this long.
const WEATHER_SECONDS: f32 = 8.0;
/// A teleport that is not over by then is given up.
const TELEPORT_SECONDS: f64 = 40.0;
/// How close to the waypoint (over the ground) counts as there.
const NEAR: f32 = 150.0;
/// How often the clock is read back.
const READ_SECONDS: f64 = 0.25;
/// When, after a new weather, the log says what became of it.
const REPORT_SECONDS: f64 = 15.0;

fn f(v: f32) -> u64 {
    u64::from(v.to_bits())
}

fn vector(p: [f32; 3]) -> [u64; 2] {
    [f(p[0]) | f(p[1]) << 32, f(p[2])]
}

fn point(r: [u64; MAX_RETURNS]) -> [f32; 3] {
    [f32::from_bits(r[0] as u32), f32::from_bits((r[0] >> 32) as u32), f32::from_bits(r[1] as u32)]
}

fn is(r: Option<[u64; MAX_RETURNS]>) -> bool {
    r.is_some_and(|r| r[0] & 0xFF != 0)
}

struct Teleport {
    to: [f32; 3],
    player: u64,
    seconds: f64,
}

pub struct Game {
    status: Status,
    teleport: Option<Teleport>,
    since_read: f64,
    /// Until the log line that says what became of a new weather.
    report_in: Option<f64>,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            status: Status { people: 100, cars: 100, ..Status::default() },
            teleport: None,
            since_read: READ_SECONDS,
            report_in: None,
        }
    }
}

impl Game {
    /// One script tick, `dt` seconds after the last: runs the commands `next` has and says how things stand.
    pub fn tick(&mut self, n: &mut impl Natives, dt: f64, mut next: impl FnMut() -> Option<(u32, u32)>) -> Status {
        let ped = n.call(PLAYER_PED_ID, &[]).map_or([0, 0], |r| [r[0], r[1]]);
        // Behind a loading screen the commands wait. A teleport fades the screen itself.
        let playing = ped != [0, 0] && (self.teleport.is_some() || is(n.call(IS_SCREEN_FADED_IN, &[])));
        self.status.ready = u32::from(playing);
        if playing {
            self.follow_teleport(n, ped, dt);
            while self.teleport.is_none()
                && let Some((command, value)) = next()
            {
                self.run(n, command, value);
            }
            self.thin_out(n);
            self.read_back(n, dt);
        }
        if n.halted() {
            self.status.ready = 0;
            self.status.note = note::HALTED;
        }
        self.status
    }

    fn run(&mut self, n: &mut impl Natives, command: u32, value: u32) {
        match command {
            command::TELEPORT => self.start_teleport(n),
            command::HOUR => {
                n.call(SET_CLOCK_TIME, &[u64::from(value % 24), 0, 0, 0]);
                self.since_read = READ_SECONDS;
            }
            command::HOLD_TIME => {
                self.status.time_held = u32::from(value != 0);
                n.call(PAUSE_CLOCK, &[u64::from(value != 0)]);
            }
            command::WEATHER => self.set_weather(n, value),
            command::LIGHTNING => {
                n.call(FORCE_LIGHTNING_FLASH, &[]);
            }
            command::PEOPLE => self.status.people = value.min(100) as i32,
            command::CARS => self.status.cars = value.min(100) as i32,
            _ => {}
        }
    }

    fn set_weather(&mut self, n: &mut impl Natives, weather: u32) {
        self.status.weather = weather;
        n.call(SET_WEATHER_TYPE_FROZEN, &[0]);
        if weather == 0 {
            n.call(CLEAR_OVERRIDE_WEATHER, &[]);
            n.call(CLEAR_WEATHER_TYPE_PERSIST, &[]);
        } else {
            // As the route benchmark sets it, with a blend.
            n.call(SET_WEATHER_TYPE, &[u64::from(weather), 1, 0, 1, f(WEATHER_SECONDS), 0, 0]);
        }
        self.report_in = Some(REPORT_SECONDS);
    }

    fn start_teleport(&mut self, n: &mut impl Natives) {
        if !is(n.call(IS_WAYPOINT_ACTIVE, &[])) {
            self.status.note = note::NO_WAYPOINT;
            return;
        }
        let Some(to) = n.call(GET_WAYPOINT_COORDS, &[]).map(point) else { return };
        let Some(player) = n.call(PLAYER_ID, &[]).map(|r| r[0]) else { return };
        if !to.iter().all(|c| c.is_finite()) || (to[0] == 0.0 && to[1] == 0.0) {
            self.status.note = note::NO_WAYPOINT;
            return;
        }
        let at = vector(to);
        // With the car, onto the ground found there.
        n.call(START_PLAYER_TELEPORT, &[player, at[0], at[1], f(0.0), 1, 1, 1, 0, 0]);
        log(&format!("teleport to {:.0} {:.0} {:.0}", to[0], to[1], to[2]));
        self.teleport = Some(Teleport { to, player, seconds: 0.0 });
        self.status.note = note::TELEPORTING;
    }

    fn follow_teleport(&mut self, n: &mut impl Natives, ped: [u64; 2], dt: f64) {
        let Some(t) = self.teleport.as_mut() else { return };
        t.seconds += dt.clamp(0.0, 1.0);
        let done = is(n.call(UPDATE_PLAYER_TELEPORT, &[t.player])) || !is(n.call(IS_PLAYER_TELEPORT_ACTIVE, &[]));
        let late = t.seconds > TELEPORT_SECONDS;
        if !done && !late {
            return;
        }
        if late {
            n.call(STOP_PLAYER_TELEPORT, &[]);
        }
        let here = n.call(GET_ENTITY_COORDS, &[ped[0], ped[1], 0]).map(point);
        let there = here.is_some_and(|p| (p[0] - t.to[0]).hypot(p[1] - t.to[1]) < NEAR);
        log(&format!("teleport over after {:.1} s, at {here:?}, arrived {there}", t.seconds));
        self.status.note = if there { note::ARRIVED } else { note::TELEPORT_FAILED };
        self.teleport = None;
    }

    fn thin_out(&mut self, n: &mut impl Natives) {
        for (natives, percent) in [(PEOPLE, self.status.people), (CARS, self.status.cars)] {
            if percent < 100 {
                for native in natives {
                    n.call(native, &[f(percent as f32 / 100.0)]);
                }
            }
        }
    }

    fn read_back(&mut self, n: &mut impl Natives, dt: f64) {
        self.since_read += dt;
        if self.since_read >= READ_SECONDS {
            self.since_read = 0.0;
            if let (Some(h), Some(m)) = (n.call(GET_CLOCK_HOURS, &[]), n.call(GET_CLOCK_MINUTES, &[])) {
                (self.status.hour, self.status.minute) = (h[0] as i32, m[0] as i32);
            }
        }
        if let Some(left) = self.report_in.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.report_in = None;
                let now = n.call(GET_NEXT_WEATHER_TYPE_HASH_NAME, &[]).map_or(0, |r| r[0] as u32);
                let rain = n.call(GET_RAIN_LEVEL, &[]).map_or(0.0, |r| f32::from_bits(r[0] as u32));
                log(&format!("weather asked {:#010x}, the game has {now:#010x}, rain {rain:.2}", self.status.weather));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        calls: Vec<(u64, Vec<u64>)>,
        waypoint: Option<[f32; 3]>,
        at: [f32; 3],
        loading: bool,
        teleporting: bool,
        halted: bool,
    }

    impl Natives for Fake {
        fn call(&mut self, hash: u64, args: &[u64]) -> Option<[u64; MAX_RETURNS]> {
            if self.halted {
                return None;
            }
            self.calls.push((hash, args.to_vec()));
            let vec = |p| {
                let v = vector(p);
                [v[0], v[1], 0, 0]
            };
            Some(match hash {
                PLAYER_PED_ID => [7, 9, 0, 0],
                IS_SCREEN_FADED_IN => [u64::from(!self.loading), 0, 0, 0],
                IS_WAYPOINT_ACTIVE => [u64::from(self.waypoint.is_some()), 0, 0, 0],
                GET_WAYPOINT_COORDS => vec(self.waypoint.unwrap_or_default()),
                GET_ENTITY_COORDS => vec(self.at),
                IS_PLAYER_TELEPORT_ACTIVE => [u64::from(self.teleporting), 0, 0, 0],
                GET_CLOCK_HOURS => [13, 0, 0, 0],
                _ => [0; MAX_RETURNS],
            })
        }

        fn halted(&self) -> bool {
            self.halted
        }
    }

    impl Fake {
        fn args(&self, hash: u64) -> Option<&[u64]> {
            self.calls.iter().rev().find(|c| c.0 == hash).map(|c| &c.1[..])
        }
    }

    fn step(g: &mut Game, n: &mut Fake, dt: f64, commands: &[(u32, u32)]) -> Status {
        let mut left = commands.iter().copied();
        g.tick(n, dt, || left.next())
    }

    #[test]
    fn teleport_needs_a_waypoint_and_ends_where_it_was_sent() {
        let (mut g, mut n) = (Game::default(), Fake::default());
        assert_eq!(step(&mut g, &mut n, 0.01, &[(command::TELEPORT, 0)]).note, note::NO_WAYPOINT);
        assert!(n.args(START_PLAYER_TELEPORT).is_none());

        n.waypoint = Some([-1200.0, 340.5, 0.0]);
        n.teleporting = true;
        assert_eq!(step(&mut g, &mut n, 0.01, &[(command::TELEPORT, 0)]).note, note::TELEPORTING);
        let sent = n.args(START_PLAYER_TELEPORT).unwrap();
        assert_eq!(point([sent[1], sent[2], 0, 0]), [-1200.0, 340.5, 0.0]);
        // It fades the screen: that must not stall it.
        n.loading = true;
        assert_eq!(step(&mut g, &mut n, 0.01, &[]).note, note::TELEPORTING);
        n.teleporting = false;
        n.at = [-1195.0, 338.0, 21.0];
        assert_eq!(step(&mut g, &mut n, 0.01, &[]).note, note::ARRIVED);
    }

    #[test]
    fn a_teleport_that_hangs_is_given_up() {
        let mut n = Fake { waypoint: Some([900.0, 900.0, 0.0]), teleporting: true, ..Fake::default() };
        let mut g = Game::default();
        step(&mut g, &mut n, 0.01, &[(command::TELEPORT, 0)]);
        let mut last = Status::default();
        for _ in 0..42 {
            last = step(&mut g, &mut n, 1.0, &[]);
        }
        assert_eq!(last.note, note::TELEPORT_FAILED);
        assert!(n.args(STOP_PLAYER_TELEPORT).is_some());
    }

    #[test]
    fn commands_wait_for_the_world() {
        let (mut g, mut n) = (Game::default(), Fake { loading: true, ..Fake::default() });
        let mut asked = false;
        let s = g.tick(&mut n, 0.01, || {
            asked = true;
            None
        });
        assert_eq!((s.ready, asked), (0, false));
    }

    #[test]
    fn density_is_left_alone_at_full_and_repeated_below() {
        let (mut g, mut n) = (Game::default(), Fake::default());
        step(&mut g, &mut n, 0.01, &[]);
        assert!(PEOPLE.iter().chain(&CARS).all(|&h| n.args(h).is_none()));
        step(&mut g, &mut n, 0.01, &[(command::CARS, 30)]);
        n.calls.clear();
        let s = step(&mut g, &mut n, 0.01, &[]);
        assert_eq!((s.people, s.cars), (100, 30));
        assert!(CARS.iter().all(|&h| n.args(h) == Some(&[f(0.3)][..])));
        assert!(PEOPLE.iter().all(|&h| n.args(h).is_none()));
    }

    #[test]
    fn time_and_weather_reach_the_game_and_go_back_to_it() {
        let (mut g, mut n) = (Game::default(), Fake::default());
        let s = step(&mut g, &mut n, 0.01, &[(command::HOUR, 22), (command::WEATHER, 0x54A6_9840)]);
        assert_eq!((s.hour, s.weather), (13, 0x54A6_9840));
        assert_eq!(n.args(SET_CLOCK_TIME), Some(&[22, 0, 0, 0][..]));
        assert_eq!(n.args(SET_WEATHER_TYPE).unwrap()[0], 0x54A6_9840);
        assert_eq!(step(&mut g, &mut n, 0.01, &[(command::WEATHER, 0)]).weather, 0);
        assert!(n.args(CLEAR_WEATHER_TYPE_PERSIST).is_some());
    }

    #[test]
    fn a_fault_stops_everything() {
        let (mut g, mut n) = (Game::default(), Fake { halted: true, ..Fake::default() });
        let s = step(&mut g, &mut n, 0.01, &[(command::HOUR, 3)]);
        assert_eq!((s.ready, s.note), (0, note::HALTED));
    }
}

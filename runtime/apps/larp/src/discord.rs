//! Shows the game on Discord while it runs: Discord puts the name and the icon of the
//! application below in the player's status. Nothing about the player or the PC is sent, only
//! this process' number and when it started, and only to the Discord on this PC, over its pipe.
//! `KXR_DISCORD=0` leaves it out.

use std::io::{self, Read, Write};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// "GTA 6 on KXR" in Discord's developer portal. Not a secret.
const APPLICATION: &str = "1586372932064641160";
/// Discord may be started, or restarted, after the game.
const AGAIN: Duration = Duration::from_secs(15);
/// Discord's own messages are a few kB.
const LONGEST: u32 = 1 << 20;

pub fn start() {
    let is = |key: &str, value: &str| std::env::var(key).is_ok_and(|v| v.trim() == value);
    if is("KXR_DISCORD", "0") || is("LARP_PRELOAD", "1") {
        return;
    }
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |t| t.as_secs());
    let _ = std::thread::Builder::new()
        .name("kxr-discord".into())
        .spawn(move || {
            loop {
                for n in 0..10 {
                    if let Ok(mut pipe) = std::fs::OpenOptions::new()
                        .read(true)
                        .write(true)
                        .open(format!(r"\\.\pipe\discord-ipc-{n}"))
                    {
                        // Ends when Discord does.
                        let _ = show(&mut pipe, since);
                        break;
                    }
                }
                std::thread::sleep(AGAIN);
            }
        });
}

fn say(pipe: &mut impl Write, kind: u32, text: &str) -> io::Result<()> {
    let mut b = kind.to_le_bytes().to_vec();
    b.extend((text.len() as u32).to_le_bytes());
    b.extend(text.as_bytes());
    // In one piece, as Discord reads it.
    pipe.write_all(&b)
}

fn hear(pipe: &mut impl Read) -> io::Result<(u32, String)> {
    let mut head = [0; 8];
    pipe.read_exact(&mut head)?;
    let number = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    if number(4) > LONGEST {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut text = vec![0; number(4) as usize];
    pipe.read_exact(&mut text)?;
    Ok((number(0), String::from_utf8_lossy(&text).into_owned()))
}

/// Says hello, then what is played, and stays until the other side closes.
fn show(pipe: &mut (impl Read + Write), since: u64) -> io::Result<()> {
    say(
        pipe,
        0,
        &format!(r#"{{"v":1,"client_id":"{APPLICATION}"}}"#),
    )?;
    let mut told = false;
    loop {
        match hear(pipe)? {
            // Its first answer: it knows the application.
            (1, _) if !told => {
                told = true;
                let pid = std::process::id();
                say(
                    pipe,
                    1,
                    &format!(
                        r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{pid},"activity":{{"type":0,"timestamps":{{"start":{since}}}}}}},"nonce":"1"}}"#
                    ),
                )?;
            }
            (1, text) if text.contains(r#""evt":"ERROR""#) => {
                tracing::info!("Discord does not show the game");
            }
            (1, _) => {}
            // A ping wants the same back.
            (3, text) => say(pipe, 4, &text)?,
            _ => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// What Discord says, and what it was told.
    struct Pipe(Cursor<Vec<u8>>, Vec<u8>);

    impl Read for Pipe {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.0.read(b)
        }
    }

    impl Write for Pipe {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.1.write(b)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn tells_discord_once_and_answers_its_pings() {
        let mut says = vec![];
        for (kind, text) in [
            (1, r#"{"cmd":"DISPATCH","evt":"READY"}"#),
            (3, "still there?"),
            (1, r#"{"cmd":"SET_ACTIVITY","evt":null}"#),
            (2, "{}"),
        ] {
            say(&mut says, kind, text).unwrap();
        }
        let mut pipe = Pipe(Cursor::new(says), vec![]);
        show(&mut pipe, 1234).unwrap();
        let mut told = Cursor::new(pipe.1);
        assert_eq!(
            hear(&mut told).unwrap(),
            (0, format!(r#"{{"v":1,"client_id":"{APPLICATION}"}}"#))
        );
        let (kind, text) = hear(&mut told).unwrap();
        assert!(
            kind == 1 && text.contains(r#""start":1234"#) && text.contains("SET_ACTIVITY"),
            "{text}"
        );
        assert_eq!(text.matches('{').count(), text.matches('}').count());
        assert_eq!(hear(&mut told).unwrap(), (4, "still there?".into()));
        assert!(hear(&mut told).is_err(), "nothing else");
    }

    #[test]
    fn nonsense_ends_it() {
        let mut far = 1u32.to_le_bytes().to_vec();
        far.extend(u32::MAX.to_le_bytes());
        for says in [vec![], vec![1, 2, 3], far] {
            assert!(show(&mut Pipe(Cursor::new(says), vec![]), 1).is_err());
        }
    }
}

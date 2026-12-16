//! A short-lived noncanonical terminal session. Keep ISIG so Tokio handles Ctrl-C.
use crate::terminal::Screen;
use std::io::{self, Write};
#[cfg(unix)]
use std::{
    mem::MaybeUninit,
    time::{Duration, Instant},
};
#[cfg(windows)]
use windows_sys::Win32::System::Console::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Up,
    Down,
    Enter,
    Back,
    Quit,
    Cancel,
    Confirm,
    No,
}

pub struct Session {
    #[cfg(unix)]
    original: libc::termios,
    #[cfg(unix)]
    pending: Vec<u8>,
    #[cfg(unix)]
    since: Instant,
    #[cfg(windows)]
    original: u32,
    last: String,
}

impl Session {
    #[cfg(windows)]
    pub fn start() -> io::Result<Self> {
        let mut original = 0;
        // Use the console event queue for keys, not a blocking reader thread.
        unsafe {
            let out = GetStdHandle(STD_ERROR_HANDLE);
            if GetConsoleMode(out, &mut original) == 0
                || SetConsoleMode(out, original | ENABLE_VIRTUAL_TERMINAL_PROCESSING) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        let s = Self {
            original,
            last: String::new(),
        };
        io::stderr().write_all(b"\x1b[?1049h\x1b[?25l")?;
        Ok(s)
    }
    #[cfg(unix)]
    pub fn start() -> io::Result<Self> {
        let mut original = MaybeUninit::<libc::termios>::uninit();
        // SAFETY: stdin is a tty, and the buffer is initialized only on success.
        let original = unsafe {
            if libc::tcgetattr(0, original.as_mut_ptr()) < 0 {
                return Err(io::Error::last_os_error());
            }
            original.assume_init()
        };
        let mut input = original;
        input.c_lflag &= !(libc::ICANON | libc::ECHO);
        input.c_cc[libc::VMIN] = 0;
        input.c_cc[libc::VTIME] = 0;
        // SAFETY: input is a valid termios copied from this fd.
        if unsafe { libc::tcsetattr(0, libc::TCSANOW, &input) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let s = Self {
            original,
            pending: Vec::new(),
            since: Instant::now(),
            last: String::new(),
        };
        io::stderr().write_all(b"\x1b[?1049h\x1b[?25l")?;
        Ok(s)
    }
    pub fn draw(&mut self, t: Screen, lines: &[String]) -> io::Result<()> {
        let mut frame = String::from("\x1b[H");
        for (i, line) in lines.iter().take(t.height).enumerate() {
            if i != 0 {
                frame.push_str("\r\n");
            }
            frame.push_str(&t.line(line.trim_end()));
            frame.push_str("\x1b[K");
        }
        frame.push_str("\x1b[J");
        if frame != self.last {
            let mut out = io::stderr().lock();
            out.write_all(frame.as_bytes())?;
            out.flush()?;
            self.last = frame;
        }
        Ok(())
    }
    #[cfg(windows)]
    pub fn input(&mut self) -> io::Result<Option<Key>> {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        unsafe {
            let input = GetStdHandle(STD_INPUT_HANDLE);
            let mut count = 0;
            if GetNumberOfConsoleInputEvents(input, &mut count) == 0 {
                return Err(io::Error::last_os_error());
            }
            for _ in 0..count {
                let mut rec = INPUT_RECORD::default();
                let mut n = 0;
                if ReadConsoleInputW(input, &mut rec, 1, &mut n) == 0 {
                    return Err(io::Error::last_os_error());
                }
                if n == 0 || rec.EventType != KEY_EVENT as u16 {
                    continue;
                }
                let key = rec.Event.KeyEvent;
                if key.bKeyDown == 0 {
                    continue;
                }
                return Ok(match key.wVirtualKeyCode {
                    VK_UP | VK_K => Some(Key::Up),
                    VK_DOWN | VK_J => Some(Key::Down),
                    VK_RETURN => Some(Key::Enter),
                    VK_ESCAPE => Some(Key::Back),
                    VK_Q => Some(Key::Quit),
                    VK_X => Some(Key::Cancel),
                    VK_Y => Some(Key::Confirm),
                    VK_N => Some(Key::No),
                    _ => None,
                });
            }
        }
        Ok(None)
    }
    #[cfg(unix)]
    pub fn input(&mut self) -> io::Result<Option<Key>> {
        let mut bytes = [0u8; 64];
        if self.pending.len() < 4 {
            // SAFETY: bytes is writable for its full length; VMIN=VTIME=0.
            let n = unsafe { libc::read(0, bytes.as_mut_ptr().cast(), bytes.len()) };
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            if n > 0 {
                self.pending.extend_from_slice(&bytes[..n as usize]);
                self.since = Instant::now();
            }
        }
        if self.pending.is_empty() {
            return Ok(None);
        }
        if self.pending[0] == 27 {
            if self.pending.len() < 3 && self.since.elapsed() < Duration::from_millis(90) {
                return Ok(None);
            }
            if matches!(self.pending.get(1), Some(b'[' | b'O')) && self.pending.len() >= 3 {
                let end = self.pending[2];
                self.pending.drain(..3);
                return Ok(match end {
                    b'A' => Some(Key::Up),
                    b'B' => Some(Key::Down),
                    _ => None,
                });
            }
        }
        Ok(match self.pending.remove(0).to_ascii_lowercase() {
            b'k' => Some(Key::Up),
            b'j' => Some(Key::Down),
            b'q' | 4 => Some(Key::Quit),
            27 => Some(Key::Back),
            b'\r' | b'\n' => Some(Key::Enter),
            b'x' => Some(Key::Cancel),
            b'y' => Some(Key::Confirm),
            b'n' => Some(Key::No),
            _ => None,
        })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        #[cfg(unix)]
        // SAFETY: the original settings came from this same fd.
        unsafe {
            libc::tcsetattr(0, libc::TCSANOW, &self.original);
        }
        let _ = io::stderr().write_all(b"\x1b[?25h\x1b[?1049l");
        #[cfg(windows)]
        unsafe {
            SetConsoleMode(GetStdHandle(STD_ERROR_HANDLE), self.original);
        }
    }
}

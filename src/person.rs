//! Whether the person uses the mouse or the keyboard while the agent works. Wayland tells nobody, so the devices are read, only
//! while there is a request, and only to know that something was pressed: never what.
use std::{
    fs::{File, OpenOptions},
    io::Read,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Escape,
    Key,
    Click,
}

const EV_KEY: u16 = 1;
const KEY_ESC: u16 = 1;
const BTN_MISC: u16 = 0x100;
const BTN_MOUSE: u16 = 0x110;
const BTN_TASK: u16 = 0x117;
/// `struct input_event`: the time, then the kind, the code and the value.
const EVENT: usize = 24;

#[repr(C)]
struct Mask {
    kind: u32,
    size: u32,
    codes: u64,
}

const fn ioctl(write: bool, number: u64, size: usize) -> u64 {
    ((if write { 1 } else { 2 }) << 30) | ((size as u64) << 16) | ((b'E' as u64) << 8) | number
}

fn devices() -> Vec<File> {
    let Ok(folder) = std::fs::read_dir("/dev/input") else { return Vec::new() };
    folder
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().starts_with("event"))
        .filter_map(|f| {
            let file = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(f.path()).ok()?;
            let mut keys = [0u8; 96];
            let has = |keys: &[u8], code: u16| keys[code as usize / 8] & (1 << (code % 8)) != 0;
            unsafe {
                if libc::ioctl(file.as_raw_fd(), ioctl(false, 0x20 + EV_KEY as u64, keys.len()) as _, keys.as_mut_ptr()) < 0 {
                    return None;
                }
                // Not its moves: a mouse tells a thousand of them a second, and none matters here.
                let kinds = [1u8 << EV_KEY, 0, 0, 0];
                let mask = Mask { kind: 0, size: kinds.len() as u32, codes: kinds.as_ptr() as u64 };
                libc::ioctl(file.as_raw_fd(), ioctl(true, 0x93, size_of::<Mask>()) as _, &mask);
            }
            (has(&keys, KEY_ESC) || has(&keys, BTN_MOUSE)).then_some(file)
        })
        .collect()
}

/// Whether this person may read them, which is up to the group `input`.
pub fn is_seen() -> bool {
    !devices().is_empty()
}

fn deeds(bytes: &[u8]) -> impl Iterator<Item = Deed> + '_ {
    bytes.chunks_exact(EVENT).filter_map(|e| {
        let kind = u16::from_ne_bytes([e[16], e[17]]);
        let code = u16::from_ne_bytes([e[18], e[19]]);
        let value = i32::from_ne_bytes([e[20], e[21], e[22], e[23]]);
        match code {
            _ if kind != EV_KEY || value != 1 => None,
            KEY_ESC => Some(Deed::Escape),
            BTN_MOUSE..=BTN_TASK => Some(Deed::Click),
            _ if code < BTN_MISC => Some(Deed::Key),
            _ => None,
        }
    })
}

#[derive(Clone)]
pub struct Watch {
    current: Arc<AtomicU64>,
    tell: Arc<dyn Fn(Deed) + Send + Sync>,
}

impl Watch {
    pub fn new(tell: impl Fn(Deed) + Send + Sync + 'static) -> Self {
        Self { current: Arc::default(), tell: Arc::new(tell) }
    }

    pub fn stop(&self) {
        self.current.fetch_add(1, Ordering::SeqCst);
    }

    pub fn start(&self) {
        let own = self.current.fetch_add(1, Ordering::SeqCst) + 1;
        let watch = self.clone();
        let _ = std::thread::Builder::new().name("person".into()).spawn(move || {
            let mut files = devices();
            let mut bytes = [0u8; EVENT * 32];
            while watch.current.load(Ordering::SeqCst) == own && !files.is_empty() {
                let mut waiting: Vec<_> = files.iter().map(|f| libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
                if unsafe { libc::poll(waiting.as_mut_ptr(), waiting.len() as _, 100) } <= 0 {
                    continue;
                }
                let mut gone = Vec::new();
                for (i, w) in waiting.iter().enumerate().filter(|(_, w)| w.revents != 0) {
                    match files[i].read(&mut bytes) {
                        Ok(size) if size > 0 => {
                            for deed in deeds(&bytes[..size]) {
                                if watch.current.load(Ordering::SeqCst) == own {
                                    (watch.tell)(deed);
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && w.revents & (libc::POLLERR | libc::POLLHUP) == 0 => {}
                        // It was unplugged.
                        _ => gone.push(i),
                    }
                }
                for i in gone.into_iter().rev() {
                    files.remove(i);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(kind: u16, code: u16, value: i32) -> Vec<u8> {
        let mut e = vec![0u8; 16];
        e.extend(kind.to_ne_bytes());
        e.extend(code.to_ne_bytes());
        e.extend(value.to_ne_bytes());
        e
    }

    #[test]
    fn tells_presses_and_nothing_else() {
        let all = [event(1, 30, 1), event(1, 30, 0), event(1, 1, 1), event(1, 0x110, 1), event(2, 0, 5), event(1, 30, 2), event(1, 0x14a, 1)].concat();
        assert_eq!(deeds(&all).collect::<Vec<_>>(), [Deed::Key, Deed::Escape, Deed::Click]);
    }
}

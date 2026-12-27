//! What each key of this person gives, so that a text comes out right whatever the layout is.
use std::sync::OnceLock;
use xkbcommon_dl::*;

/// What came with xkbcommon 1.0, and `xkbcommon_dl` does not have.
struct More {
    mods_for_level: unsafe extern "C" fn(*mut xkb_keymap, u32, u32, u32, *mut u32, usize) -> usize,
    keysym_of: unsafe extern "C" fn(u32) -> u32,
}

fn more() -> Option<&'static More> {
    static MORE: OnceLock<Option<More>> = OnceLock::new();
    MORE.get_or_init(|| unsafe {
        let library = libloading::Library::new("libxkbcommon.so.0").ok()?;
        let more = More { mods_for_level: *library.get(b"xkb_keymap_key_get_mods_for_level").ok()?, keysym_of: *library.get(b"xkb_utf32_to_keysym").ok()? };
        // It stays for as long as the program.
        std::mem::forget(library);
        Some(more)
    })
    .as_ref()
}

/// X11 counts the keys from there.
const EVDEV: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stroke {
    pub key: u32,
    pub shift: bool,
    pub level3: bool,
}

impl Stroke {
    fn cost(&self) -> u8 {
        self.shift as u8 + self.level3 as u8
    }
}

pub struct Keymap {
    xkb: &'static XkbCommon,
    context: *mut xkb_context,
    map: *mut xkb_keymap,
}

// The map is only read, and always behind the lock of the hand.
unsafe impl Send for Keymap {}

impl Drop for Keymap {
    fn drop(&mut self) {
        unsafe {
            (self.xkb.xkb_keymap_unref)(self.map);
            (self.xkb.xkb_context_unref)(self.context);
        }
    }
}

impl Keymap {
    pub fn parse(text: &str) -> Option<Self> {
        let xkb = xkbcommon_option()?;
        let text = std::ffi::CString::new(text.trim_end_matches('\0')).ok()?;
        unsafe {
            let context = (xkb.xkb_context_new)(xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
            if context.is_null() {
                return None;
            }
            let map = (xkb.xkb_keymap_new_from_string)(
                context,
                text.as_ptr(),
                xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1,
                xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS,
            );
            if map.is_null() {
                (xkb.xkb_context_unref)(context);
                return None;
            }
            Some(Self { xkb, context, map })
        }
    }

    /// The keys as X has them when nobody chose any, as the text a compositor takes.
    pub fn usual() -> Option<String> {
        let xkb = xkbcommon_option()?;
        unsafe {
            let context = (xkb.xkb_context_new)(xkb_context_flags::XKB_CONTEXT_NO_FLAGS);
            if context.is_null() {
                return None;
            }
            let map = (xkb.xkb_keymap_new_from_names)(context, std::ptr::null(), xkb_keymap_compile_flags::XKB_KEYMAP_COMPILE_NO_FLAGS);
            let mut text = None;
            if !map.is_null() {
                let raw = (xkb.xkb_keymap_get_as_string)(map, xkb_keymap_format::XKB_KEYMAP_FORMAT_TEXT_V1);
                if !raw.is_null() {
                    text = Some(std::ffi::CStr::from_ptr(raw).to_string_lossy().into_owned());
                    libc::free(raw.cast_mut().cast());
                }
                (xkb.xkb_keymap_unref)(map);
            }
            (xkb.xkb_context_unref)(context);
            text
        }
    }

    /// How to write a letter in this layout; with `any_layout`, in another one when it is not in this.
    pub fn stroke(&self, letter: char, layout: u32, any_layout: bool) -> Option<Stroke> {
        let symbol = keysym(letter);
        self.find(symbol, layout).or_else(|| {
            let count = unsafe { (self.xkb.xkb_keymap_num_layouts)(self.map) };
            (0..count).filter(|_| any_layout).find_map(|l| self.find(symbol, l))
        })
    }

    /// Whether every layout of the person has all of these, so that it does not matter which one is on.
    pub fn has_everywhere(&self, text: &str) -> bool {
        let count = unsafe { (self.xkb.xkb_keymap_num_layouts)(self.map) };
        count > 0 && text.chars().all(|c| (0..count).all(|l| self.find(keysym(c), l).is_some()))
    }

    fn find(&self, symbol: u32, layout: u32) -> Option<Stroke> {
        let more = more()?;
        let mut best: Option<Stroke> = None;
        unsafe {
            let index = |name: &std::ffi::CStr| {
                let i = (self.xkb.xkb_keymap_mod_get_index)(self.map, name.as_ptr());
                if i == u32::MAX { 0 } else { 1u32 << i }
            };
            let (shift, level3) = (index(c"Shift"), index(c"Mod5"));
            for key in (self.xkb.xkb_keymap_min_keycode)(self.map).max(EVDEV)..=(self.xkb.xkb_keymap_max_keycode)(self.map) {
                let layouts = (self.xkb.xkb_keymap_num_layouts_for_key)(self.map, key);
                if layouts == 0 {
                    continue;
                }
                let own = if layout < layouts { layout } else { 0 };
                for level in 0..(self.xkb.xkb_keymap_num_levels_for_key)(self.map, key, own) {
                    let mut symbols = std::ptr::null();
                    if (self.xkb.xkb_keymap_key_get_syms_by_level)(self.map, key, own, level, &mut symbols) != 1 || *symbols != symbol {
                        continue;
                    }
                    let mut masks = [0u32; 16];
                    let count = (more.mods_for_level)(self.map, key, own, level, masks.as_mut_ptr(), masks.len());
                    for mask in &masks[..count.min(masks.len())] {
                        if mask & !(shift | level3) != 0 {
                            continue;
                        }
                        let found = Stroke { key: key - EVDEV, shift: mask & shift != 0, level3: mask & level3 != 0 };
                        // The one that needs the least held down: the key pad also has numbers, and only with Num Lock.
                        if best.is_none_or(|b| found.cost() < b.cost()) {
                            best = Some(found);
                        }
                    }
                }
                if best.is_some_and(|b| b.cost() == 0) {
                    break;
                }
            }
        }
        best
    }
}

/// The names X gives the letters of the Turkish keyboard; the others are their own number.
pub fn keysym(letter: char) -> u32 {
    match letter {
        'ğ' => 0x2bb,
        'Ğ' => 0x2ab,
        'ı' => 0x2b9,
        'İ' => 0x2a9,
        'ş' => 0x1ba,
        'Ş' => 0x1aa,
        '€' => 0x20ac,
        c => match more() {
            Some(more) => unsafe { (more.keysym_of)(c as u32) },
            None => c as u32,
        },
    }
}

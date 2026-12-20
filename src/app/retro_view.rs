//! The RETROMODE side of the window: the profile's colours and border, the
//! whole-number scale, the CRT look, the cursor that blinks without
//! redrawing the screen, the requests of the built-in commands, and the
//! music (which stops when the screen locks).
use super::App;
use crate::canvas::{Canvas, Rect};
use crate::palette::Palette;
use crate::retro::music::Music;
use crate::retro::profile::{Colors, Profile};
use crate::retro::{control, glyphs, layout, state, Config, Start};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

/// The window was asked to close (SIGTERM: the key toggles RETROMODE off).
pub static TERMINATED: AtomicBool = AtomicBool::new(false);
static WAKE_FD: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_term(_: libc::c_int) {
    TERMINATED.store(true, Ordering::Relaxed);
    let fd = WAKE_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let one: u64 = 1;
        // SAFETY: write(2) is async-signal-safe; the eventfd lives as long
        // as the window.
        unsafe { libc::write(fd, &one as *const u64 as *const libc::c_void, 8) };
    }
}

/// SIGTERM ends the window the normal way (the music stops, the folder is
/// removed) instead of killing it.
fn catch_term(wake: i32) {
    WAKE_FD.store(wake, Ordering::Relaxed);
    // SAFETY: installs a handler that only stores and writes.
    unsafe { libc::signal(libc::SIGTERM, on_term as *const () as libc::sighandler_t) };
}

/// Fits the text area to a window size: the scale, the font, the layout.
pub fn fit(r: &mut Retro, fonts: &mut crate::font::Fonts, w: i32, h: i32) {
    let p = &r.profile;
    if r.auto {
        r.scale = layout::auto_scale(h, 8, p.border_size, p.rows);
    }
    r.scale = r
        .scale
        .clamp(1, layout::max_scale(h, 8, p.border_size, 8).max(1));
    r.layout = layout::layout(w, h, 8, r.scale, p.border_size);
    if let Some(set) = glyphs::set(&p.font).or_else(|| glyphs::set("nirupix8")) {
        fonts.set_bitmap(set, r.scale, r.config.crt);
    }
    r.cursor = None;
}

/// The cell under the cursor, as the last full frame drew it.
pub struct CursorCell {
    pub rect: Rect,
    pub c: char,
    pub fg: u32,
    pub bg: u32,
}

pub struct Retro {
    pub profile: Profile,
    pub config: Config,
    pub colors: Colors,
    pub dir: PathBuf,
    /// The scale in use; `auto` follows the screen height.
    pub scale: i32,
    pub auto: bool,
    pub layout: layout::Layout,
    pub music: Option<Music>,
    pub cursor: Option<CursorCell>,
    /// The cursor blinked; only its cell needs drawing.
    pub blink_due: bool,
    /// The inotify watch on the window's folder.
    pub wd: i32,
    /// The tune that plays, as last shown.
    pub playing: String,
    /// "♪ title  author" in the lower border, until the time.
    pub tune_toast: Option<(String, Instant)>,
    pub lock_atom: u32,
}

impl Retro {
    pub fn new(s: Start) -> Retro {
        let scale = s.config.scale;
        Retro {
            colors: s.colors,
            dir: s.dir,
            auto: scale == 0,
            scale: scale.max(1),
            config: s.config,
            profile: s.profile,
            layout: layout::Layout {
                scale: 1,
                cols: 2,
                rows: 1,
                x: 0,
                y: 0,
            },
            music: None,
            cursor: None,
            blink_due: false,
            wd: -1,
            playing: String::new(),
            tune_toast: None,
            lock_atom: 0,
        }
    }

    /// The terminal palette from the profile and the colours in use.
    pub fn palette(&self) -> Palette {
        let p = &self.profile;
        let text = p.rgb(self.colors.text);
        let bg = p.rgb(self.colors.background);
        let mut ansi = [0u32; 16];
        for (i, n) in p.ansi.iter().enumerate() {
            ansi[i] = p.rgb(*n);
        }
        Palette {
            bg,
            fg: text,
            cursor: text,
            cursor_text: bg,
            // Selected text is shown in reverse, as the machine would.
            sel_bg: text,
            sel_fg: Some(bg),
            ansi,
            url: ansi[4],
        }
    }

    pub fn border(&self) -> u32 {
        self.profile.rgb(self.colors.border)
    }

    /// A colour of a program, made one of the 16 when the profile says so.
    /// One that would vanish on the background becomes the text colour.
    pub fn quantize(&self, rgb: u32, background: bool) -> u32 {
        if !self.profile.quantize {
            return rgb;
        }
        let n = self.profile.nearest(rgb);
        if !background && n == self.colors.background {
            return self.profile.rgb(self.colors.text);
        }
        self.profile.rgb(n)
    }

    /// The colour that reads on the border (black or white).
    fn on_border(&self) -> u32 {
        let b = self.border();
        let lum = ((b >> 16) & 0xff) * 3 + ((b >> 8) & 0xff) * 6 + (b & 0xff);
        if lum > 1300 {
            self.profile.rgb(0)
        } else {
            self.profile.rgb(1)
        }
    }
}

/// Darkens the scan lines in a rectangle: the last row of every pixel row
/// of the scale (`top` is where the text area starts, so the lines meet the
/// letters the same way everywhere). Static: drawn with each frame, no
/// timer.
pub fn scanlines(cv: &mut Canvas, r: Rect, top: i32, scale: i32) {
    if scale < 2 {
        return;
    }
    let r = r.intersect(&Rect::new(0, 0, cv.w, cv.h));
    let dark = (scale / 4).max(1);
    for y in r.y..r.y + r.h {
        if (y - top).rem_euclid(scale) < scale - dark {
            continue;
        }
        let row = (y * cv.w) as usize;
        for p in &mut cv.px[row + r.x as usize..row + (r.x + r.w) as usize] {
            // Three quarters of the light (a third less at scale 2).
            *p = if scale == 2 {
                *p - ((*p >> 3) & 0x1f1f1f)
            } else {
                *p - ((*p >> 2) & 0x3f3f3f)
            };
        }
    }
}

impl App {
    /// The window as RETROMODE: full screen, the bitmap font, the colours.
    pub(super) fn retro_open(&mut self) {
        let Some(r) = self.retro.as_mut() else {
            return;
        };
        r.lock_atom = self.x.atom("_NIRU_LOCK_READY");
        catch_term(self.wake);
        if self.inotify >= 0 {
            use std::os::unix::ffi::OsStrExt;
            if let Ok(c) = std::ffi::CString::new(r.dir.as_os_str().as_bytes()) {
                r.wd = unsafe {
                    libc::inotify_add_watch(
                        self.inotify,
                        c.as_ptr(),
                        libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO,
                    )
                };
            }
        }
        if r.config.music_on_start {
            let mut m = Music::new(r.config.music_folder(), control::playing_file(&r.dir));
            m.on();
            r.music = Some(m);
        }
        self.settings.cursor_blink = true;
        self.fonts.set_ligatures(false);
        self.pal = r.palette();
        if let Ok(mut s) = self.shared_pal.lock() {
            *s = self.pal.clone();
        }
    }

    /// The scale and the text area for the window size.
    pub(super) fn retro_layout(&mut self) {
        let (w, h) = (self.cv.w, self.cv.h);
        if let Some(r) = self.retro.as_mut() {
            fit(r, &mut self.fonts, w, h);
        }
    }

    /// How often the cursor blinks.
    pub(super) fn blink_period(&self) -> Duration {
        Duration::from_millis(
            self.retro
                .as_ref()
                .map_or(530, |r| r.profile.cursor_blink_ms),
        )
    }

    /// Ctrl+Plus, Ctrl+Minus: one step bigger or smaller; Ctrl+0: by the
    /// screen again.
    pub(super) fn retro_scale(&mut self, step: i32) {
        if let Some(r) = self.retro.as_mut() {
            if step == 0 {
                r.auto = true;
            } else {
                r.auto = false;
                r.scale += step;
            }
        }
        self.relayout();
    }

    /// The border around the text area, and the tune that started.
    pub(super) fn retro_border(&mut self) {
        let (w, h) = (self.cv.w, self.cv.h);
        let Some(r) = self.retro.as_ref() else {
            return;
        };
        let l = r.layout;
        let (cw, ch) = (self.fonts.cell_w, self.fonts.cell_h);
        let (iw, ih) = (l.cols as i32 * cw, l.rows as i32 * ch);
        let b = r.border();
        self.cv.fill(Rect::new(0, 0, w, l.y), b);
        self.cv.fill(Rect::new(0, l.y + ih, w, h - l.y - ih), b);
        self.cv.fill(Rect::new(0, l.y, l.x, ih), b);
        self.cv.fill(Rect::new(l.x + iw, l.y, w - l.x - iw, ih), b);
        let toast = r
            .tune_toast
            .as_ref()
            .filter(|t| Instant::now() < t.1)
            .map(|t| t.0.clone());
        if let Some(text) = toast {
            // In the lower border, about half the size of the text.
            let s = ((l.scale + 1) / 2).max(1);
            let room = h - (l.y + ih);
            if room >= 10 * s {
                let colour = r.on_border();
                let set = glyphs::set("nirupix8");
                let y = l.y + ih + (room - 8 * s) / 2;
                let mut x = l.x;
                for c in text.chars() {
                    if x + 8 * s > w {
                        break;
                    }
                    if let Some(g) = set.and_then(|set| set.get(&c).or_else(|| set.get(&'?'))) {
                        let m = glyphs::coverage(g, s, false);
                        self.cv.mask(x, y, 8 * s, 8 * s, &m, colour);
                    }
                    x += 8 * s;
                }
            }
        }
    }

    /// The CRT look over the finished frame.
    pub(super) fn retro_crt(&mut self) {
        let Some(r) = self.retro.as_ref() else {
            return;
        };
        if r.config.crt {
            let (w, h) = (self.cv.w, self.cv.h);
            scanlines(
                &mut self.cv,
                Rect::new(0, 0, w, h),
                r.layout.y,
                r.layout.scale,
            );
        }
    }

    /// The cursor blinked: only its cell is drawn and sent.
    pub(super) fn retro_blink(&mut self) -> crate::x::Res<()> {
        let Some(r) = self.retro.as_mut() else {
            return Ok(());
        };
        r.blink_due = false;
        let Some(cc) = r.cursor.as_ref() else {
            return Ok(());
        };
        let (rect, c, fg, bg) = (cc.rect, cc.c, cc.fg, cc.bg);
        let (top, scale, crt) = (r.layout.y, r.layout.scale, r.config.crt);
        self.cv.fill(rect, bg);
        self.fonts.draw(&mut self.cv, rect.x, rect.y, c, 0, fg, 1);
        if self.blink_on && self.focused {
            self.cv.fill(rect, self.pal.cursor);
            self.fonts
                .draw(&mut self.cv, rect.x, rect.y, c, 0, self.pal.cursor_text, 1);
        }
        if crt {
            scanlines(&mut self.cv, rect, top, scale);
        }
        self.x.present_rect(&self.cv, rect)
    }

    /// What the built-in commands asked for, and the tune that started.
    pub(super) fn retro_requests(&mut self) {
        let Some(r) = self.retro.as_mut() else {
            return;
        };
        let mut recolour = false;
        for req in control::take_requests(&r.dir) {
            match req.as_str() {
                "colors" => recolour = true,
                "music on" | "music next" => {
                    let m = r.music.get_or_insert_with(|| {
                        Music::new(r.config.music_folder(), control::playing_file(&r.dir))
                    });
                    if req == "music next" {
                        m.next();
                    } else if m.playing() {
                        // Says again what plays.
                        r.playing.clear();
                    } else {
                        m.on();
                    }
                }
                "music off" => {
                    if let Some(m) = r.music.as_mut() {
                        m.off();
                    }
                    if r.tune_toast.take().is_some() {
                        self.dirty = true;
                    }
                }
                _ => {}
            }
        }
        let now = std::fs::read_to_string(control::playing_file(&r.dir)).unwrap_or_default();
        if now != r.playing {
            r.playing = now.clone();
            let mut parts = now.trim_end().splitn(2, '\t');
            let title = parts.next().unwrap_or("").trim();
            let author = parts.next().unwrap_or("").trim();
            if !title.is_empty() && r.music.as_ref().is_some_and(Music::playing) {
                let text = if author.is_empty() {
                    format!("\u{266a} {title}")
                } else {
                    format!("\u{266a} {title}  {author}")
                };
                r.tune_toast = Some((text, Instant::now() + Duration::from_secs(6)));
                self.dirty = true;
            }
        }
        if recolour {
            let s = state::State::load(&state::path());
            r.colors = s.colors_for(&r.profile);
            self.pal = r.palette();
            if let Ok(mut sp) = self.shared_pal.lock() {
                *sp = self.pal.clone();
            }
            self.dirty = true;
        }
    }

    /// The root property of the lock changed: a locked screen stops the
    /// music (MUSIC ON starts it again).
    pub(super) fn retro_lock_changed(&mut self) {
        let Some(r) = self.retro.as_ref() else {
            return;
        };
        if r.lock_atom == 0 || !r.music.as_ref().is_some_and(Music::playing) {
            return;
        }
        if self.x.root_window_prop(r.lock_atom).is_some() {
            if let Some(r) = self.retro.as_mut() {
                if let Some(m) = r.music.as_mut() {
                    m.off();
                }
                r.tune_toast = None;
                self.dirty = true;
            }
        }
    }

    /// When the tune toast goes away.
    pub(super) fn retro_deadline(&self) -> Option<Instant> {
        self.retro
            .as_ref()?
            .tune_toast
            .as_ref()
            .map(|t| t.1)
            .filter(|t| *t > Instant::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_lines_darken_the_last_row_of_each_pixel_row() {
        let mut cv = Canvas::new(4, 12);
        cv.fill(Rect::new(0, 0, 4, 12), 0x808080);
        scanlines(&mut cv, Rect::new(0, 0, 4, 12), 2, 4);
        let at = |y: i32| cv.px[(y * 4) as usize];
        // Rows 2..6 are one pixel row of the text; its row 5 is dark.
        assert_eq!(at(2), 0x808080);
        assert_eq!(at(4), 0x808080);
        assert_eq!(at(5), 0x606060);
        assert_eq!(at(1), 0x606060);
        // Scale 1 has no scan lines.
        let mut one = Canvas::new(2, 2);
        one.fill(Rect::new(0, 0, 2, 2), 0xffffff);
        scanlines(&mut one, Rect::new(0, 0, 2, 2), 0, 1);
        assert!(one.px.iter().all(|&p| p == 0xffffff));
    }

    #[test]
    fn the_palette_follows_the_colours_and_keeps_text_readable() {
        let p = crate::retro::profile::parse(crate::retro::profile::BUILTIN[0].1).unwrap();
        let r = Retro::new(Start {
            colors: p.colors,
            profile: p,
            config: Config::default(),
            dir: PathBuf::from("/nonexistent"),
        });
        let pal = r.palette();
        assert_eq!((pal.bg, pal.fg), (0x352879, 0x6c5eb5));
        assert_eq!(r.border(), 0x6c5eb5);
        // A program's blue would vanish on the blue screen: text colour.
        assert_eq!(r.quantize(0x30287a, false), 0x6c5eb5);
        assert_eq!(r.quantize(0x30287a, true), 0x352879);
        assert_eq!(r.quantize(0xc04030, false), 0x9a6759);
    }
}

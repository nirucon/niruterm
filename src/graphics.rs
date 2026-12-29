//! Images through the kitty graphics protocol (`ESC _ G keys ; payload ESC \`),
//! the protocol `icat`, yazi, ranger, timg and chafa use. The PTY stream is
//! scanned for these sequences before the terminal parser sees it; images are
//! decoded on the reader thread and placed at the cursor, anchored to their
//! grid line so they scroll with the text. The same scanner takes out the
//! shell's semantic prompt marks (OSC 133, see marks.rs) and the folder the
//! shell reports (OSC 7); every other escape sequence goes to the terminal
//! parser unchanged.
use crate::canvas::Image;
use crate::image::Fit;
use std::collections::HashMap;

/// Splits a byte stream into terminal text, graphics commands and prompt
/// marks, keeping state across reads (a sequence may arrive in several
/// pieces).
#[derive(Default)]
pub struct Scanner {
    // 0 text, 1 saw ESC, 2 in APC, 3 in APC saw ESC, 4 in an OSC that may be
    // 133 or 7, 5 in OSC 133 or 7, 6 in OSC 133 or 7 saw ESC.
    state: u8,
    apc: Vec<u8>,
    osc: Vec<u8>,
    /// The OSC being kept is a folder (7), not a prompt mark (133).
    cwd: bool,
}

/// The start of a semantic prompt mark: `ESC ] 133 ;`.
const MARK: &[u8] = b"133;";
/// The start of the shell's folder: `ESC ] 7 ;` (`file://host/path`).
const CWD: &[u8] = b"7;";

pub enum Piece<'a> {
    Text(&'a [u8]),
    Owned(Vec<u8>),
    Command(Vec<u8>),
    /// An OSC 133 mark: what follows `133;` (`A`, `B`, `C`, `D;0`).
    Mark(Vec<u8>),
    /// An OSC 7 folder: what follows `7;` (`file://host/path`).
    Cwd(Vec<u8>),
}

impl Scanner {
    /// Feed bytes; text pieces go to `text`, complete `G` commands to `cmd`.
    pub fn feed(&mut self, bytes: &[u8], mut out: impl FnMut(Piece)) {
        let mut start = 0;
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            match self.state {
                0 => {
                    if b == 0x1b {
                        if i > start {
                            out(Piece::Text(&bytes[start..i]));
                        }
                        self.state = 1;
                        start = i + 1;
                    }
                }
                1 => {
                    if b == b'_' {
                        self.state = 2;
                        self.apc.clear();
                        start = i + 1;
                    } else if b == b']' {
                        self.state = 4;
                        self.osc.clear();
                        start = i + 1;
                    } else {
                        // Not an APC: give the ESC back to the parser.
                        out(Piece::Owned(vec![0x1b]));
                        self.state = 0;
                        start = i;
                        continue;
                    }
                }
                2 => {
                    if b == 0x1b {
                        self.state = 3;
                    } else if b == 0x07 {
                        self.finish(&mut out);
                        start = i + 1;
                    } else if self.apc.len() < 64 << 20 {
                        self.apc.push(b);
                    }
                }
                3 => {
                    if b == b'\\' {
                        self.finish(&mut out);
                        start = i + 1;
                    } else {
                        self.apc.push(0x1b);
                        self.apc.push(b);
                        self.state = 2;
                    }
                }
                4 => {
                    self.osc.push(b);
                    if !MARK.starts_with(&self.osc) && !CWD.starts_with(&self.osc) {
                        // Another OSC (title, colours, links): the parser's.
                        let mut v = Vec::with_capacity(self.osc.len() + 1);
                        v.extend_from_slice(b"\x1b]");
                        v.extend_from_slice(&self.osc[..self.osc.len() - 1]);
                        out(Piece::Owned(v));
                        self.state = 0;
                        start = i;
                        continue;
                    }
                    if self.osc == MARK || self.osc == CWD {
                        self.cwd = self.osc == CWD;
                        self.osc.clear();
                        self.state = 5;
                    }
                }
                5 => {
                    if b == 0x07 {
                        self.finish_mark(&mut out);
                        start = i + 1;
                    } else if b == 0x1b {
                        self.state = 6;
                    } else if self.osc.len() < 4096 {
                        self.osc.push(b);
                    }
                }
                _ => {
                    self.finish_mark(&mut out);
                    if b == b'\\' {
                        start = i + 1;
                    } else {
                        // An ESC that starts the next sequence.
                        self.state = 1;
                        start = i;
                        continue;
                    }
                }
            }
            i += 1;
        }
        if self.state == 0 && start < bytes.len() {
            out(Piece::Text(&bytes[start..]));
        }
    }

    fn finish_mark(&mut self, out: &mut impl FnMut(Piece)) {
        self.state = 0;
        let osc = std::mem::take(&mut self.osc);
        out(if self.cwd {
            Piece::Cwd(osc)
        } else {
            Piece::Mark(osc)
        });
    }

    fn finish(&mut self, out: &mut impl FnMut(Piece)) {
        self.state = 0;
        let apc = std::mem::take(&mut self.apc);
        if apc.first() == Some(&b'G') {
            out(Piece::Command(apc[1..].to_vec()));
        }
        // Other APC strings are ignored, as other terminals do.
    }
}

pub fn base64(data: &[u8]) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(data.len() * 3 / 4);
    let mut acc = 0u32;
    let mut n = 0;
    for &c in data {
        let Some(v) = val(c) else { continue };
        acc = (acc << 6) | v;
        n += 1;
        if n == 4 {
            out.extend_from_slice(&[(acc >> 16) as u8, (acc >> 8) as u8, acc as u8]);
            acc = 0;
            n = 0;
        }
    }
    match n {
        2 => out.push((acc >> 4) as u8),
        3 => out.extend_from_slice(&[(acc >> 10) as u8, (acc >> 2) as u8]),
        _ => {}
    }
    out
}

pub fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        s.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    s
}

/// One parsed command: its keys and payload.
#[derive(Debug, Default, Clone)]
pub struct Command {
    pub keys: HashMap<char, String>,
    pub payload: Vec<u8>,
}

impl Command {
    pub fn parse(raw: &[u8]) -> Command {
        let (head, payload) = match raw.iter().position(|b| *b == b';') {
            Some(i) => (&raw[..i], raw[i + 1..].to_vec()),
            None => (raw, Vec::new()),
        };
        let mut keys = HashMap::new();
        for kv in String::from_utf8_lossy(head).split(',') {
            if let Some((k, v)) = kv.split_once('=') {
                if let Some(c) = k.chars().next() {
                    keys.insert(c, v.to_string());
                }
            }
        }
        Command { keys, payload }
    }
    pub fn get(&self, k: char) -> Option<&str> {
        self.keys.get(&k).map(String::as_str)
    }
    pub fn num(&self, k: char) -> u32 {
        self.get(k).and_then(|v| v.parse().ok()).unwrap_or(0)
    }
}

/// An image shown in the grid.
#[derive(Clone)]
pub struct Placement {
    pub image: u32,
    /// Grid line counted from the top of the whole history at placement.
    pub abs_line: i64,
    pub col: usize,
    pub cols: usize,
    pub rows: usize,
    /// The program's placement id (`p=`), 0 when it gave none.
    pub id: u32,
    /// How the picture fills its `cols` x `rows` box.
    pub fit: Fit,
}

#[derive(Default)]
pub struct Store {
    pub images: HashMap<u32, std::sync::Arc<Image>>,
    pub placements: Vec<Placement>,
    /// Images without a transparent pixel (drawn by copying, never blended;
    /// an enlarged one straight onto the window).
    pub opaque: std::collections::HashSet<u32>,
    /// The pixel buffer of a picture just replaced under its id, for the
    /// next one to be decoded into (an animation's frames).
    pub spare: Option<Vec<u8>>,
    /// Chunks of an image still arriving (m=1).
    pending: Option<(Command, Vec<u8>)>,
    next_id: u32,
}

/// What the reader thread must do after a command.
pub enum Action {
    None,
    /// Write this answer to the program (a query reply or an error).
    Reply(String),
    /// Show `image` at the cursor: `cols` x `rows` cells; `move_cursor` says
    /// whether the cursor moves past the picture afterwards.
    Place {
        image: u32,
        /// The placement id (`p=`), 0 for none.
        placement: u32,
        cols: usize,
        rows: usize,
        fit: Fit,
        move_cursor: bool,
        reply: Option<String>,
    },
}

impl Store {
    /// Add a placement. As in kitty, a placement with the id (`p=`) of one
    /// the image already has replaces it: an animation that sends a new
    /// frame under the same image and placement every time keeps exactly one
    /// placement. The same picture placed again at the same cell with the
    /// same size replaces the old one too (it would only be drawn twice).
    pub fn place(&mut self, p: Placement) {
        self.placements.retain(|q| {
            q.image != p.image
                || if p.id != 0 {
                    q.id != p.id
                } else {
                    (q.abs_line, q.col, q.cols, q.rows, q.fit)
                        != (p.abs_line, p.col, p.cols, p.rows, p.fit)
                }
        });
        // Placements far above the history are dropped.
        let oldest = p.abs_line - 20_000;
        self.placements.retain(|q| q.abs_line > oldest);
        self.placements.push(p);
    }

    /// Handle one command. `cell` is the cell size in pixels. (The reader
    /// thread does the steps apart, decoding without a lock.)
    #[cfg(test)]
    pub fn command(&mut self, raw: &[u8], cell: (u32, u32)) -> Action {
        match self.gather(raw) {
            Some(cmd) => {
                let pic = prepare(&cmd, self.spare.take());
                self.apply(cmd, pic, cell)
            }
            None => Action::None,
        }
    }

    /// The first step of a command: chunks are joined (m=1 until m=0).
    /// None while more chunks are to come.
    pub fn gather(&mut self, raw: &[u8]) -> Option<Command> {
        let mut cmd = Command::parse(raw);
        if let Some((first, mut data)) = self.pending.take() {
            data.extend_from_slice(&cmd.payload);
            if cmd.num('m') == 1 {
                self.pending = Some((first, data));
                return None;
            }
            cmd = Command {
                keys: first.keys,
                payload: data,
            };
        } else if cmd.num('m') == 1 {
            let data = std::mem::take(&mut cmd.payload);
            self.pending = Some((cmd, data));
            return None;
        }
        Some(cmd)
    }

    /// The last step: carry out a whole command whose picture (if it
    /// carries one) `prepare` decoded.
    pub fn apply(&mut self, cmd: Command, pic: Option<Decoded>, cell: (u32, u32)) -> Action {
        let action = cmd.get('a').unwrap_or("t").to_string();
        let id = match cmd.num('i') {
            0 => {
                self.next_id += 1;
                0x7000_0000 + self.next_id
            }
            n => n,
        };
        let quiet = cmd.num('q');
        let ok = |id: u32| {
            if quiet >= 1 || cmd.num('i') == 0 {
                None
            } else {
                Some(format!("\x1b_Gi={id};OK\x1b\\"))
            }
        };
        let err = |id: u32, msg: &str| {
            if quiet >= 2 || cmd.num('i') == 0 {
                Action::None
            } else {
                Action::Reply(format!("\x1b_Gi={id};{msg}\x1b\\"))
            }
        };
        match action.as_str() {
            "q" => {
                // A query: can this image be decoded? Answer without storing.
                return match pic.unwrap_or_else(|| decode_full(&cmd)) {
                    Ok(_) => Action::Reply(format!("\x1b_Gi={id};OK\x1b\\")),
                    Err(e) => Action::Reply(format!("\x1b_Gi={id};{e}\x1b\\")),
                };
            }
            "d" => {
                match cmd.get('d').unwrap_or("a") {
                    "i" | "I" => {
                        let target = cmd.num('i');
                        // With p= only that placement goes.
                        let only = cmd.num('p');
                        self.placements
                            .retain(|p| p.image != target || (only != 0 && p.id != only));
                        if cmd.get('d') == Some("I") {
                            self.images.remove(&target);
                        }
                    }
                    "A" => {
                        self.placements.clear();
                        self.images.clear();
                        self.opaque.clear();
                    }
                    _ => self.placements.clear(),
                }
                return Action::None;
            }
            "p" => {
                let Some(img) = self.images.get(&id).cloned() else {
                    return err(id, "ENOENT:no such image");
                };
                let (cols, rows, fit) = size_in_cells(&cmd, &img, cell);
                return Action::Place {
                    image: id,
                    placement: cmd.num('p'),
                    cols,
                    rows,
                    fit,
                    move_cursor: cmd.num('C') == 0,
                    reply: ok(id),
                };
            }
            _ => {}
        }
        // t (transmit) or T (transmit and show).
        match pic.unwrap_or_else(|| decode_full(&cmd)) {
            Ok((img, opaque)) => {
                if opaque {
                    self.opaque.insert(id);
                } else {
                    self.opaque.remove(&id);
                }
                let img = std::sync::Arc::new(img);
                let (cols, rows, fit) = size_in_cells(&cmd, &img, cell);
                if let Some(old) = self.images.insert(id, img) {
                    // Nobody draws the old one any more: its memory is the
                    // next frame's.
                    if let Ok(old) = std::sync::Arc::try_unwrap(old) {
                        self.spare = Some(old.data);
                    }
                }
                // Keep memory bounded: at most 64 images.
                if self.images.len() > 64 {
                    let keep: std::collections::HashSet<u32> =
                        self.placements.iter().map(|p| p.image).collect();
                    let drop: Vec<u32> = self
                        .images
                        .keys()
                        .copied()
                        .filter(|k| !keep.contains(k))
                        .take(self.images.len() - 64)
                        .collect();
                    for k in drop {
                        self.images.remove(&k);
                    }
                }
                if action == "T" {
                    Action::Place {
                        image: id,
                        placement: cmd.num('p'),
                        cols,
                        rows,
                        fit,
                        move_cursor: cmd.num('C') == 0,
                        reply: ok(id),
                    }
                } else {
                    match ok(id) {
                        Some(r) => Action::Reply(r),
                        None => Action::None,
                    }
                }
            }
            Err(e) => err(id, &e),
        }
    }
}

/// The box of cells a picture takes and how it fills it, by the kitty
/// rules: no `c=`/`r=` is the picture's own size; one of them keeps its
/// aspect (scaled up or down); both stretch it to exactly that box.
fn size_in_cells(cmd: &Command, img: &Image, cell: (u32, u32)) -> (usize, usize, Fit) {
    let (cw, ch) = (cell.0.max(1), cell.1.max(1));
    let c = cmd.num('c') as usize;
    let r = cmd.num('r') as usize;
    match (c, r) {
        (0, 0) => (
            (img.w as u32).div_ceil(cw) as usize,
            (img.h as u32).div_ceil(ch) as usize,
            Fit::Native,
        ),
        (c, 0) => {
            let rows =
                (c as f32 * cw as f32 * img.h as f32 / img.w.max(1) as f32 / ch as f32).ceil();
            (c, rows.max(1.0) as usize, Fit::Aspect)
        }
        (0, r) => {
            let cols =
                (r as f32 * ch as f32 * img.w as f32 / img.h.max(1) as f32 / cw as f32).ceil();
            (cols.max(1.0) as usize, r, Fit::Aspect)
        }
        (c, r) => (c, r, Fit::Stretch),
    }
}

/// The picture a whole command carries, decoded (reading its file, PNG
/// decoding): the slow part, done without holding any lock. None for a
/// command without a picture (placing, deleting).
///
/// `spare` is the buffer of a picture this one may replace (see
/// `Store::spare`), reused so that an animation allocates nothing per frame.
pub fn prepare(cmd: &Command, spare: Option<Vec<u8>>) -> Option<Decoded> {
    match cmd.get('a').unwrap_or("t") {
        "t" | "T" | "q" => Some(decode_into(cmd, spare.unwrap_or_default())),
        _ => None,
    }
}

/// A decoded picture and whether it is opaque, or the error to answer.
pub type Decoded = Result<(Image, bool), String>;

fn decode_full(cmd: &Command) -> Decoded {
    decode_into(cmd, Vec::new())
}

fn decode_into(cmd: &Command, out: Vec<u8>) -> Decoded {
    let img = decode(cmd, out)?;
    // Raw RGB has no alpha; the others are looked at once, here.
    let opaque = cmd.num('f') == 24 || img.data.chunks_exact(4).all(|p| p[3] == 255);
    Ok((img, opaque))
}

/// The picture data of a command: PNG (f=100) or raw RGB/RGBA (f=24/32),
/// sent directly (t=d) or as a file (t=f, t=t).
fn decode(cmd: &Command, out: Vec<u8>) -> Result<Image, String> {
    let medium = cmd.get('t').unwrap_or("d");
    let data = base64(&cmd.payload);
    if cmd.get('o') == Some("z") {
        return Err("EINVAL:compressed data is not supported".into());
    }
    if medium != "f" && medium != "t" {
        return decode_data(cmd, &data, out);
    }
    let path = String::from_utf8_lossy(&data).to_string();
    let p = std::path::Path::new(&path);
    if !p.is_absolute() {
        return Err("EINVAL:relative path".into());
    }
    thread_local! {
        /// The file of the last picture: kept, so that reading the next
        /// frame of an animation allocates nothing.
        static FILE: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    FILE.with(|buf| {
        use std::io::Read;
        let mut buf = buf.borrow_mut();
        buf.clear();
        std::fs::File::open(p)
            .and_then(|mut f| f.read_to_end(&mut buf))
            .map_err(|e| format!("EBADF:{e}"))?;
        if medium == "t" && (path.starts_with("/tmp/") || path.contains("tty-graphics-protocol")) {
            let _ = std::fs::remove_file(p);
        }
        let img = decode_data(cmd, &buf, out);
        // A large file once (a photo) is not kept for ever.
        if buf.capacity() > 64 << 20 {
            *buf = Vec::new();
        }
        img
    })
}

/// The picture in `data` (PNG or raw pixels), raw pixels written into `out`.
fn decode_data(cmd: &Command, data: &[u8], mut out: Vec<u8>) -> Result<Image, String> {
    match cmd.num('f') {
        100 => crate::image::decode_png(data).ok_or_else(|| "EBADPNG:cannot decode".to_string()),
        24 | 32 | 0 => {
            let bpp = if cmd.num('f') == 24 { 3 } else { 4 };
            let (w, h) = (cmd.num('s') as usize, cmd.num('v') as usize);
            if w == 0 || h == 0 || data.len() < w * h * bpp {
                return Err("EINVAL:size does not match the data".into());
            }
            out.clear();
            if bpp == 3 {
                // Opaque: nothing to premultiply (a visualiser sends one of
                // these every frame).
                out.resize(w * h * 4, 255);
                for (d, px) in out.chunks_exact_mut(4).zip(data.chunks_exact(3)) {
                    d[..3].copy_from_slice(px);
                }
                return Ok(Image {
                    w: w as i32,
                    h: h as i32,
                    data: out,
                });
            }
            out.reserve(w * h * 4);
            for px in data.chunks(bpp).take(w * h) {
                let a = if bpp == 4 { px[3] } else { 255 } as u32;
                let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
                out.extend_from_slice(&[pm(px[0]), pm(px[1]), pm(px[2]), a as u8]);
            }
            Ok(Image {
                w: w as i32,
                h: h as i32,
                data: out,
            })
        }
        _ => Err("EINVAL:unknown format".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips() {
        for s in [&b""[..], b"a", b"ab", b"abc", b"hello world!"] {
            assert_eq!(base64(base64_encode(s).as_bytes()), s);
        }
    }

    #[test]
    fn apc_split_over_reads_is_found_and_text_kept() {
        let mut sc = Scanner::default();
        let mut text = Vec::new();
        let mut cmds = Vec::new();
        for chunk in [
            &b"ab\x1b_Gf=32,s=1"[..],
            b",v=1;AAAA",
            b"AA==\x1b",
            b"\\cd\x1b[1m",
        ] {
            sc.feed(chunk, |p| match p {
                Piece::Text(t) => text.extend_from_slice(t),
                Piece::Owned(t) => text.extend_from_slice(&t),
                Piece::Command(c) => cmds.push(c),
                Piece::Mark(_) => panic!("no mark here"),
                Piece::Cwd(_) => panic!("no folder here"),
            });
        }
        assert_eq!(text, b"abcd\x1b[1m");
        assert_eq!(cmds.len(), 1);
        let c = Command::parse(&cmds[0]);
        assert_eq!(c.num('s'), 1);
        assert_eq!(base64(&c.payload), vec![0, 0, 0, 0]);
    }

    #[test]
    fn prompt_marks_are_taken_out_and_other_oscs_kept() {
        let mut sc = Scanner::default();
        let mut text = Vec::new();
        let mut marks = Vec::new();
        for chunk in [
            &b"a\x1b]133;A\x07b\x1b]0;title\x07c\x1b]1"[..],
            b"33;D;1",
            b"\x1b\\d\x1b]13x\x1b]133;C\x1b[0m\x1b]8;;http://x\x07e",
        ] {
            sc.feed(chunk, |p| match p {
                Piece::Text(t) => text.extend_from_slice(t),
                Piece::Owned(t) => text.extend_from_slice(&t),
                Piece::Command(_) => panic!("no graphics here"),
                Piece::Mark(m) => marks.push(m),
                Piece::Cwd(_) => panic!("no folder here"),
            });
        }
        assert_eq!(
            text,
            b"ab\x1b]0;title\x07cd\x1b]13x\x1b[0m\x1b]8;;http://x\x07e"
        );
        assert_eq!(marks, vec![b"A".to_vec(), b"D;1".to_vec(), b"C".to_vec()]);
    }

    #[test]
    fn the_folder_report_is_taken_out_even_split_over_reads() {
        let mut sc = Scanner::default();
        let mut text = Vec::new();
        let mut dirs = Vec::new();
        for chunk in [
            &b"a\x1b]7;file://h/tm"[..],
            b"p/x%20y\x1b\\b\x1b]777;n\x07c",
        ] {
            sc.feed(chunk, |p| match p {
                Piece::Text(t) => text.extend_from_slice(t),
                Piece::Owned(t) => text.extend_from_slice(&t),
                Piece::Cwd(d) => dirs.push(d),
                _ => panic!("no graphics or marks here"),
            });
        }
        assert_eq!(dirs, vec![b"file://h/tmp/x%20y".to_vec()]);
        assert_eq!(text, b"ab\x1b]777;n\x07c");
    }

    #[test]
    fn a_raw_rgba_image_is_placed_with_its_cell_size() {
        let mut st = Store::default();
        let payload = base64_encode(&[255u8; 4 * 20 * 40]);
        let raw = format!("a=T,f=32,s=20,v=40,i=5;{payload}");
        match st.command(raw.as_bytes(), (10, 20)) {
            Action::Place {
                image,
                cols,
                rows,
                reply,
                ..
            } => {
                assert_eq!((image, cols, rows), (5, 2, 2));
                assert!(reply.unwrap().contains("i=5;OK"));
            }
            _ => panic!("not placed"),
        }
    }

    #[test]
    fn chunks_are_joined() {
        let mut st = Store::default();
        let data = base64_encode(&[9u8; 4 * 2 * 2]);
        let (a, b) = data.split_at(8);
        assert!(matches!(
            st.command(format!("a=t,f=32,s=2,v=2,i=3,m=1;{a}").as_bytes(), (8, 16)),
            Action::None
        ));
        assert!(matches!(
            st.command(format!("m=0;{b}").as_bytes(), (8, 16)),
            Action::Reply(_)
        ));
        assert!(st.images.contains_key(&3));
    }

    fn placed(st: &mut Store, raw: &str) -> (usize, usize, Fit, u32) {
        match st.command(raw.as_bytes(), (10, 20)) {
            Action::Place {
                cols,
                rows,
                fit,
                placement,
                ..
            } => (cols, rows, fit, placement),
            _ => panic!("not placed: {raw}"),
        }
    }

    #[test]
    fn the_box_and_fit_follow_the_c_and_r_keys() {
        let mut st = Store::default();
        let px = base64_encode(&[255u8; 3 * 40 * 20]);
        // Neither: its own size (40 x 20 pixels in 10 x 20 cells).
        let (c, r, f, _) = placed(&mut st, &format!("a=T,f=24,s=40,v=20,i=1;{px}"));
        assert_eq!((c, r, f), (4, 1, Fit::Native));
        // Columns only: the aspect decides the rows, scaled up.
        let (c, r, f, _) = placed(&mut st, &format!("a=T,f=24,s=40,v=20,i=1,c=20;{px}"));
        assert_eq!((c, r, f), (20, 5, Fit::Aspect));
        // Rows only.
        let (c, r, f, _) = placed(&mut st, &format!("a=T,f=24,s=40,v=20,i=1,r=2;{px}"));
        assert_eq!((c, r, f), (8, 2, Fit::Aspect));
        // Both: exactly that box, stretched (as NIRUAUVI fills a window).
        let (c, r, f, p) = placed(
            &mut st,
            &format!("a=T,f=24,s=40,v=20,i=1,p=1,c=300,r=70;{px}"),
        );
        assert_eq!((c, r, f, p), (300, 70, Fit::Stretch, 1));
        // A placement of a stored image (a=p) follows the same rules.
        let (c, r, f, _) = placed(&mut st, "a=p,i=1,c=3,r=9");
        assert_eq!((c, r, f), (3, 9, Fit::Stretch));
    }

    fn at(image: u32, id: u32, line: i64) -> Placement {
        Placement {
            image,
            abs_line: line,
            col: 0,
            cols: 10,
            rows: 5,
            id,
            fit: Fit::Stretch,
        }
    }

    #[test]
    fn a_frame_under_the_same_placement_id_replaces_the_last_one() {
        let mut st = Store::default();
        for _ in 0..500 {
            st.place(at(7, 1, 0));
        }
        assert_eq!(st.placements.len(), 1);
        // Another placement id, or another image, is a placement of its own.
        st.place(at(7, 2, 0));
        st.place(at(8, 1, 0));
        assert_eq!(st.placements.len(), 3);
        // Without an id: the same picture again at the same place replaces
        // it, elsewhere it is shown twice (icat of one file twice).
        st.place(at(9, 0, 3));
        st.place(at(9, 0, 3));
        st.place(at(9, 0, 9));
        assert_eq!(st.placements.iter().filter(|p| p.image == 9).count(), 2);
    }

    #[test]
    fn deleting_with_a_placement_id_keeps_the_others() {
        let mut st = Store::default();
        st.place(at(7, 1, 0));
        st.place(at(7, 2, 0));
        st.command(b"a=d,d=i,i=7,p=1", (10, 20));
        assert_eq!(st.placements.len(), 1);
        assert_eq!(st.placements[0].id, 2);
        st.command(b"a=d,d=i,i=7", (10, 20));
        assert!(st.placements.is_empty());
    }

    #[test]
    fn a_replaced_frame_lends_its_memory_to_the_next() {
        let mut st = Store::default();
        let frame = |n: u8| format!("a=t,f=24,s=2,v=2,i=7,q=2;{}", base64_encode(&[n; 12]));
        st.command(frame(1).as_bytes(), (10, 20));
        assert!(st.spare.is_none());
        let first = st.images[&7].data.as_ptr();
        st.command(frame(2).as_bytes(), (10, 20));
        // The first frame's buffer is now spare, and the next frame uses it.
        assert_eq!(st.spare.as_ref().map(|v| v.as_ptr()), Some(first));
        st.command(frame(3).as_bytes(), (10, 20));
        assert_eq!(st.images[&7].data.as_ptr(), first);
        assert_eq!(st.images[&7].data, [3, 3, 3, 255].repeat(4));
        assert!(st.opaque.contains(&7));
    }
}

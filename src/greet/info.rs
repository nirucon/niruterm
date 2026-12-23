//! What the greeting says about the machine. Everything is read from /proc,
//! /sys and a few small files: no network, no programs started, so a login
//! banner takes a few milliseconds. Checks that need root or take long
//! (failed services) are made by `nirugreet refresh`, run by a timer, and
//! read here from its state file.
use std::path::{Path, PathBuf};

/// What kind of machine this is: the default tagline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Workstation,
    Laptop,
    Server,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Workstation => "workstation",
            Kind::Laptop => "laptop",
            Kind::Server => "server",
        }
    }
    pub fn parse(s: &str) -> Option<Kind> {
        match s.trim().to_ascii_lowercase().as_str() {
            "workstation" | "desktop" => Some(Kind::Workstation),
            "laptop" | "notebook" => Some(Kind::Laptop),
            "server" => Some(Kind::Server),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    pub mount: String,
    pub used: u64,
    pub size: u64,
}

impl Disk {
    pub fn percent(&self) -> u64 {
        (self.used * 100 + self.size / 2)
            .checked_div(self.size)
            .unwrap_or(0)
    }
    pub fn free(&self) -> u64 {
        self.size.saturating_sub(self.used)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    pub percent: u32,
    pub status: String,
    /// Full charge now against the design capacity, in percent.
    pub health: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Warn,
    Bad,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    pub level: Level,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct Info {
    pub host: String,
    pub os: String,
    pub os_short: String,
    pub kernel: String,
    pub uptime: u64,
    pub load: [f32; 3],
    pub cores: usize,
    pub temp: Option<f32>,
    pub fan: Option<u32>,
    pub mem_total: u64,
    pub mem_used: u64,
    pub disks: Vec<Disk>,
    pub lan: Option<String>,
    pub tailscale: Option<String>,
    pub battery: Option<Battery>,
    pub nirux: Option<String>,
    pub nirux_latest: Option<String>,
    pub kind: Option<Kind>,
    pub warnings: Vec<Warning>,
}

/// The state file `nirugreet refresh` writes (root only can see every
/// service, and listing them is the slow part).
pub const STATE_FILE: &str = "/run/nirux/greet-state";
/// Health lines anything may leave for the banner, one warning per line.
pub const HEALTH_FILES: [&str; 2] = ["/run/nirux/health", "/run/nifelheim/health"];

fn read(p: impl AsRef<Path>) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

fn read_trim(p: impl AsRef<Path>) -> Option<String> {
    read(p)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn read_num(p: impl AsRef<Path>) -> Option<u64> {
    read_trim(p)?.parse().ok()
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home().join(fallback))
}

pub fn hostname() -> String {
    read_trim("/proc/sys/kernel/hostname")
        .or_else(|| read_trim("/etc/hostname"))
        .unwrap_or_else(|| "nirux".into())
}

/// Everything, read now.
pub fn gather() -> Info {
    let mut i = Info {
        host: hostname(),
        ..Default::default()
    };
    let osr = read("/etc/os-release")
        .or_else(|| read("/usr/lib/os-release"))
        .unwrap_or_default();
    (i.os, i.os_short) = os_names(&osr);
    i.kernel = read_trim("/proc/sys/kernel/osrelease").unwrap_or_default();
    i.uptime = read("/proc/uptime")
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;
    i.load = read("/proc/loadavg")
        .map(|s| loadavg(&s))
        .unwrap_or_default();
    i.cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let (total, used) = read("/proc/meminfo")
        .map(|s| memory(&s))
        .unwrap_or_default();
    i.mem_total = total;
    i.mem_used = used;
    (i.temp, i.fan) = sensors(Path::new("/sys/class/hwmon"));
    if i.temp.is_none() {
        i.temp = thermal_zone(Path::new("/sys/class/thermal"));
    }
    i.disks = read("/proc/self/mounts")
        .map(|m| disks(&mount_points(&m)))
        .unwrap_or_default();
    (i.lan, i.tailscale) = addresses();
    i.battery = battery(Path::new("/sys/class/power_supply"));
    i.nirux = nirux_version();
    i.nirux_latest = read(xdg("XDG_CACHE_HOME", ".cache").join("nirux/latest-release"))
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
        .filter(|v| valid_version(v));
    i
}

/// PRETTY_NAME (long) and NAME VERSION_ID (short) from os-release.
pub fn os_names(osr: &str) -> (String, String) {
    let get = |key: &str| {
        osr.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .map(|v| v.trim().trim_matches('"').to_string())
            .filter(|v| !v.is_empty())
    };
    let name = get("NAME").unwrap_or_else(|| "Linux".into());
    let pretty = get("PRETTY_NAME").unwrap_or_else(|| name.clone());
    // "Debian GNU/Linux" -> "Debian"; Void has no VERSION_ID.
    let first = name.split(['/', ' ']).next().unwrap_or(&name).to_string();
    let short = match get("VERSION_ID") {
        Some(v) => format!("{first} {v}"),
        None => first,
    };
    (pretty, short)
}

pub fn loadavg(s: &str) -> [f32; 3] {
    let mut it = s.split_whitespace().map(|v| v.parse().unwrap_or(0.0));
    [
        it.next().unwrap_or(0.0),
        it.next().unwrap_or(0.0),
        it.next().unwrap_or(0.0),
    ]
}

/// (total, used) in bytes; used is total minus what is available.
pub fn memory(s: &str) -> (u64, u64) {
    let kb = |key: &str| -> Option<u64> {
        s.lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    };
    let total = kb("MemTotal:").unwrap_or(0);
    let avail = kb("MemAvailable:")
        .or_else(|| kb("MemFree:"))
        .unwrap_or(total);
    (total * 1024, total.saturating_sub(avail) * 1024)
}

/// CPU temperature and a fan speed from hwmon. Only the CPU sensors and fan
/// controllers are read: a disk's sensor (drivetemp) would wake the disk,
/// and ACPI's (acpitz) can take seconds, so it is read only when nothing
/// else knows the temperature.
pub fn sensors(root: &Path) -> (Option<f32>, Option<u32>) {
    let Ok(list) = std::fs::read_dir(root) else {
        return (None, None);
    };
    let mut devs: Vec<(u8, PathBuf)> = Vec::new();
    for e in list.flatten() {
        // Older drivers (applesmc on a Mac mini) keep the name and the
        // readings in device/ instead of the hwmon folder itself.
        let (name, d) = match read_trim(e.path().join("name")) {
            Some(n) => (n, e.path()),
            None => {
                let dev = e.path().join("device");
                (read_trim(dev.join("name")).unwrap_or_default(), dev)
            }
        };
        let rank = match name.as_str() {
            "coretemp" | "k10temp" | "zenpower" | "cpu_thermal" | "soc_thermal" => 0,
            "applesmc" | "thinkpad" | "dell_smm" | "asus" | "hp" => 1,
            n if n.starts_with("nct") || n.starts_with("it87") => 1,
            "acpitz" => 9,
            _ => continue,
        };
        devs.push((rank, d));
    }
    devs.sort();
    let mut temp: Option<f32> = None;
    for (rank, d) in &devs {
        if temp.is_some() {
            break;
        }
        if *rank == 9 && devs.iter().any(|(r, _)| *r < 9) {
            break;
        }
        // The package temperature first (Package id 0, Tctl/Tdie), else the
        // first input.
        for k in 1..=16 {
            let Some(v) = read_num(d.join(format!("temp{k}_input"))) else {
                if k > 2 {
                    break;
                }
                continue;
            };
            let label = read_trim(d.join(format!("temp{k}_label"))).unwrap_or_default();
            let c = v as f32 / 1000.0;
            if !(1.0..=150.0).contains(&c) {
                continue;
            }
            if label.starts_with("Package") || label == "Tctl" || label == "Tdie" {
                temp = Some(c);
                break;
            }
            if temp.is_none() && (*rank != 1 || label.contains("CPU") || label.starts_with("TC")) {
                temp = Some(c);
            }
        }
    }
    let mut fan = None;
    'devs: for (_, d) in devs.iter().filter(|(r, _)| *r == 1) {
        for k in 1..=8 {
            match read_num(d.join(format!("fan{k}_input"))) {
                Some(rpm) if rpm > 0 => {
                    fan = Some(rpm as u32);
                    break 'devs;
                }
                Some(_) => {}
                None => break,
            }
        }
    }
    (temp, fan)
}

/// The package or ACPI thermal zone, when hwmon had no CPU sensor.
fn thermal_zone(root: &Path) -> Option<f32> {
    let mut found = None;
    for e in std::fs::read_dir(root).ok()?.flatten() {
        let p = e.path();
        let t = read_trim(p.join("type")).unwrap_or_default();
        if t == "x86_pkg_temp" || t.contains("cpu") {
            if let Some(v) = read_num(p.join("temp")) {
                let c = v as f32 / 1000.0;
                if t == "x86_pkg_temp" {
                    return Some(c);
                }
                found = found.or(Some(c));
            }
        }
    }
    found
}

/// The mount points worth showing: `/` and other local file systems on a
/// disk (/home, /srv, /var when separate). Not /boot, not removable or
/// network ones (an automount would mount when looked at), and each device
/// once (btrfs subvolumes of the same disk share its space).
pub fn mount_points(mounts: &str) -> Vec<String> {
    const LOCAL: [&str; 7] = ["ext4", "ext3", "ext2", "btrfs", "xfs", "f2fs", "bcachefs"];
    let mut seen_dev: Vec<String> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    let mut rows: Vec<(String, String)> = Vec::new();
    for l in mounts.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 3 {
            continue;
        }
        let (dev, mnt, fs) = (f[0], unescape(f[1]), f[2]);
        let zfs = fs == "zfs" && !dev.contains('@');
        if !(LOCAL.contains(&fs) && dev.starts_with("/dev/") || zfs) {
            continue;
        }
        rows.push((dev.to_string(), mnt));
    }
    // `/` first, then the rest in mount order.
    rows.sort_by_key(|(_, m)| m != "/");
    for (dev, mnt) in rows {
        let skip_prefix = [
            "/boot", "/efi", "/media", "/mnt", "/run", "/snap", "/tmp", "/proc", "/sys", "/dev",
        ];
        if mnt != "/"
            && skip_prefix
                .iter()
                .any(|p| mnt == *p || mnt.starts_with(&format!("{p}/")))
        {
            continue;
        }
        if mnt.contains("/.snapshots")
            || mnt.starts_with("/var/lib/docker")
            || mnt.starts_with("/var/lib/containers")
        {
            continue;
        }
        // A whole-device file system shows once: the first (shallowest) mount.
        let key = dev.split('[').next().unwrap_or(&dev).to_string();
        if seen_dev.contains(&key) {
            continue;
        }
        seen_dev.push(key);
        out.push(mnt);
        if out.len() >= 4 {
            break;
        }
    }
    out
}

/// Octal escapes of /proc/mounts (`\040` is a space).
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..(i + 4).min(s.len())], 8) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Used and total bytes of each mount point (statvfs, no disk is woken:
/// the counts are in memory).
pub fn disks(points: &[String]) -> Vec<Disk> {
    points
        .iter()
        .filter_map(|m| {
            let c = std::ffi::CString::new(m.as_bytes()).ok()?;
            let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
            if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
                return None;
            }
            let bs = s.f_frsize as u64;
            let size = s.f_blocks as u64 * bs;
            // Used as df counts it: blocks minus the free ones; the size
            // users can fill is used plus what is available to them.
            let used = (s.f_blocks as u64 - s.f_bfree as u64) * bs;
            let size_user = used + s.f_bavail as u64 * bs;
            (size > 0).then(|| Disk {
                mount: m.clone(),
                used,
                size: size_user,
            })
        })
        .collect()
}

/// The first LAN IPv4 address and the Tailscale one, from the interface
/// list (getifaddrs: no packets are sent).
fn addresses() -> (Option<String>, Option<String>) {
    let mut lan: Option<(u8, String)> = None;
    let mut ts = None;
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return (None, None);
        }
        let mut p = head;
        while !p.is_null() {
            let a = &*p;
            p = a.ifa_next;
            if a.ifa_addr.is_null() || (*a.ifa_addr).sa_family as i32 != libc::AF_INET {
                continue;
            }
            let name = std::ffi::CStr::from_ptr(a.ifa_name)
                .to_string_lossy()
                .into_owned();
            let sin = &*(a.ifa_addr as *const libc::sockaddr_in);
            let ip = std::net::Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr));
            if ip.is_loopback() || ip.is_link_local() {
                continue;
            }
            if name.starts_with("tailscale") {
                ts.get_or_insert(ip.to_string());
                continue;
            }
            let rank = interface_rank(&name);
            if rank == u8::MAX {
                continue;
            }
            if lan.as_ref().is_none_or(|(r, _)| rank < *r) {
                lan = Some((rank, ip.to_string()));
            }
        }
        libc::freeifaddrs(head);
    }
    (lan.map(|(_, a)| a), ts)
}

/// Wired first, then wireless, then anything else; never bridges and
/// virtual links of containers and VMs.
pub fn interface_rank(name: &str) -> u8 {
    const VIRTUAL: [&str; 9] = [
        "docker", "br-", "veth", "virbr", "vnet", "lxc", "podman", "macvtap", "zt",
    ];
    if VIRTUAL.iter().any(|v| name.starts_with(v)) || name == "lo" {
        return u8::MAX;
    }
    if name.starts_with("en") || name.starts_with("eth") {
        0
    } else if name.starts_with("wl") {
        1
    } else {
        2
    }
}

/// The laptop battery: charge, status and health. Batteries of a mouse or
/// a headset (scope Device) do not count.
pub fn battery(root: &Path) -> Option<Battery> {
    let mut list: Vec<PathBuf> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    list.sort();
    for p in list {
        if read_trim(p.join("type")).as_deref() != Some("Battery") {
            continue;
        }
        if read_trim(p.join("scope")).as_deref() == Some("Device") {
            continue;
        }
        let percent = read_num(p.join("capacity")).unwrap_or(0) as u32;
        let status = read_trim(p.join("status"))
            .unwrap_or_default()
            .to_lowercase();
        let pair = |a: &str, b: &str| Some((read_num(p.join(a))?, read_num(p.join(b))?));
        let health = pair("energy_full", "energy_full_design")
            .or_else(|| pair("charge_full", "charge_full_design"))
            .filter(|(_, d)| *d > 0)
            .map(|(f, d)| ((f * 100 + d / 2) / d).min(100) as u32);
        return Some(Battery {
            percent,
            status,
            health,
        });
    }
    None
}

/// The NIRUX version of this user's installation: the generation `current`
/// points at (`0.15.65-5eXBTQ`).
fn nirux_version() -> Option<String> {
    let prefix = std::env::var_os("NIRUX_PREFIX")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".local"));
    let link = std::fs::read_link(prefix.join("share/nirux/current")).ok()?;
    let name = link.file_name()?.to_string_lossy().into_owned();
    let v = name.split('-').next()?.to_string();
    valid_version(&v).then_some(v)
}

pub fn valid_version(v: &str) -> bool {
    !v.is_empty()
        && v.split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// a < b for dotted versions.
pub fn older(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> { s.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    parse(a) < parse(b)
}

// ── Machine type ────────────────────────────────────────────────────────

/// Laptop when there is a system battery or the firmware says portable;
/// server when the firmware says so or nothing graphical starts here; else
/// a workstation.
pub fn detect_kind() -> Kind {
    let chassis = read_num("/sys/class/dmi/id/chassis_type");
    let has_battery = battery(Path::new("/sys/class/power_supply")).is_some();
    let graphical = graphical(Path::new("/"));
    kind_from(chassis, has_battery, graphical)
}

pub fn kind_from(chassis: Option<u64>, has_battery: bool, graphical: bool) -> Kind {
    // SMBIOS chassis types: 8 portable, 9 laptop, 10 notebook, 11 hand
    // held, 14 sub notebook, 30 tablet, 31 convertible, 32 detachable;
    // 17 main server chassis, 23 rack mount, 25 multi-system, 28 blade.
    let laptop = matches!(chassis, Some(8 | 9 | 10 | 11 | 14 | 30 | 31 | 32));
    let server = matches!(chassis, Some(17 | 23 | 25 | 28 | 29));
    if has_battery || laptop {
        Kind::Laptop
    } else if server || !graphical {
        Kind::Server
    } else {
        Kind::Workstation
    }
}

/// A display manager is set up (systemd's display-manager.service or a
/// runit service of a known one), or an X server is running.
pub fn graphical(root: &Path) -> bool {
    if root
        .join("etc/systemd/system/display-manager.service")
        .exists()
    {
        return true;
    }
    const DMS: [&str; 8] = [
        "lightdm",
        "sddm",
        "gdm",
        "greetd",
        "nirulogin",
        "lxdm",
        "ly",
        "xdm",
    ];
    if DMS
        .iter()
        .any(|d| root.join("var/service").join(d).exists())
    {
        return true;
    }
    std::fs::read_dir(root.join("tmp/.X11-unix"))
        .map(|mut d| d.next().is_some())
        .unwrap_or(false)
}

// ── Warnings ────────────────────────────────────────────────────────────

/// The warnings: failed services (from the refresh state), a pending
/// reboot, nearly full disks, a worn battery and the health files.
pub fn warnings(i: &Info, now: u64) -> Vec<Warning> {
    let mut w = Vec::new();
    let warn = |t: String| Warning {
        level: Level::Warn,
        text: t,
    };
    if let Some(s) = read(STATE_FILE) {
        w.extend(state_warnings(&s, now));
    }
    if let Some(t) = reboot_needed(&i.kernel) {
        w.push(warn(t));
    }
    for d in &i.disks {
        if let Some(x) = disk_warning(d) {
            w.push(x);
        }
    }
    if let Some(b) = &i.battery {
        if let Some(h) = b.health.filter(|h| *h < 70) {
            w.push(warn(format!("battery health {h}% (worn)")));
        }
    }
    if let (Some(have), Some(latest)) = (&i.nirux, &i.nirux_latest) {
        if older(have, latest) {
            w.push(warn(format!("NIRUX {latest} is out (nirux update)")));
        }
    }
    for f in HEALTH_FILES {
        if let Some(s) = read(f) {
            for l in s.lines().map(str::trim).filter(|l| !l.is_empty()).take(5) {
                let (level, text) =
                    match l.strip_prefix("bad:").or_else(|| l.strip_prefix("error:")) {
                        Some(t) => (Level::Bad, t.trim()),
                        None => (Level::Warn, l.strip_prefix("warn:").unwrap_or(l).trim()),
                    };
                w.push(Warning {
                    level,
                    text: super::clean(text, 120),
                });
            }
        }
    }
    w
}

/// The lines of the refresh state: `time=EPOCH`, `failed=N`,
/// `failed_names=a b c`, `updates=N`. Older than a day is ignored.
pub fn state_warnings(s: &str, now: u64) -> Vec<Warning> {
    let get = |k: &str| {
        s.lines()
            .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
            .map(str::trim)
    };
    let time: u64 = get("time").and_then(|v| v.parse().ok()).unwrap_or(0);
    if now.saturating_sub(time) > 86_400 {
        return Vec::new();
    }
    let mut w = Vec::new();
    let failed: u64 = get("failed").and_then(|v| v.parse().ok()).unwrap_or(0);
    if failed > 0 {
        let names = get("failed_names").unwrap_or("");
        let shown: Vec<&str> = names.split_whitespace().take(3).collect();
        let more = if failed as usize > shown.len() {
            " ..."
        } else {
            ""
        };
        let what = if failed == 1 { "service" } else { "services" };
        w.push(Warning {
            level: Level::Bad,
            text: super::clean(
                &format!("{failed} failed {what}: {}{more}", shown.join(" ")),
                120,
            ),
        });
    }
    let updates: u64 = get("updates").and_then(|v| v.parse().ok()).unwrap_or(0);
    if updates > 0 {
        w.push(Warning {
            level: Level::Warn,
            text: format!("{updates} package updates waiting"),
        });
    }
    w
}

/// A reboot is due: Debian's flag file, or the running kernel's modules are
/// gone (Arch removes them on upgrade), or a newer kernel of the same series
/// is installed (Void and Debian keep the old one).
pub fn reboot_needed(running: &str) -> Option<String> {
    if Path::new("/run/reboot-required").exists() || Path::new("/var/run/reboot-required").exists()
    {
        return Some("reboot required (when it suits you)".into());
    }
    if running.is_empty() {
        return None;
    }
    let mods = Path::new("/usr/lib/modules");
    let mods = if mods.is_dir() {
        mods
    } else {
        Path::new("/lib/modules")
    };
    let installed: Vec<String> = std::fs::read_dir(mods)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    newer_kernel(running, &installed)
}

pub fn newer_kernel(running: &str, installed: &[String]) -> Option<String> {
    if installed.is_empty() {
        return None;
    }
    if !installed.iter().any(|k| k == running) {
        return Some("kernel updated: reboot to use it".into());
    }
    let (series, flavour) = kernel_series(running);
    let run_num = kernel_numbers(running);
    for k in installed {
        let (s, f) = kernel_series(k);
        if s == series && f == flavour && kernel_numbers(k) > run_num {
            return Some(format!("kernel {k} installed: reboot to use it"));
        }
    }
    None
}

/// "6.12" and the flavour after the numbers ("amd64", "_1", "arch1-1").
fn kernel_series(k: &str) -> (String, String) {
    let mut parts = k.splitn(3, '.');
    let major = parts.next().unwrap_or("");
    let minor = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    let flavour: String = rest
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .split(['-', '_'])
        .filter(|s| !s.is_empty() && !s.bytes().all(|b| b.is_ascii_digit()))
        .collect::<Vec<_>>()
        .join("-");
    (format!("{major}.{minor}"), flavour)
}

fn kernel_numbers(k: &str) -> Vec<u64> {
    k.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap_or(0))
        .collect()
}

pub fn disk_warning(d: &Disk) -> Option<Warning> {
    let p = d.percent();
    let free_gib = d.free() as f64 / 1_073_741_824.0;
    if p >= 97 {
        Some(Warning {
            level: Level::Bad,
            text: format!("{} is full ({p}%, {})", d.mount, human(d.free())),
        })
    } else if p >= 90 || (free_gib < 2.0 && d.size > 8 * 1_073_741_824) {
        Some(Warning {
            level: Level::Warn,
            text: format!("{} nearly full ({p}%, {} free)", d.mount, human(d.free())),
        })
    } else {
        None
    }
}

/// Bytes as "245G", "3.1G", "512M".
pub fn human(b: u64) -> String {
    let g = b as f64 / 1_073_741_824.0;
    if g >= 1000.0 {
        format!("{:.1}T", g / 1024.0)
    } else if g >= 10.0 {
        format!("{g:.0}G")
    } else if g >= 1.0 {
        format!("{g:.1}G")
    } else {
        format!("{:.0}M", b as f64 / 1_048_576.0)
    }
}

/// Seconds as "3d 8h", "5h 12m", "42m".
pub fn uptime(s: u64) -> String {
    let (d, h, m) = (s / 86_400, s / 3600 % 24, s / 60 % 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

// ── The refresh (root, by a timer) ─────────────────────────────────────

/// The state file's content: failed services from systemd or runit.
pub fn refresh_state(now: u64) -> String {
    let failed = if Path::new("/run/systemd/system").is_dir() {
        systemd_failed()
    } else {
        runit_failed(Path::new("/var/service"))
    };
    let mut s = format!("time={now}\n");
    if let Some(names) = failed {
        s.push_str(&format!(
            "failed={}\nfailed_names={}\n",
            names.len(),
            names.join(" ")
        ));
    }
    s
}

fn systemd_failed() -> Option<Vec<String>> {
    let out = std::process::Command::new("systemctl")
        .args([
            "list-units",
            "--state=failed",
            "--no-legend",
            "--plain",
            "--no-pager",
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| {
                l.split_whitespace()
                    .next()
                    .map(|n| n.trim_start_matches('●').to_string())
            })
            .filter(|n| !n.is_empty())
            .collect(),
    )
}

/// runit services that should run (no `down` file) but are down.
pub fn runit_failed(dir: &Path) -> Option<Vec<String>> {
    let mut names = Vec::new();
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    list.sort();
    for p in list {
        if p.join("down").exists() {
            continue;
        }
        if read_trim(p.join("supervise/stat")).as_deref() == Some("down") {
            names.push(p.file_name()?.to_string_lossy().into_owned());
        }
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_release_names() {
        let deb = "PRETTY_NAME=\"Debian GNU/Linux 13 (trixie)\"\nNAME=\"Debian GNU/Linux\"\nVERSION_ID=\"13\"\n";
        assert_eq!(
            os_names(deb),
            ("Debian GNU/Linux 13 (trixie)".into(), "Debian 13".into())
        );
        let void = "NAME=\"Void\"\nID=\"void\"\nPRETTY_NAME=\"Void Linux\"\n";
        assert_eq!(os_names(void), ("Void Linux".into(), "Void".into()));
        let arch = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nBUILD_ID=rolling\n";
        assert_eq!(os_names(arch).1, "Arch");
    }

    #[test]
    fn memory_and_load() {
        let m = "MemTotal:       32000000 kB\nMemFree:  1000 kB\nMemAvailable:   20000000 kB\n";
        assert_eq!(memory(m), (32_000_000 * 1024, 12_000_000 * 1024));
        assert_eq!(loadavg("1.50 0.75 0.10 2/300 1234"), [1.5, 0.75, 0.1]);
    }

    #[test]
    fn mounts_shown() {
        let m = "/dev/nvme0n1p2 / ext4 rw 0 0\n\
                 proc /proc proc rw 0 0\n\
                 /dev/nvme0n1p1 /boot/efi vfat rw 0 0\n\
                 /dev/sda3 /srv ext4 rw 0 0\n\
                 /dev/sdb1 /media/usb ext4 rw 0 0\n\
                 nifelheim:/ /mnt/nifelheim nfs4 ro 0 0\n\
                 systemd-1 /mnt/x autofs rw 0 0\n\
                 /dev/mapper/root /home btrfs rw,subvol=/@home 0 0\n\
                 /dev/mapper/root /var/log btrfs rw,subvol=/@log 0 0\n\
                 /dev/mapper/root /.snapshots btrfs rw 0 0\n\
                 /dev/sdc1 /my\\040data xfs rw 0 0\n";
        assert_eq!(mount_points(m), vec!["/", "/srv", "/home", "/my data"]);
        let btrfs = "/dev/mapper/root / btrfs rw,subvol=/@ 0 0\n/dev/mapper/root /home btrfs rw,subvol=/@home 0 0\n";
        assert_eq!(mount_points(btrfs), vec!["/"]);
    }

    #[test]
    fn interfaces() {
        assert_eq!(interface_rank("enp3s0"), 0);
        assert_eq!(interface_rank("enx9c69d3b2c50c"), 0);
        assert_eq!(interface_rank("wlan0"), 1);
        assert_eq!(interface_rank("docker0"), u8::MAX);
        assert_eq!(interface_rank("br-12ab"), u8::MAX);
    }

    #[test]
    fn machine_kind() {
        assert_eq!(kind_from(Some(10), false, true), Kind::Laptop);
        assert_eq!(kind_from(Some(3), true, true), Kind::Laptop);
        assert_eq!(kind_from(Some(31), false, true), Kind::Laptop);
        assert_eq!(kind_from(Some(3), false, true), Kind::Workstation);
        assert_eq!(kind_from(Some(3), false, false), Kind::Server);
        assert_eq!(kind_from(Some(23), false, true), Kind::Server);
        assert_eq!(kind_from(None, false, true), Kind::Workstation);
    }

    #[test]
    fn graphical_from_files() {
        let d = tempdir("graphical");
        assert!(!graphical(&d));
        std::fs::create_dir_all(d.join("var/service/lightdm")).unwrap();
        assert!(graphical(&d));
        let d2 = tempdir("graphical2");
        std::fs::create_dir_all(d2.join("etc/systemd/system")).unwrap();
        std::os::unix::fs::symlink(
            "/dev/null",
            d2.join("etc/systemd/system/display-manager.service"),
        )
        .unwrap();
        assert!(graphical(&d2));
    }

    fn tempdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nirugreet-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn batteries() {
        let d = tempdir("bat");
        let mouse = d.join("hidpp_battery_0");
        std::fs::create_dir_all(&mouse).unwrap();
        std::fs::write(mouse.join("type"), "Battery\n").unwrap();
        std::fs::write(mouse.join("scope"), "Device\n").unwrap();
        assert_eq!(battery(&d), None);
        let b = d.join("BAT0");
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("type"), "Battery\n").unwrap();
        std::fs::write(b.join("capacity"), "87\n").unwrap();
        std::fs::write(b.join("status"), "Charging\n").unwrap();
        std::fs::write(b.join("energy_full"), "40000000\n").unwrap();
        std::fs::write(b.join("energy_full_design"), "50000000\n").unwrap();
        assert_eq!(
            battery(&d),
            Some(Battery {
                percent: 87,
                status: "charging".into(),
                health: Some(80)
            })
        );
    }

    #[test]
    fn hwmon_sensors() {
        let d = tempdir("hwmon");
        let disk = d.join("hwmon0");
        std::fs::create_dir_all(&disk).unwrap();
        std::fs::write(disk.join("name"), "drivetemp\n").unwrap();
        std::fs::write(disk.join("temp1_input"), "30000\n").unwrap();
        let cpu = d.join("hwmon1");
        std::fs::create_dir_all(&cpu).unwrap();
        std::fs::write(cpu.join("name"), "coretemp\n").unwrap();
        std::fs::write(cpu.join("temp1_input"), "52000\n").unwrap();
        std::fs::write(cpu.join("temp1_label"), "Package id 0\n").unwrap();
        std::fs::write(cpu.join("temp2_input"), "49000\n").unwrap();
        let smc = d.join("hwmon2");
        std::fs::create_dir_all(&smc).unwrap();
        std::fs::write(smc.join("name"), "applesmc\n").unwrap();
        std::fs::write(smc.join("fan1_input"), "1799\n").unwrap();
        assert_eq!(sensors(&d), (Some(52.0), Some(1799)));
        // applesmc of a Mac mini: everything under device/.
        std::fs::remove_dir_all(&smc).unwrap();
        let dev = smc.join("device");
        std::fs::create_dir_all(&dev).unwrap();
        std::fs::write(dev.join("name"), "applesmc\n").unwrap();
        std::fs::write(dev.join("fan1_input"), "1801\n").unwrap();
        assert_eq!(sensors(&d), (Some(52.0), Some(1801)));
    }

    #[test]
    fn reboot_from_kernels() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(newer_kernel("6.12.9_1", &v(&["6.12.9_1"])), None);
        assert!(newer_kernel("6.12.9_1", &v(&["6.12.9_1", "6.12.10_1"])).is_some());
        assert!(newer_kernel(
            "6.12.48+deb13-amd64",
            &v(&["6.12.48+deb13-amd64", "6.12.57+deb13-amd64"])
        )
        .is_some());
        // Another series or flavour (an LTS kernel beside) is not a reboot.
        assert_eq!(
            newer_kernel("6.6.60-1-lts", &v(&["6.6.60-1-lts", "6.12.1-arch1-1"])),
            None
        );
        assert!(newer_kernel("6.12.1-arch1-1", &v(&["6.12.2-arch1-1"])).is_some());
    }

    #[test]
    fn state_lines() {
        let s = "time=1000\nfailed=4\nfailed_names=a.service b.service c.service d.service\n";
        let w = state_warnings(s, 2000);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].level, Level::Bad);
        assert_eq!(
            w[0].text,
            "4 failed services: a.service b.service c.service ..."
        );
        assert!(state_warnings(s, 1000 + 90_000).is_empty());
        assert!(state_warnings("time=5\nfailed=0\n", 6).is_empty());
    }

    #[test]
    fn runit_down_services() {
        let d = tempdir("runit");
        for (n, stat, down) in [
            ("sshd", "run", false),
            ("nirux-checkup", "down", false),
            ("dhcpcd", "down", true),
        ] {
            std::fs::create_dir_all(d.join(n).join("supervise")).unwrap();
            std::fs::write(d.join(n).join("supervise/stat"), format!("{stat}\n")).unwrap();
            if down {
                std::fs::write(d.join(n).join("down"), "").unwrap();
            }
        }
        assert_eq!(runit_failed(&d), Some(vec!["nirux-checkup".to_string()]));
    }

    #[test]
    fn disk_levels() {
        let g = 1_073_741_824;
        let d = |used, size| Disk {
            mount: "/".into(),
            used,
            size,
        };
        assert_eq!(disk_warning(&d(50 * g, 100 * g)), None);
        assert_eq!(
            disk_warning(&d(91 * g, 100 * g)).unwrap().level,
            Level::Warn
        );
        assert_eq!(disk_warning(&d(98 * g, 100 * g)).unwrap().level, Level::Bad);
    }

    #[test]
    fn formats() {
        assert_eq!(uptime(3 * 86400 + 8 * 3600 + 5), "3d 8h");
        assert_eq!(uptime(5 * 3600 + 12 * 60), "5h 12m");
        assert_eq!(uptime(42 * 60), "42m");
        assert_eq!(human(245 * 1_073_741_824), "245G");
        assert_eq!(human(3 * 1_073_741_824 + 107_374_182), "3.1G");
        assert!(older("0.15.9", "0.15.10"));
        assert!(!older("0.15.66", "0.15.66"));
        assert!(valid_version("0.15.66") && !valid_version("0.15.x"));
    }
}

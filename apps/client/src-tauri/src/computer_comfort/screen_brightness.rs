//! The brightness of the computer's built-in screen. It is read from the
//! kernel (`/sys/class/backlight`) and set through the login manager, which
//! lets the person at the computer do so without any extra permission, on X11
//! and on Wayland.
//!
//! A separate monitor is not set. That goes over its cable (DDC/CI), which
//! needs access to `/dev/i2c-*` that a person does not have by default.
//!
//! Everything is looked up for each call, so a monitor that is plugged in and
//! a lid that is closed are followed.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use dbus::blocking::Connection;

/// How long the login manager may take.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);
/// What the kernel calls the connection of a built-in screen.
const BUILT_IN: [&str; 3] = ["eDP", "LVDS", "DSI"];
/// What X11 calls the connection of a separate monitor.
const SEPARATE: [&str; 5] = ["DP", "HDMI", "DVI", "VGA", "DisplayPort"];
/// How long the slider is off after the login manager did not set the
/// brightness. It may only be restarting, and Heem runs for months.
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(60);

fn starts_with_one_of(name: &str, kinds: &[&str]) -> bool {
    kinds.iter().any(|kind| {
        name.get(..kind.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(kind))
    })
}

/// Whether this connector, such as `eDP-1`, is that of a built-in screen.
fn is_built_in(connector: &str) -> bool {
    starts_with_one_of(connector, &BUILT_IN)
}

/// Whether the desktop's name for a monitor is that of the one on this
/// connector: the connector itself, also written `eDP1`, or the product.
fn is_named(connector: &str, folder: &Path, monitor: &str) -> bool {
    let plain = |name: &str| name.replace('-', "").to_ascii_lowercase();
    plain(connector) == plain(monitor)
        || fs::read(folder.join("edid")).is_ok_and(|edid| {
            names_in_edid(&edid)
                .iter()
                .any(|name| name.eq_ignore_ascii_case(monitor))
        })
}

fn read_text(path: &Path) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_owned())
}

fn read_number(path: &Path) -> Option<u32> {
    read_text(path)?.parse().ok()
}

/// The names a desktop may give a monitor, from what the monitor says of
/// itself (its EDID): the product name, and the product number in hexadecimal.
fn names_in_edid(edid: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    for start in [54, 72, 90, 108] {
        if let Some([0, 0, 0, 0xfc, 0, text @ ..]) = edid.get(start..start + 18) {
            let name = String::from_utf8_lossy(text);
            names.push(name.split('\n').next().unwrap_or_default().trim().into());
        }
    }
    if let Some(&[low, high]) = edid.get(10..12) {
        names.push(format!("0x{:04x}", u16::from_le_bytes([low, high])));
    }
    names
}

/// The backlight of the built-in screen.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Backlight {
    folder: PathBuf,
    name: String,
    brightest: u32,
}

impl Backlight {
    fn level(&self) -> Option<u32> {
        read_number(&self.folder.join("brightness"))
    }

    /// The level for a percent. Never 0, which turns some screens off.
    fn level_at(&self, percent: u8) -> u32 {
        let level = (u64::from(self.brightest) * u64::from(percent) + 50) / 100;
        (level as u32).max(self.brightest / 100).max(1)
    }

    fn percent_at(&self, level: u32) -> u8 {
        let brightest = u64::from(self.brightest);
        ((u64::from(level) * 100 + brightest / 2) / brightest).min(100) as u8
    }
}

/// A percent that was set, and the level it became. A backlight may have only
/// a few levels, and the slider stays where it was let go.
struct ChosenLevel {
    name: String,
    level: u32,
    percent: u8,
}

pub struct ScreenBrightness {
    /// `/sys/class`, or a test's stand-in.
    kernel_folder: PathBuf,
    bus: Option<Connection>,
    chosen: Option<ChosenLevel>,
    /// When the login manager last did not set the brightness.
    refused_at: Option<Instant>,
}

/// The screen the app is on.
enum Screen {
    BuiltIn {
        connector: String,
        /// Whether no other built-in screen is on.
        only_one: bool,
    },
    Separate,
    Unknown,
}

/// What the settings show of the screen the app is on.
#[derive(Debug, PartialEq, Eq)]
pub enum ScreenNow {
    /// The brightness, which can be set.
    Percent(u8),
    /// A separate monitor, which has its own way to set it.
    SeparateMonitor,
    /// Any other screen whose brightness cannot be set now.
    NotSettable,
}

impl Default for ScreenBrightness {
    fn default() -> Self {
        Self::reading(PathBuf::from("/sys/class"))
    }
}

impl ScreenBrightness {
    fn reading(kernel_folder: PathBuf) -> Self {
        Self {
            kernel_folder,
            bus: None,
            chosen: None,
            refused_at: None,
        }
    }

    /// The connectors with a monitor that shows a picture, such as `eDP-1`,
    /// with their folders. A laptop with its lid closed has its own screen off.
    fn lit_connectors(&self) -> Vec<(String, PathBuf)> {
        let Ok(entries) = fs::read_dir(self.kernel_folder.join("drm")) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let folder_name = entry.file_name().into_string().ok()?;
                // `card1-eDP-1`; `card1` itself is the graphics card.
                let (_, connector) = folder_name.split_once('-')?;
                let folder = entry.path();
                let says = |file: &str, word: &str| {
                    read_text(&folder.join(file)).is_some_and(|text| text == word)
                };
                (says("status", "connected") && says("enabled", "enabled"))
                    .then(|| (connector.to_owned(), folder.clone()))
            })
            .collect()
    }

    /// Which screen the app is on. `monitor` is what the desktop calls it: the
    /// connector on X11, the product on Wayland. With several monitors, a name
    /// that fits none of them or more than one leaves it unknown.
    fn screen_of(&self, monitor: Option<&str>) -> Screen {
        let lit = self.lit_connectors();
        let mut built_in = lit.iter().filter(|(connector, _)| is_built_in(connector));
        let Some((first_built_in, _)) = built_in.next() else {
            return Screen::Separate;
        };
        let only_one_built_in = built_in.next().is_none();
        if lit.len() == 1 {
            return Screen::BuiltIn {
                connector: first_built_in.clone(),
                only_one: true,
            };
        }
        let Some(monitor) = monitor else {
            return Screen::Unknown;
        };
        let mut fitting = lit
            .iter()
            .filter(|(connector, folder)| is_named(connector, folder, monitor));
        match (fitting.next(), fitting.next()) {
            (Some((connector, _)), None) if is_built_in(connector) => Screen::BuiltIn {
                connector: connector.clone(),
                only_one: only_one_built_in,
            },
            (Some(_), None) => Screen::Separate,
            // X11 may number a connector otherwise than the kernel does.
            (None, _) if is_built_in(monitor) && only_one_built_in => Screen::BuiltIn {
                connector: first_built_in.clone(),
                only_one: true,
            },
            (None, _) if starts_with_one_of(monitor, &SEPARATE) => Screen::Separate,
            _ => Screen::Unknown,
        }
    }

    /// The backlight of a built-in screen. With two such screens, only one that
    /// the kernel says belongs to this connector.
    fn backlight_of(&self, connector: &str, only_one: bool) -> Option<Backlight> {
        let entries = fs::read_dir(self.kernel_folder.join("backlight")).ok()?;
        entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                // A driver that some people install for separate monitors.
                if name.starts_with("ddcci") {
                    return None;
                }
                let folder = entry.path();
                let brightest = read_number(&folder.join("max_brightness"))?;
                // The order the kernel advises: the firmware's own first.
                let kind = match read_text(&folder.join("type"))?.as_str() {
                    "firmware" => 0,
                    "platform" => 1,
                    _ => 2,
                };
                // Such as `.../drm/card1/card1-eDP-1/intel_backlight`.
                let of_another_screen = !fs::canonicalize(&folder).is_ok_and(|path| {
                    path.iter().any(|part| {
                        let part = part.to_string_lossy();
                        part.split_once('-').is_some_and(|(_, of)| of == connector)
                    })
                });
                if of_another_screen && !only_one {
                    return None;
                }
                let found = Backlight {
                    folder,
                    name,
                    brightest,
                };
                (brightest > 0).then_some((kind, of_another_screen, found))
            })
            .min_by(|(kind, other, a), (kind_b, other_b, b)| {
                (kind, other, &a.name).cmp(&(kind_b, other_b, &b.name))
            })
            .map(|(_, _, backlight)| backlight)
    }

    /// The backlight to set for the monitor the app is on.
    fn backlight(&self, monitor: Option<&str>) -> Option<Backlight> {
        let refused = self
            .refused_at
            .is_some_and(|refused_at| refused_at.elapsed() < TRY_AGAIN_AFTER);
        match self.screen_of(monitor) {
            Screen::BuiltIn {
                connector,
                only_one,
            } if !refused => self.backlight_of(&connector, only_one),
            _ => None,
        }
    }

    /// What there is to say of the screen the app is on.
    pub fn now(&self, monitor: Option<&str>) -> ScreenNow {
        if matches!(self.screen_of(monitor), Screen::Separate) {
            return ScreenNow::SeparateMonitor;
        }
        let level = self
            .backlight(monitor)
            .and_then(|backlight| Some((backlight.level()?, backlight)));
        let Some((level, backlight)) = level else {
            return ScreenNow::NotSettable;
        };
        ScreenNow::Percent(match &self.chosen {
            Some(chosen) if chosen.name == backlight.name && chosen.level == level => {
                chosen.percent
            }
            _ => backlight.percent_at(level),
        })
    }

    pub fn set_brightness_percent(&mut self, monitor: Option<&str>, percent: u8) {
        let Some(backlight) = self.backlight(monitor) else {
            return;
        };
        let level = backlight.level_at(percent);
        match self.ask_login_manager(&backlight.name, level) {
            Ok(()) => {
                self.chosen = Some(ChosenLevel {
                    name: backlight.name,
                    level,
                    percent,
                });
            }
            Err(error) => {
                self.refused_at = Some(Instant::now());
                eprintln!("heem: could not set the brightness: {error}");
            }
        }
    }

    fn ask_login_manager(&mut self, backlight: &str, level: u32) -> Result<(), dbus::Error> {
        let bus = match self.bus.take() {
            Some(bus) => bus,
            None => Connection::new_system()?,
        };
        let () = bus
            .with_proxy(
                "org.freedesktop.login1",
                "/org/freedesktop/login1/session/auto",
                ANSWER_TIMEOUT,
            )
            .method_call(
                "org.freedesktop.login1.Session",
                "SetBrightness",
                ("backlight", backlight, level),
            )?;
        self.bus = Some(bus);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stand-in for `/sys/class` with these connectors and backlights.
    struct Kernel(tempfile::TempDir);

    impl Kernel {
        fn new() -> Self {
            let kernel = Self(tempfile::tempdir().unwrap());
            fs::create_dir_all(kernel.0.path().join("drm/card1")).unwrap();
            fs::create_dir_all(kernel.0.path().join("backlight")).unwrap();
            kernel
        }

        fn connector(self, name: &str, lit: bool, product: &str) -> Self {
            let folder = self.0.path().join("drm").join(format!("card1-{name}"));
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("status"), "connected\n").unwrap();
            let enabled = if lit { "enabled\n" } else { "disabled\n" };
            fs::write(folder.join("enabled"), enabled).unwrap();
            let mut edid = vec![0; 128];
            let number: u16 = if product == "Panel" { 0x0791 } else { 0x0001 };
            edid[10..12].copy_from_slice(&number.to_le_bytes());
            edid[54..59].copy_from_slice(&[0, 0, 0, 0xfc, 0]);
            let text = format!("{product}\n            ");
            edid[59..72].copy_from_slice(&text.as_bytes()[..13]);
            fs::write(folder.join("edid"), edid).unwrap();
            self
        }

        fn backlight(self, name: &str, kind: &str, level: u32, brightest: u32) -> Self {
            let folder = self.0.path().join("backlight").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("type"), kind).unwrap();
            fs::write(folder.join("brightness"), format!("{level}\n")).unwrap();
            fs::write(folder.join("max_brightness"), format!("{brightest}\n")).unwrap();
            self
        }

        /// A backlight in the folder of its connector, as a graphics card has.
        fn backlight_on(self, connector: &str, name: &str, level: u32) -> Self {
            let kernel = self.backlight(name, "raw", level, 1000);
            let link = kernel.0.path().join("backlight").join(name);
            let folder = kernel
                .0
                .path()
                .join(format!("drm/card1-{connector}/{name}"));
            fs::rename(&link, &folder).unwrap();
            std::os::unix::fs::symlink(&folder, &link).unwrap();
            kernel
        }

        fn screen(&self) -> ScreenBrightness {
            ScreenBrightness::reading(self.0.path().to_owned())
        }

        fn now(&self, monitor: Option<&str>) -> ScreenNow {
            self.screen().now(monitor)
        }
    }

    #[test]
    fn a_laptop_reads_its_own_screen() {
        let laptop = Kernel::new()
            .connector("eDP-1", true, "Panel")
            .backlight("intel", "raw", 300, 1000);
        assert_eq!(laptop.now(None), ScreenNow::Percent(30));
        // The firmware's own goes first, and a driver for separate monitors is
        // left out.
        let laptop = laptop
            .backlight("acpi_video0", "firmware", 5, 10)
            .backlight("ddcci4", "firmware", 90, 100);
        assert_eq!(laptop.now(None), ScreenNow::Percent(50));
    }

    #[test]
    fn a_separate_monitor_and_a_closed_lid_cannot_be_set() {
        let desktop = Kernel::new().connector("DP-1", true, "Monitor");
        assert_eq!(desktop.now(Some("DP-1")), ScreenNow::SeparateMonitor);
        let closed = Kernel::new()
            .connector("eDP-1", false, "Panel")
            .connector("HDMI-A-1", true, "Monitor")
            .backlight("intel", "raw", 300, 1000);
        assert_eq!(closed.now(Some("Monitor")), ScreenNow::SeparateMonitor);
    }

    #[test]
    fn of_two_monitors_only_the_built_in_one_is_set() {
        let both = Kernel::new()
            .connector("eDP-1", true, "Panel")
            .connector("HDMI-A-1", true, "Monitor")
            .backlight("intel", "raw", 300, 1000);
        // X11 names the connector, Wayland the product or its number.
        for built_in in ["eDP-1", "eDP1", "Panel", "0x0791"] {
            let now = both.now(Some(built_in));
            assert_eq!(now, ScreenNow::Percent(30), "{built_in}");
        }
        for separate in ["HDMI-A-1", "HDMI-1", "Monitor"] {
            let now = both.now(Some(separate));
            assert_eq!(now, ScreenNow::SeparateMonitor, "{separate}");
        }
        for unknown in [Some("Another"), None] {
            assert_eq!(both.now(unknown), ScreenNow::NotSettable, "{unknown:?}");
        }
    }

    #[test]
    fn of_two_built_in_screens_the_one_with_the_app_is_set() {
        let both = Kernel::new()
            .connector("eDP-1", true, "Panel")
            .connector("eDP-2", true, "Second")
            .backlight_on("eDP-1", "card1-first", 300)
            .backlight_on("eDP-2", "card1-second", 800);
        assert_eq!(both.now(Some("eDP-1")), ScreenNow::Percent(30));
        assert_eq!(both.now(Some("Second")), ScreenNow::Percent(80));
        assert_eq!(both.now(Some("eDP-3")), ScreenNow::NotSettable);
        // A backlight that belongs to neither is not taken for one of them.
        let one_known = Kernel::new()
            .connector("eDP-1", true, "Panel")
            .connector("eDP-2", true, "Second")
            .backlight("acpi_video0", "firmware", 5, 10);
        assert_eq!(one_known.now(Some("eDP-2")), ScreenNow::NotSettable);
    }

    #[test]
    fn after_a_refusal_the_screen_is_tried_again_a_minute_later() {
        let laptop = Kernel::new()
            .connector("eDP-1", true, "Panel")
            .backlight("intel", "raw", 300, 1000);
        let mut screen = laptop.screen();
        screen.refused_at = Some(Instant::now());
        assert_eq!(screen.now(None), ScreenNow::NotSettable);
        screen.refused_at = Instant::now().checked_sub(TRY_AGAIN_AFTER);
        assert_eq!(screen.now(None), ScreenNow::Percent(30));
    }

    #[test]
    fn the_screen_never_goes_off_and_a_coarse_one_keeps_the_chosen_percent() {
        let kernel = Kernel::new().connector("eDP-1", true, "Panel").backlight(
            "acpi_video0",
            "firmware",
            8,
            15,
        );
        let mut screen = kernel.screen();
        assert_eq!(screen.backlight(None).unwrap().level_at(0), 1);
        assert_eq!(screen.now(None), ScreenNow::Percent(53));
        screen.chosen = Some(ChosenLevel {
            name: "acpi_video0".to_owned(),
            level: 8,
            percent: 50,
        });
        assert_eq!(screen.now(None), ScreenNow::Percent(50));
    }
}

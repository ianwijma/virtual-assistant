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
use std::time::Duration;

use dbus::blocking::Connection;

/// How long the login manager may take.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(2);
/// What the kernel calls the connection of a built-in screen.
const BUILT_IN: [&str; 3] = ["eDP", "LVDS", "DSI"];
/// D-Bus errors that say nothing of what is allowed.
const PASSING_ERRORS: [&str; 4] = [
    "org.freedesktop.DBus.Error.NoReply",
    "org.freedesktop.DBus.Error.Timeout",
    "org.freedesktop.DBus.Error.Disconnected",
    "org.freedesktop.DBus.Error.LimitsExceeded",
];

/// Whether this connector, such as `eDP-1`, is that of a built-in screen.
fn is_built_in(connector: &str) -> bool {
    BUILT_IN.iter().any(|kind| {
        connector
            .get(..kind.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(kind))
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
    /// The login manager does not let this app set the brightness.
    refused: bool,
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
            refused: false,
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

    /// The connector of the built-in screen, when the app is on that screen.
    /// `monitor` is what the desktop calls the monitor the app is on: the
    /// connector on X11, the product on Wayland. With several monitors and a
    /// name that fits none, it is not known to be the built-in one.
    fn built_in_connector(&self, monitor: Option<&str>) -> Option<String> {
        let (built_in, separate): (Vec<_>, Vec<_>) = self
            .lit_connectors()
            .into_iter()
            .partition(|(connector, _)| is_built_in(connector));
        let (connector, folder) = built_in.into_iter().next()?;
        if separate.is_empty() {
            return Some(connector);
        }
        let monitor = monitor?;
        let on_it = is_built_in(monitor)
            || fs::read(folder.join("edid")).is_ok_and(|edid| {
                names_in_edid(&edid)
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(monitor))
            });
        on_it.then_some(connector)
    }

    /// The backlight to set for the monitor the app is on.
    fn backlight(&self, monitor: Option<&str>) -> Option<Backlight> {
        if self.refused {
            return None;
        }
        let connector = self.built_in_connector(monitor)?;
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
                let of_another_screen = !fs::canonicalize(&folder)
                    .is_ok_and(|path| path.to_string_lossy().contains(&connector));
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

    /// The brightness now. None when that of this monitor cannot be set.
    pub fn brightness_percent(&self, monitor: Option<&str>) -> Option<u8> {
        let backlight = self.backlight(monitor)?;
        let level = backlight.level()?;
        Some(match &self.chosen {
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
                self.refused = !error
                    .name()
                    .is_some_and(|name| PASSING_ERRORS.contains(&name));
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
            edid[10..12].copy_from_slice(&[0x91, 0x07]);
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

        fn percent(&self, monitor: Option<&str>) -> Option<u8> {
            ScreenBrightness::reading(self.0.path().to_owned()).brightness_percent(monitor)
        }
    }

    #[test]
    fn a_laptop_reads_its_own_screen() {
        let laptop = Kernel::new()
            .connector("eDP-1", true, "Panel")
            .backlight("intel", "raw", 300, 1000);
        assert_eq!(laptop.percent(None), Some(30));
        // The firmware's own goes first, and a driver for separate monitors is
        // left out.
        let laptop = laptop
            .backlight("acpi_video0", "firmware", 5, 10)
            .backlight("ddcci4", "firmware", 90, 100);
        assert_eq!(laptop.percent(None), Some(50));
    }

    #[test]
    fn a_separate_monitor_and_a_closed_lid_cannot_be_set() {
        let desktop = Kernel::new().connector("DP-1", true, "Monitor");
        assert_eq!(desktop.percent(Some("DP-1")), None);
        let closed = Kernel::new()
            .connector("eDP-1", false, "Panel")
            .connector("HDMI-A-1", true, "Monitor")
            .backlight("intel", "raw", 300, 1000);
        assert_eq!(closed.percent(Some("Monitor")), None);
    }

    #[test]
    fn of_two_monitors_only_the_built_in_one_is_set() {
        let both = Kernel::new()
            .connector("eDP-1", true, "Panel")
            .connector("HDMI-A-1", true, "Monitor")
            .backlight("intel", "raw", 300, 1000);
        // X11 names the connector, Wayland the product or its number.
        for built_in in ["eDP-1", "eDP1", "Panel", "0x0791"] {
            assert_eq!(both.percent(Some(built_in)), Some(30), "{built_in}");
        }
        for other in [Some("HDMI-A-1"), Some("Monitor"), None] {
            assert_eq!(both.percent(other), None, "{other:?}");
        }
    }

    #[test]
    fn the_screen_never_goes_off_and_a_coarse_one_keeps_the_chosen_percent() {
        let kernel = Kernel::new().connector("eDP-1", true, "Panel").backlight(
            "acpi_video0",
            "firmware",
            8,
            15,
        );
        let mut screen = ScreenBrightness::reading(kernel.0.path().to_owned());
        assert_eq!(screen.backlight(None).unwrap().level_at(0), 1);
        assert_eq!(screen.brightness_percent(None), Some(53));
        screen.chosen = Some(ChosenLevel {
            name: "acpi_video0".to_owned(),
            level: 8,
            percent: 50,
        });
        assert_eq!(screen.brightness_percent(None), Some(50));
    }
}

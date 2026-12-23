use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use super::desktop_entry::{Environment, display_name, is_listed, parse_desktop_entry, shown_in};
use super::launch::{ExecContext, exec_arguments};
use super::*;

fn arguments(exec: &str) -> Result<Vec<String>, String> {
    exec_arguments(
        exec,
        &ExecContext {
            name: "Calc",
            icon: Some("calc-icon"),
            desktop_file_path: "/a/calc.desktop",
            link: None,
        },
    )
}

#[test]
fn exec_lines_follow_the_specification() {
    let cases: [(&str, &[&str]); 7] = [
        ("firefox %u", &["firefox"]),
        (r#""/opt/My App/run" --x %F"#, &["/opt/My App/run", "--x"]),
        ("echo 100%%", &["echo", "100%"]),
        (
            "app --file=%f -- \"a \\\"b\\\"\"",
            &["app", "--file=", "--", "a \"b\""],
        ),
        (
            "app %i %c %k",
            &["app", "--icon", "calc-icon", "Calc", "/a/calc.desktop"],
        ),
        (r#"app "\$HOME \\ \x""#, &["app", r"$HOME \ \x"]),
        ("app %d %D %n %N %v %m", &["app"]),
    ];
    for (line, expected) in cases {
        assert_eq!(arguments(line).unwrap(), expected, "{line}");
    }
    assert!(arguments("%U").is_err());
    assert!(arguments("app %z").is_err());
}

#[test]
fn string_values_are_unescaped_before_the_exec_quoting() {
    let entry = parse_desktop_entry("[Desktop Entry]\nExec=app\\sone \\\\ \\\\\n");
    // `\s` is a space and `\\` a backslash; the quoting stage then sees `\`.
    assert_eq!(entry.exec.as_deref(), Some("app one \\ \\"));
}

#[test]
fn only_the_desktop_entry_group_is_read() {
    let entry = parse_desktop_entry(
        "# comment\n[Desktop Entry]\nType=Application\nName=Calc\nName[de]=Rechner\nExec=calc\nIcon=calc\n\n[Desktop Action x]\nName=Other\nExec=other\n",
    );
    assert_eq!(entry.name.as_deref(), Some("Calc"));
    assert_eq!(entry.exec.as_deref(), Some("calc"));
    assert_eq!(entry.icon.as_deref(), Some("calc"));
}

#[test]
fn the_name_follows_the_locale_fallback() {
    let entry = parse_desktop_entry(
        "[Desktop Entry]\nName=Calc\nName[de]=Rechner\nName[de_AT]=Rechner AT\nName[de@neu]=Rechner neu\n",
    );
    let name = |locale: Option<&str>| display_name(&entry, locale).unwrap();
    assert_eq!(name(Some("de_AT.UTF-8")), "Rechner AT");
    assert_eq!(name(Some("de_DE.UTF-8")), "Rechner");
    assert_eq!(name(Some("de_DE@neu")), "Rechner neu");
    assert_eq!(name(Some("fr_FR.UTF-8")), "Calc");
    assert_eq!(name(Some("C")), "Calc");
    assert_eq!(name(None), "Calc");
}

#[test]
fn the_first_desktop_named_decides() {
    let entry = parse_desktop_entry("[Desktop Entry]\nOnlyShowIn=GNOME;\nNotShowIn=KDE;\n");
    let desktops = |names: &[&str]| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    };
    assert!(shown_in(&entry, &desktops(&["GNOME", "KDE"])));
    assert!(!shown_in(&entry, &desktops(&["KDE", "GNOME"])));
    assert!(!shown_in(&entry, &desktops(&["XFCE"])));
}

#[test]
fn a_missing_working_folder_is_a_start_error() {
    let entry = parse_desktop_entry(
        "[Desktop Entry]\nType=Application\nName=A\nExec=/bin/true\nPath=/nonexistent/heem-folder\n",
    );
    let error =
        super::launch::command_of(&entry, "/a.desktop", &Environment::default(), None).unwrap_err();
    assert!(error.contains("does not exist"), "{error}");
    let fine = parse_desktop_entry("[Desktop Entry]\nExec=/bin/true\nPath=/tmp\n");
    let (_, folder) =
        super::launch::command_of(&fine, "/a.desktop", &Environment::default(), None).unwrap();
    assert_eq!(folder.as_deref(), Some(std::path::Path::new("/tmp")));
}

#[test]
fn icons_are_png_or_svg_small_and_real() {
    use super::icon::{data_url_of_file, icon_data_url};
    let tmp = tempfile::tempdir().unwrap();
    let png = tmp.path().join("a.png");
    fs::write(&png, b"\x89PNG\r\n\x1a\nrest").unwrap();
    let svg = tmp.path().join("a.svg");
    fs::write(&svg, "<?xml version=\"1.0\"?><svg xmlns=\"x\"></svg>").unwrap();
    let fake_png = tmp.path().join("fake.png");
    fs::write(&fake_png, "<svg onload=alert(1)></svg>").unwrap();
    let big = tmp.path().join("big.png");
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.resize(300 * 1024, 0);
    fs::write(&big, bytes).unwrap();
    let xpm = tmp.path().join("a.xpm");
    fs::write(&xpm, "/* XPM */").unwrap();

    let url = |path: &std::path::Path| icon_data_url(&path.to_string_lossy(), "hicolor");
    assert!(url(&png).unwrap().starts_with("data:image/png;base64,"));
    assert!(url(&svg).unwrap().starts_with("data:image/svg+xml;base64,"));
    assert!(
        url(&fake_png).is_none(),
        "the bytes must agree with the extension"
    );
    assert!(url(&big).is_none(), "too big");
    assert!(url(&xpm).is_none());
    assert!(url(&tmp.path().join("missing.png")).is_none());
    assert!(
        data_url_of_file(tmp.path()).is_none(),
        "a folder is not an icon"
    );
    assert!(icon_data_url("", "hicolor").is_none());
    assert!(icon_data_url("../escape", "hicolor").is_none());
    assert!(icon_data_url("heem-no-such-icon-name-xyz", "hicolor").is_none());
    let theme = super::icon::current_theme();
    assert!(!theme.is_empty() && !theme.contains('/'), "{theme}");
}

#[test]
fn entries_follow_the_desktop_and_try_exec() {
    let tmp = tempfile::tempdir().unwrap();
    let plain = tmp.path().join("plain");
    fs::write(&plain, "x").unwrap();
    let executable = tmp.path().join("run");
    fs::write(&executable, "x").unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();

    let entry = |extra: &str| {
        parse_desktop_entry(&format!(
            "[Desktop Entry]\nType=Application\nName=A\nExec=a\n{extra}\n"
        ))
    };
    let gnome = vec!["GNOME".to_owned()];
    let environment = Environment {
        locale: None,
        desktops: gnome.clone(),
    };
    assert!(shown_in(&entry("OnlyShowIn=KDE;GNOME;"), &gnome));
    assert!(!shown_in(&entry("OnlyShowIn=KDE;"), &gnome));
    assert!(!shown_in(&entry("NotShowIn=GNOME;"), &gnome));
    assert!(shown_in(&entry("NotShowIn=KDE;"), &gnome));
    assert!(!is_listed(&entry("OnlyShowIn=KDE;"), &environment));
    assert!(is_listed(
        &entry(&format!("TryExec={}", executable.display())),
        &environment
    ));
    assert!(!is_listed(
        &entry(&format!("TryExec={}", plain.display())),
        &environment
    ));
    assert!(!is_listed(
        &entry(&format!("TryExec={}", tmp.path().display())),
        &environment
    ));
}

#[test]
fn index_finds_launches_and_forgets_an_application() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let applications = root.join("applications");
    fs::create_dir_all(&applications).unwrap();
    let script = root.join("run.sh");
    fs::write(
        &script,
        format!("#!/bin/sh\ntouch '{}'\n", root.join("launched").display()),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let proof = applications.join("heem-proof.desktop");
    fs::write(
        &proof,
        format!(
            "[Desktop Entry]\nType=Application\nName=Heem Proof App\nExec={} %U\n",
            script.display()
        ),
    )
    .unwrap();
    fs::write(
        applications.join("heem-hidden.desktop"),
        "[Desktop Entry]\nType=Application\nName=Hidden App\nExec=/bin/true\nNoDisplay=true\n",
    )
    .unwrap();
    // A named pipe with a desktop name must not hang the scan.
    let pipe = applications.join("pipe.desktop");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .unwrap()
            .success()
    );

    let store_dir = tempfile::tempdir().unwrap();
    let store = DeviceStore::open(store_dir.path().join("device.sqlite")).unwrap();
    let data_dirs = [root.to_path_buf()];

    let rows = refresh_index(&store, &data_dirs).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].desktop_file_id, "heem-proof.desktop");
    assert_eq!(rows[0].application_name, "Heem Proof App");

    launch(&rows[0]).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while !root.join("launched").exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        root.join("launched").exists(),
        "the application did not run"
    );

    // Removed after the index was made: the launch is refused.
    fs::remove_file(&proof).unwrap();
    assert!(launch(&rows[0]).is_err());
    assert!(refresh_index(&store, &data_dirs).unwrap().is_empty());
}

#[test]
fn a_symlinked_folder_is_followed_and_a_cycle_ends() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let real = root.join("real");
    fs::create_dir_all(&real).unwrap();
    fs::write(
        real.join("a.desktop"),
        "[Desktop Entry]\nType=Application\nName=Linked\nExec=/bin/true\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("applications")).unwrap();
    std::os::unix::fs::symlink(&real, root.join("applications/linked")).unwrap();
    std::os::unix::fs::symlink(root.join("applications"), real.join("back")).unwrap();

    let found = scan_applications(&[root.to_path_buf()], &Environment::default());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].desktop_file_id, "linked-a.desktop");
}

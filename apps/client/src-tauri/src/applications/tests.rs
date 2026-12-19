use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use super::desktop_entry::parse_desktop_entry;
use super::launch::exec_arguments;
use super::*;

#[test]
fn exec_lines_split_into_arguments_without_field_codes() {
    let cases: [(&str, &[&str]); 4] = [
        ("firefox %u", &["firefox"]),
        (r#""/opt/My App/run" --x %F"#, &["/opt/My App/run", "--x"]),
        ("echo 100%%", &["echo", "100%"]),
        (
            "app --file=%f -- \"a \\\"b\\\"\"",
            &["app", "--file=", "--", "a \"b\""],
        ),
    ];
    for (line, expected) in cases {
        assert_eq!(exec_arguments(line).unwrap(), expected, "{line}");
    }
    assert!(exec_arguments("%U").is_err());
}

#[test]
fn only_the_desktop_entry_group_and_unlocalised_keys_are_read() {
    let entry = parse_desktop_entry(
        "# comment\n[Desktop Entry]\nType=Application\nName=Calc\nName[de]=Rechner\nExec=calc\nIcon=calc\n\n[Desktop Action x]\nName=Other\nExec=other\n",
    );
    assert_eq!(entry.name.as_deref(), Some("Calc"));
    assert_eq!(entry.exec.as_deref(), Some("calc"));
    assert_eq!(entry.icon.as_deref(), Some("calc"));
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

    fs::remove_file(&proof).unwrap();
    assert!(refresh_index(&store, &data_dirs).unwrap().is_empty());
}

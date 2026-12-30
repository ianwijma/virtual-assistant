//! Every committed figure package gives finite poses for its idle state.

use heem_figure::glb::Glb;
use heem_figure::package::still_picture;
use heem_figure::{FigurePackage, FigureRuntime};

#[test]
fn committed_packages_give_finite_idle_poses() {
    let figures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../figures");
    for entry in std::fs::read_dir(&figures).unwrap() {
        let folder = entry.unwrap().path().join("package");
        let Ok(files) = std::fs::read_dir(&folder) else {
            continue;
        };
        for file in files {
            let path = file.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("zip") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let package = FigurePackage::from_zip(&bytes).unwrap();
            // the shipped packages hold no accessory mesh, and name none
            let glb = Glb::parse("model", &package.model).unwrap();
            for list in ["nodes", "meshes"] {
                for entry in glb.json[list].as_array().into_iter().flatten() {
                    let name = entry["name"].as_str().unwrap_or("");
                    assert!(
                        !name.starts_with("acc-"),
                        "{}: {list} {name}",
                        path.display()
                    );
                }
            }
            let manifest = &package.manifest;
            let shown = manifest
                .options
                .iter()
                .flat_map(|o| &o.choices)
                .flat_map(|c| &c.show);
            for name in manifest.optional.iter().chain(shown) {
                assert!(
                    !name.starts_with("acc-"),
                    "{}: manifest names {name}",
                    path.display()
                );
            }
            // every choice has a still picture of its own, and it is in the package
            assert_eq!(
                manifest.choices_without_picture(),
                Vec::<String>::new(),
                "{}",
                path.display()
            );
            let mut pictures = std::collections::BTreeSet::new();
            let mut choice_count = 0;
            for option in &manifest.options {
                for choice in &option.choices {
                    let choices = [(option.name.clone(), choice.name.clone())].into();
                    let picture = still_picture(&bytes, &choices).unwrap().unwrap();
                    assert_eq!(&picture[8..12], b"WEBP", "{}", path.display());
                    pictures.insert(picture);
                    choice_count += 1;
                }
            }
            assert_eq!(pictures.len(), choice_count, "{}", path.display());
            let mut runtime = FigureRuntime::new(package, 1).unwrap();
            for _ in 0..90 {
                let pose = runtime.step(1.0 / 30.0, None);
                assert!(
                    pose.hips_position
                        .iter()
                        .all(|v| v.is_finite() && v.abs() < 10.0),
                    "{}: hips position {:?}",
                    path.display(),
                    pose.hips_position
                );
                for bone in &pose.bones {
                    assert!(
                        bone.rotation.iter().all(|v| v.is_finite()),
                        "{}: bone {} rotation {:?}",
                        path.display(),
                        bone.bone,
                        bone.rotation
                    );
                }
            }
        }
    }
}

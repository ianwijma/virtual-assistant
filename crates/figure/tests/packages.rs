//! Every committed figure package gives finite poses for its idle state.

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

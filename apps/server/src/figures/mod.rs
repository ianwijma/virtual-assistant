//! The figure packages the server hands to devices.
//!
//! The shipped figures are zips embedded in the server program. The catalog is built
//! when the server starts and kept in memory: there is nothing to store. A device is
//! told each assistant's package by hash and fetches the zip from
//! `GET /figures/{package_hash}.zip`.

mod route;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

use heem_core::ports::PortError;
use heem_figure::FigurePackage as ReadFigurePackage;
use heem_protocol::assistants::AssistantsAssigned;
use heem_protocol::figure_files::{
    AssistantFigure, AssistantFigures, FIGURE_PACKAGE_MAX_BYTES, FigurePackageRef,
};
use heem_protocol::ids::DeviceId;
use heem_protocol::{Envelope, MessageId};
use sha2::{Digest, Sha256};

use crate::assistants::{Assistant, AssistantStore};
use crate::connection::Registry;

pub use route::get_figure_package;

static AXOLOTL_ZIP: &[u8] = include_bytes!("../../../../figures/axolotl/package/axolotl.zip");
static BEE_ZIP: &[u8] = include_bytes!("../../../../figures/bee/package/bee.zip");
static BUTTERFLY_ZIP: &[u8] = include_bytes!("../../../../figures/butterfly/package/butterfly.zip");

/// The SHA-256 of a package's zip, as lower-case hex.
pub fn package_hash(package_bytes: &[u8]) -> String {
    Sha256::digest(package_bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// One figure package the server can hand out.
#[derive(Clone, Debug)]
pub struct FigurePackage {
    /// The figure, for example `axolotl`.
    pub figure_id: String,
    /// The version in the package's manifest.
    pub figure_version: String,
    /// The SHA-256 of the zip, as lower-case hex.
    pub package_hash: String,
    /// The zip.
    pub package_bytes: &'static [u8],
}

/// The figure packages the server holds, by figure id and by hash.
#[derive(Debug)]
pub struct FigureCatalog {
    by_figure_id: BTreeMap<String, FigurePackage>,
    figure_id_by_hash: BTreeMap<String, String>,
}

impl FigureCatalog {
    /// The catalog of the three shipped figures. Fails when a zip has no readable manifest.
    pub fn shipped() -> Result<Self, PortError> {
        Self::from_zips(&[AXOLOTL_ZIP, BEE_ZIP, BUTTERFLY_ZIP])
    }

    /// The one catalog of the shipped figures, built on first use and shared by the
    /// whole process. Panics only when an embedded zip is broken, which `shipped()`
    /// reports as a failed start.
    pub fn shipped_shared() -> &'static Self {
        static SHIPPED: OnceLock<FigureCatalog> = OnceLock::new();
        SHIPPED.get_or_init(|| Self::shipped().expect("the shipped figures are readable"))
    }

    fn from_zips(zips: &[&'static [u8]]) -> Result<Self, PortError> {
        let mut by_figure_id = BTreeMap::new();
        let mut figure_id_by_hash = BTreeMap::new();
        for package_bytes in zips {
            if package_bytes.len() > FIGURE_PACKAGE_MAX_BYTES {
                return Err(PortError::other("a shipped figure is over the 50 MB limit"));
            }
            let manifest = ReadFigurePackage::from_zip(package_bytes)
                .map_err(|error| PortError::other(format!("a shipped figure: {error}")))?
                .manifest;
            let package = FigurePackage {
                figure_id: manifest.id,
                figure_version: manifest.version,
                package_hash: package_hash(package_bytes),
                package_bytes,
            };
            figure_id_by_hash.insert(package.package_hash.clone(), package.figure_id.clone());
            by_figure_id.insert(package.figure_id.clone(), package);
        }
        Ok(Self {
            by_figure_id,
            figure_id_by_hash,
        })
    }

    /// The package of a figure.
    pub fn by_figure_id(&self, figure_id: &str) -> Option<&FigurePackage> {
        self.by_figure_id.get(figure_id)
    }

    /// The package with this hash.
    pub fn by_hash(&self, package_hash: &str) -> Option<&FigurePackage> {
        self.by_figure_id
            .get(self.figure_id_by_hash.get(package_hash)?)
    }
}

/// The figure of each of these assistants, as a device is told. A figure that is not
/// in the catalog becomes no figure (the sound wave), with a warning.
pub fn assistant_figures(catalog: &FigureCatalog, assistants: &[Assistant]) -> AssistantFigures {
    let assistants = assistants
        .iter()
        .map(|assistant| {
            let figure = assistant.figure.as_ref().and_then(|figure| {
                let package = catalog.by_figure_id(&figure.figure_id);
                if package.is_none() {
                    tracing::warn!(
                        figure = %figure.figure_id,
                        "an assistant's figure is not in the catalog"
                    );
                }
                package.map(|package| FigurePackageRef {
                    figure_id: package.figure_id.clone(),
                    figure_version: package.figure_version.clone(),
                    package_hash: package.package_hash.clone(),
                    choices: figure.choices.clone(),
                })
            });
            AssistantFigure {
                assistant_id: assistant.id.clone(),
                figure,
            }
        })
        .collect();
    AssistantFigures { assistants }
}

/// A device's assistant list and the figures of those assistants, from one read of
/// its assistants, so both describe the same assistants.
pub fn assistants_and_figures_of_device(
    assistants: &AssistantStore,
    device: &DeviceId,
) -> Result<(AssistantsAssigned, AssistantFigures), PortError> {
    let assistants = assistants.for_device(device)?;
    let assigned = AssistantStore::assigned(&assistants);
    let figures = assistant_figures(FigureCatalog::shipped_shared(), &assistants);
    Ok((
        AssistantsAssigned {
            assistants: assigned,
        },
        figures,
    ))
}

/// Serialises the read and send of a device's figure snapshot.
static SNAPSHOT_SEND: Mutex<()> = Mutex::new(());

/// Tell a connected device the figure of each of its assistants, with its full list.
/// A failure is logged and nothing more.
///
/// Each message is a full snapshot, so a later snapshot must never be sent before an
/// earlier one. Concurrent admin edits could read and send out of order, so reading the
/// device's list and queueing the message is one step under `SNAPSHOT_SEND`. Callers call
/// this after their change is committed, so the read sees it.
///
/// The device's assistant list leaves first and its figures right after, both under the
/// one lock, so a device always gets the list before the figures of that list. The
/// admin panel gets neither (decision 1541).
pub fn send_assistants_and_figures_to_device(
    registry: &Registry,
    assistants: &AssistantStore,
    device: &DeviceId,
    mut next_id: impl FnMut() -> MessageId,
) {
    // Held across the reads and the enqueues only. `send_to_device` queues on an
    // unbounded channel and does not wait, and nothing here awaits.
    let _serialised = SNAPSHOT_SEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // One read, so the list and the figures describe the same assistants.
    let (assigned, figures) = match assistants_and_figures_of_device(assistants, device) {
        Ok(both) => both,
        Err(error) => {
            tracing::warn!("assistants.assigned and the figures not sent: {error}");
            return;
        }
    };
    if let Ok(envelope) = Envelope::new(next_id(), &assigned) {
        registry.send_to_voice_device(device, envelope);
    }
    match Envelope::new(next_id(), &figures) {
        Ok(envelope) => registry.send_to_voice_device(device, envelope),
        Err(error) => tracing::warn!("figure_files.assistant_figures not sent: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use heem_modules::AssistantModules;
    use heem_protocol::ids::AssistantId;

    use super::*;
    use crate::assistants::{AssistantDevices, AssistantFigure as ChosenFigure, NewAssistant};

    /// The shipped axolotl, repacked with another version in its manifest: the
    /// same figure id, other bytes and so another hash.
    fn axolotl_with_version(version: &str) -> &'static [u8] {
        let mut archive = zip::ZipArchive::new(Cursor::new(AXOLOTL_ZIP)).unwrap();
        let mut files = Vec::new();
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().unwrap().to_string();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if name == "figure.toml" {
                let text = String::from_utf8(bytes).unwrap();
                let changed =
                    text.replacen("\nversion = \"", &format!("\nversion = \"{version}-"), 1);
                assert_ne!(changed, text, "the manifest has a version line");
                bytes = changed.into_bytes();
            }
            files.push((name, bytes));
        }
        let repacked = heem_figure::package::write_zip(&files).unwrap();
        Box::leak(repacked.into_boxed_slice())
    }

    fn assistant_with_axolotl() -> Assistant {
        let new = NewAssistant::default_household("Heem", "scripted", "test-model");
        Assistant {
            id: AssistantId("assistant-1".to_string()),
            name: new.name,
            language: new.language,
            serves_guests: new.serves_guests,
            owner: new.owner,
            shared_with_household: new.shared_with_household,
            personality: None,
            way_of_talking: None,
            provider_name: new.provider_name,
            model_name: new.model_name,
            devices: AssistantDevices::Every,
            modules: AssistantModules::All,
            wake_phrases: Vec::new(),
            voice_id: None,
            figure: Some(ChosenFigure {
                figure_id: "axolotl".to_string(),
                choices: BTreeMap::new(),
            }),
        }
    }

    #[test]
    fn an_updated_figure_is_told_with_its_new_version_and_hash() {
        let assistants = [assistant_with_axolotl()];
        let updated_zip = axolotl_with_version("test2");
        let first = FigureCatalog::from_zips(&[AXOLOTL_ZIP]).unwrap();
        let second = FigureCatalog::from_zips(&[updated_zip]).unwrap();

        let told_first = assistant_figures(&first, &assistants).assistants;
        let told_second = assistant_figures(&second, &assistants).assistants;

        let before = told_first[0].figure.as_ref().unwrap();
        let after = told_second[0].figure.as_ref().unwrap();
        assert_eq!(before.figure_id, after.figure_id);
        assert_ne!(before.figure_version, after.figure_version);
        assert!(after.figure_version.starts_with("test2-"));
        assert_eq!(before.package_hash, package_hash(AXOLOTL_ZIP));
        assert_eq!(after.package_hash, package_hash(updated_zip));
        assert_ne!(before.package_hash, after.package_hash);
        // The new hash is served; the old one is no longer in the catalog.
        assert_eq!(
            second.by_hash(&after.package_hash).unwrap().package_bytes,
            updated_zip
        );
        assert!(second.by_hash(&before.package_hash).is_none());
    }

    #[test]
    fn the_catalog_holds_the_three_shipped_figures() {
        let catalog = FigureCatalog::shipped().unwrap();
        assert_eq!(catalog.by_figure_id.len(), 3);
        let axolotl = catalog.by_figure_id("axolotl").unwrap();
        assert_eq!(axolotl.package_hash, package_hash(AXOLOTL_ZIP));
        assert_eq!(
            catalog.by_hash(&axolotl.package_hash).unwrap().figure_id,
            "axolotl"
        );
        assert!(catalog.by_figure_id("bee").is_some());
        assert!(catalog.by_figure_id("butterfly").is_some());
    }
}

//! What the cards show while the screen is shared, kept in the device store
//! (`shared_screen_card_choices`).

use heem_core::ports::PortError;
use rusqlite::{OptionalExtension, params};

use super::{CardDetail, CardTextChoices};
use crate::storage::{DeviceStore, port_error};

pub fn read_choices(store: &DeviceStore) -> Result<CardTextChoices, PortError> {
    let kept = store
        .lock()?
        .query_row(
            "SELECT card_detail, treated_as_shared FROM shared_screen_card_choices",
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()
        .map_err(port_error)?;
    Ok(
        kept.map_or_else(CardTextChoices::default, |(detail, treated_as_shared)| {
            CardTextChoices {
                // A word this build does not know is the default, which hides.
                detail_while_shared: CardDetail::named(&detail).unwrap_or_default(),
                treated_as_shared,
            }
        }),
    )
}

pub fn write_choices(
    store: &DeviceStore,
    choices: &CardTextChoices,
    now_ms: i64,
) -> Result<(), PortError> {
    store
        .lock()?
        .execute(
            "INSERT OR REPLACE INTO shared_screen_card_choices \
             (only_row, card_detail, treated_as_shared, changed_at) VALUES (1, ?1, ?2, ?3)",
            params![
                choices.detail_while_shared.name(),
                choices.treated_as_shared,
                now_ms
            ],
        )
        .map(|_| ())
        .map_err(port_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_come_back_after_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let open = || DeviceStore::open(directory.path().join("device.sqlite")).unwrap();
        assert_eq!(read_choices(&open()).unwrap(), CardTextChoices::default());
        for detail_while_shared in CardDetail::ALL {
            let choices = CardTextChoices {
                detail_while_shared,
                treated_as_shared: true,
            };
            write_choices(&open(), &choices, 5).unwrap();
            assert_eq!(read_choices(&open()).unwrap(), choices);
        }
    }
}

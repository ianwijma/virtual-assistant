//! The people of the household, as any signed-in device reads them.

use heem_core::ports::PortError;
use heem_core::settings::SettingOwner;
use heem_protocol::ids::PersonId;
use heem_protocol::people::HouseholdMember;

use super::Identity;
use crate::settings::SqliteSettingStore;

/// The setting of a person's accent.
const ACCENT_SETTING: &str = "accent";

impl Identity {
    /// The members of the household who are not removed, oldest first, each with
    /// name, accent and whether they have a photo. The accent is the person's
    /// `accent` setting, when set.
    pub fn household_members(
        &self,
        settings: &SqliteSettingStore,
    ) -> Result<Vec<HouseholdMember>, PortError> {
        let members = self.db.with(|c| {
            let mut statement = c.prepare(
                "SELECT person_id, person_name,
                        EXISTS (SELECT 1 FROM person_photos WHERE person_photos.person_id = people.person_id)
                 FROM people WHERE removed_at IS NULL ORDER BY invited_at, rowid",
            )?;
            statement
                .query_map([], |row| {
                    Ok(HouseholdMember {
                        person: PersonId(row.get(0)?),
                        name: row.get(1)?,
                        accent: None,
                        has_photo: row.get(2)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()
        })?;
        members
            .into_iter()
            .map(|member| {
                let accent =
                    settings.value(&SettingOwner::Person(member.person.clone()), ACCENT_SETTING)?;
                Ok(HouseholdMember { accent, ..member })
            })
            .collect()
    }
}

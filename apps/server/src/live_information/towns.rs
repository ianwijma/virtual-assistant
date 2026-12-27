//! The list of towns that comes with the server, so that no service is asked where
//! a town is. From GeoNames (<https://www.geonames.org>), under CC BY 4.0, and made
//! by `scripts/make-town-list.ts`.
//!
//! The list is unpacked and read through at each lookup, which takes some tens of
//! milliseconds. Kept unpacked it would take several megabytes all the time.

use std::io::{BufRead, BufReader};

use flate2::read::GzDecoder;
use heem_core::ports::PortError;
use heem_protocol::live_information::TownSummary;

static TOWNS: &[u8] = include_bytes!("towns.tsv.gz");

/// The most towns the admin panel gets for the start of a name.
const FOUND_MOST: usize = 8;

/// A town.
#[derive(Clone, Debug, PartialEq)]
pub struct Town {
    /// What the admin panel shows of it.
    pub summary: TownSummary,
    /// In degrees, with two decimals.
    pub latitude: f64,
    /// In degrees, with two decimals.
    pub longitude: f64,
    /// An IANA name, such as `Europe/Amsterdam`.
    pub time_zone: String,
}

impl Town {
    /// The town as it is told, such as `Utrecht, NL`.
    pub fn full_name(&self) -> String {
        let summary = &self.summary;
        match &summary.region_code {
            Some(region) => format!("{}, {region}, {}", summary.town_name, summary.country_code),
            None => format!("{}, {}", summary.town_name, summary.country_code),
        }
    }
}

/// One line of the list, split in its fields.
struct Line<'a> {
    fields: [&'a str; 9],
}

impl<'a> Line<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        let mut parts = line.trim_end_matches('\n').split('\t');
        let mut fields = [""; 9];
        for field in &mut fields {
            *field = parts.next()?;
        }
        Some(Self { fields })
    }

    /// The name, then the other names.
    fn names(&self) -> impl Iterator<Item = &'a str> {
        std::iter::once(self.fields[1]).chain(self.fields[2].split('|'))
    }

    fn country(&self) -> &'a str {
        self.fields[3]
    }

    fn region(&self) -> &'a str {
        self.fields[4]
    }

    fn town(&self) -> Option<Town> {
        let [id, name, _, country, region, latitude, longitude, _, zone] = self.fields;
        Some(Town {
            summary: TownSummary {
                town_id: id.parse().ok()?,
                town_name: name.to_owned(),
                country_code: country.to_owned(),
                region_code: (!region.is_empty()).then(|| region.to_owned()),
            },
            latitude: latitude.parse().ok()?,
            longitude: longitude.parse().ok()?,
            time_zone: zone.to_owned(),
        })
    }
}

/// The first `most` towns that fit, the largest first.
fn find(most: usize, fits: impl Fn(&Line<'_>) -> bool) -> Vec<Town> {
    let mut reader = BufReader::new(GzDecoder::new(TOWNS));
    let mut text = String::new();
    let mut found = Vec::new();
    while found.len() < most {
        text.clear();
        match reader.read_line(&mut text) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => {
                tracing::error!("the list of towns cannot be read: {error}");
                break;
            }
        }
        if let Some(line) = Line::parse(&text)
            && fits(&line)
            && let Some(town) = line.town()
        {
            found.push(town);
        }
    }
    found
}

/// Run a lookup where it holds nothing else up.
async fn in_background<T: Send + 'static>(
    lookup: impl FnOnce() -> T + Send + 'static,
) -> Result<T, PortError> {
    tokio::task::spawn_blocking(lookup)
        .await
        .map_err(|_| PortError::other("the list of towns cannot be read"))
}

/// The largest town with this name in any language, and in this country when one is given.
pub async fn by_name(name: &str, country_code: Option<&str>) -> Result<Option<Town>, PortError> {
    let name = name.trim().to_lowercase();
    let country_code = country_code.map(str::to_owned);
    in_background(move || {
        find(1, |line| {
            country_code
                .as_deref()
                .is_none_or(|code| line.country().eq_ignore_ascii_case(code))
                && line.names().any(|one| one.to_lowercase() == name)
        })
        .pop()
    })
    .await
}

/// The largest towns with a name that starts like this. The letters of a country or a
/// region after a comma, such as `Springfield, AU`, leave out the towns elsewhere.
pub async fn by_name_start(name_start: &str) -> Result<Vec<Town>, PortError> {
    let (start, place) = name_start.split_once(',').unwrap_or((name_start, ""));
    let start = start.trim().to_lowercase();
    let place = place.trim().to_uppercase();
    if start.is_empty() {
        return Ok(Vec::new());
    }
    in_background(move || {
        find(FOUND_MOST, |line| {
            (line.country().starts_with(&place) || line.region().starts_with(&place))
                && line
                    .names()
                    .any(|one| one.to_lowercase().starts_with(&start))
        })
    })
    .await
}

/// The town with this number.
pub async fn by_id(town_id: u32) -> Result<Option<Town>, PortError> {
    let id = town_id.to_string();
    in_background(move || find(1, |line| line.fields[0] == id).pop()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_town_is_found_by_its_name_in_any_language() {
        let town = by_name("den haag", None).await.unwrap().unwrap();
        assert_eq!(town.full_name(), "The Hague, NL");
        assert_eq!(town.time_zone, "Europe/Amsterdam");
        assert_eq!(by_id(town.summary.town_id).await.unwrap(), Some(town));

        // The largest wins, unless a country is given.
        let largest = by_name("Utrecht", None).await.unwrap().unwrap();
        assert_eq!(largest.summary.country_code, "NL");
        let other = by_name("Utrecht", Some("za")).await.unwrap().unwrap();
        assert_eq!(other.summary.country_code, "ZA");
        assert!(by_name("Nowhereville", None).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn the_start_of_a_name_gives_the_largest_first() {
        let towns = by_name_start("utr").await.unwrap();
        assert_eq!(towns[0].summary.town_name, "Utrecht");
        assert!(towns.len() <= FOUND_MOST);
        assert!(by_name_start("  ").await.unwrap().is_empty());

        // The eight largest Springfields are all in one country.
        let australian = by_name_start("springfield, au").await.unwrap();
        assert!(
            australian
                .iter()
                .any(|town| town.full_name() == "Springfield, AU")
        );
    }
}

//! What changed, tidied from the body of a release page
//! (`scripts/release-notes.ts` writes it).

/// The first words of a change that says nothing to a person.
const SILENT_STARTS: [&str; 6] = [
    "chore(release)",
    "Record decision",
    "Record the decision",
    "Design:",
    "Plan:",
    "Tests ",
];

/// One change of a release.
#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    /// The whole bullet, with its number: what tells changes apart.
    pub bullet: String,
    /// What is shown.
    pub title: String,
}

/// The bullets under "Changes", the escapes undone and the silent ones left
/// out.
pub fn tidied_changes(body: &str) -> Vec<Change> {
    body.lines()
        .skip_while(|line| !line.starts_with("## Changes"))
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| line.trim_end().strip_prefix("- "))
        .filter_map(tidied)
        .collect()
}

fn tidied(bullet: &str) -> Option<Change> {
    let bullet = bullet.replace("&lt;", "<").replace("@<!-- -->", "@");
    let title = without_number(&bullet).to_owned();
    let says_nothing = title.is_empty()
        || SILENT_STARTS.iter().any(|start| title.starts_with(start))
        || title
            .strip_prefix("Decisions ")
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        // The line that ends a list too long for GitHub.
        || (title.starts_with("and ") && title.ends_with(" more"));
    (!says_nothing).then(|| Change {
        bullet: bullet.trim().to_owned(),
        title,
    })
}

/// The title without a trailing ` (#123)`.
fn without_number(title: &str) -> &str {
    let title = title.trim();
    title
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" (#"))
        .filter(|(_, number)| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        })
        .map_or(title, |(before, _)| before)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The body of v0.0.1-rc.7, shortened.
    const BODY: &str = "Release candidate v0.0.1-rc.7.\n\n## Downloads\n\n\
        | File | What it is |\n|---|---|\n\n## Changes since v0.0.1-rc.6\n\n\
        [Compare v0.0.1-rc.6...v0.0.1-rc.7](https://github.com/x)\n\n<details>\n\
        <summary>31 commits</summary>\n\n\
        - The server knows a web app and an admin panel (#948)\n\
        - Design: a web app in the first release, in place of the voice page (#906)\n\
        - Record decisions 2556 to 2568, of the services (#945)\n\
        - Record the decisions on the second feedback, part 3 (2451 to 2508) (#927)\n\
        - Decisions 2261 to 2325: the last critical issues (#858)\n\
        - Plan: the work packages (#12)\n\
        - Tests that look at the log ring do not see each other's lines (#923)\n\
        - Launcher and settings window: what was left after #926 (#931)\r\n\
        - Say &lt;name> to @<!-- -->robin\n\
        - chore(release): v0.0.1-rc.7 (#950)\n\
        - and 12 more\n\n</details>\n";

    #[test]
    fn only_what_says_something_to_a_person_is_left() {
        let titles: Vec<String> = tidied_changes(BODY)
            .into_iter()
            .map(|change| change.title)
            .collect();
        assert_eq!(
            titles,
            [
                "The server knows a web app and an admin panel",
                "Launcher and settings window: what was left after #926",
                "Say <name> to @robin",
            ]
        );
    }
}

//! Feedback against fakes, and once against the real GitHub.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures::executor::block_on;
use heem_core::fakes::FakeClock;
use heem_core::notifications::{FixedOffsetCalendar, MemoryDirectory};
use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Role};
use heem_core::ports::tool::ToolContext;
use heem_modules::feedback::{ReportKind, feedback_tools};
use heem_protocol::Envelope;
use heem_protocol::feedback::ReportsChanged;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{NotificationDelivered, NotificationOwner};
use serde_json::json;

use super::pictures::photo_with_hidden_facts;
use super::{
    AppReport, CreateIssueError, DeviceDetails, FeedbackError, FeedbackService, GitHubIssues,
    IssueTracker, KeepReport, LogRemoval, ReportAttachments, ReportNotifier, ReportStatus,
    SentIssue, StoredAttachment, TokenCheck,
};
use crate::db::Database;
use crate::identity::Identity;
use crate::notifications::{DeviceSender, NotificationService};
use crate::vault::Vault;

fn person(name: &str) -> PersonId {
    PersonId(name.to_owned())
}

fn device(name: &str) -> DeviceId {
    DeviceId(name.to_owned())
}

fn actor(device_name: &str, person_name: Option<&str>, role: Option<Role>) -> Actor {
    Actor {
        device: device(device_name),
        person: person_name.map(person),
        role,
    }
}

fn admin() -> Actor {
    actor("ian-phone", Some("ian"), Some(Role::Admin))
}

fn context(actor: Actor) -> ToolContext {
    ToolContext {
        actor,
        assistant: AssistantId("assistant-1".to_owned()),
        capabilities: Default::default(),
    }
}

/// Fake devices: one inbox of envelopes each.
#[derive(Default)]
struct Inboxes {
    inboxes: Mutex<HashMap<DeviceId, Vec<Envelope>>>,
}

impl DeviceSender for Inboxes {
    fn send(&self, device: &DeviceId, envelope: Envelope) {
        self.inboxes
            .lock()
            .unwrap()
            .entry(device.clone())
            .or_default()
            .push(envelope);
    }
}

impl Inboxes {
    fn delivered(&self, device_name: &str) -> Vec<NotificationDelivered> {
        self.inboxes
            .lock()
            .unwrap()
            .get(&device(device_name))
            .into_iter()
            .flatten()
            .filter_map(|envelope| envelope.decode::<NotificationDelivered>())
            .map(|decoded| decoded.unwrap())
            .collect()
    }
}

/// Facts and logs that do not come from anywhere.
struct FakeAttachments;

#[async_trait::async_trait]
impl ReportAttachments for FakeAttachments {
    async fn device_details(&self, _actor: &Actor) -> DeviceDetails {
        DeviceDetails {
            app_version: Some("1.0.0".to_owned()),
            platform: Some("linux".to_owned()),
            device_type: Some("Tablet".to_owned()),
            app_log_lines: vec!["spoken line".to_owned()],
        }
    }

    fn server_log_lines(&self) -> Vec<String> {
        vec!["line one".to_owned(), "line two".to_owned()]
    }
}

/// Stores the report and tells nobody.
struct NoNotifier(Database);

impl ReportNotifier for NoNotifier {
    fn report_filed(
        &self,
        _title: &str,
        _body: &str,
        _report_key: &str,
        keep: &mut KeepReport<'_>,
    ) -> Result<(), PortError> {
        self.0.with(|connection| {
            let transaction = connection.transaction()?;
            keep(&transaction)?;
            transaction.commit()
        })
    }

    fn reports_changed(&self) {}
}

#[derive(Default)]
struct RecordingTracker {
    created: Mutex<Vec<(String, String, String, String)>>,
    fail: Mutex<bool>,
    /// The issue may be made, but the answer is lost.
    lose_answer: Mutex<bool>,
    /// The token may not write files.
    refuse_pictures: Mutex<bool>,
    /// Everyone can open the repository.
    is_public: Mutex<bool>,
    pictures: Mutex<Vec<Vec<u8>>>,
    /// The text of the issue after each edit.
    edited: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl IssueTracker for RecordingTracker {
    async fn is_private(&self, _repository: &str, _token: &str) -> Result<bool, PortError> {
        Ok(!*self.is_public.lock().unwrap())
    }

    async fn issue_text(
        &self,
        _repository: &str,
        _token: &str,
        _issue_number: u64,
    ) -> Result<String, PortError> {
        let edited = self.edited.lock().unwrap().last().cloned();
        Ok(edited.unwrap_or_else(|| self.created.lock().unwrap().last().unwrap().3.clone()))
    }

    async fn store_pictures(
        &self,
        _repository: &str,
        _token: &str,
        issue_number: u64,
        jpegs: &[Vec<u8>],
    ) -> Result<Vec<String>, PortError> {
        if *self.refuse_pictures.lock().unwrap() {
            return Err(PortError::other("GitHub said 403"));
        }
        self.pictures.lock().unwrap().extend_from_slice(jpegs);
        Ok((0..jpegs.len())
            .map(|position| format!("https://github.com/{issue_number}/{position}"))
            .collect())
    }

    async fn edit_issue(
        &self,
        _repository: &str,
        _token: &str,
        _issue_number: u64,
        body: &str,
    ) -> Result<(), PortError> {
        self.edited.lock().unwrap().push(body.to_owned());
        Ok(())
    }

    async fn check_token(&self, _repository: &str, token: &str) -> TokenCheck {
        let login = "ian".to_owned();
        match token {
            "expired" => TokenCheck::NotAccepted,
            "no-rights" => TokenCheck::LacksRight { login },
            _ => TokenCheck::Works { login },
        }
    }

    async fn create_issue(
        &self,
        repository: &str,
        token: &str,
        title: &str,
        body: &str,
    ) -> Result<SentIssue, CreateIssueError> {
        if *self.fail.lock().unwrap() {
            return Err(CreateIssueError::NotCreated(PortError::unavailable(
                "no internet",
            )));
        }
        if *self.lose_answer.lock().unwrap() {
            return Err(CreateIssueError::Unknown(PortError::unavailable(
                "no answer",
            )));
        }
        self.created.lock().unwrap().push((
            repository.to_owned(),
            token.to_owned(),
            title.to_owned(),
            body.to_owned(),
        ));
        Ok(SentIssue {
            number: 7,
            url: "https://github.com/x/y/issues/7".to_owned(),
        })
    }
}

/// A member called sam, as the identity tables have it. Person ids are random.
fn sam(db: &Database) -> Actor {
    let identity = Identity::new(db.clone(), Arc::new(FakeClock::new(Timestamp(1_000_000))));
    let person = identity
        .invite_person("sam@example.org", heem_protocol::people::Role::Member)
        .unwrap();
    Actor {
        device: device("sam-phone"),
        person: Some(person.id),
        role: Some(Role::Member),
    }
}

fn service(
    db: Database,
    notifier: Arc<dyn ReportNotifier>,
    tracker: Arc<dyn IssueTracker>,
    directory: &tempfile::TempDir,
) -> FeedbackService {
    FeedbackService::new(
        db,
        Arc::new(FakeClock::new(Timestamp(1_000_000))),
        Arc::new(FakeAttachments),
        notifier,
        Vault::open(directory.path().join("vault.json")).unwrap(),
        tracker,
        directory.path(),
    )
}

#[test]
fn filed_report_reaches_every_admin() {
    let directory = MemoryDirectory::new()
        .add_person(person("ian"), "Ian", true)
        .add_person(person("ana"), "Ana", true)
        .add_person(person("sam"), "Sam", false)
        .add_device(
            device("ian-phone"),
            "Ian's phone",
            Some(person("ian")),
            true,
        )
        .add_device(
            device("ana-phone"),
            "Ana's phone",
            Some(person("ana")),
            true,
        )
        .add_device(
            device("sam-phone"),
            "Sam's phone",
            Some(person("sam")),
            true,
        );
    let db = Database::open_in_memory().unwrap();
    let inboxes = Arc::new(Inboxes::default());
    let notifications = Arc::new(
        NotificationService::new(
            db.clone(),
            Arc::new(FakeClock::new(Timestamp(1_000_000))),
            Arc::new(directory),
            Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
            inboxes.clone(),
        )
        .unwrap(),
    );
    for name in ["ian-phone", "ana-phone", "sam-phone"] {
        notifications.device_connected(&device(name));
    }
    let vault_dir = tempfile::tempdir().unwrap();
    let feedback = Arc::new(service(
        db,
        notifications,
        Arc::new(RecordingTracker::default()),
        &vault_dir,
    ));

    let tools = feedback_tools(feedback.clone());
    let tool = tools
        .iter()
        .find(|tool| tool.spec().name == "feedback.report_bug")
        .unwrap();
    let guest = context(actor("tablet", None, None));
    let result = block_on(tool.call(
        &guest,
        json!({ "title": "Lights", "words": "They stay on" }),
    ))
    .unwrap();
    assert_eq!(result["status"], "waiting_for_review");

    for admin_phone in ["ian-phone", "ana-phone"] {
        let delivered = inboxes.delivered(admin_phone);
        assert_eq!(delivered.len(), 1, "{admin_phone}");
        let notification = &delivered[0].notification;
        assert_eq!(notification.owner, NotificationOwner::Household);
        assert_eq!(notification.title, "Bug report from a guest");
        assert_eq!(notification.body, "Lights");
    }
    assert!(inboxes.delivered("sam-phone").is_empty());

    let stored = feedback.reports(&admin()).unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].status, ReportStatus::WaitingForReview);
}

#[test]
fn report_from_app_keeps_facts_and_both_log_sets() {
    let directory = MemoryDirectory::new()
        .add_person(person("ian"), "Ian", true)
        .add_person(person("ana"), "Ana", true)
        .add_device(
            device("ian-phone"),
            "Ian's phone",
            Some(person("ian")),
            true,
        )
        .add_device(
            device("ana-phone"),
            "Ana's phone",
            Some(person("ana")),
            true,
        );
    let db = Database::open_in_memory().unwrap();
    let inboxes = Arc::new(Inboxes::default());
    let notifications = Arc::new(
        NotificationService::new(
            db.clone(),
            Arc::new(FakeClock::new(Timestamp(1_000_000))),
            Arc::new(directory),
            Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
            inboxes.clone(),
        )
        .unwrap(),
    );
    for name in ["ian-phone", "ana-phone"] {
        notifications.device_connected(&device(name));
    }
    let vault_dir = tempfile::tempdir().unwrap();
    let feedback = service(
        db,
        notifications,
        Arc::new(RecordingTracker::default()),
        &vault_dir,
    );

    let report = |words: &str| AppReport {
        device_report_key: "one-report".to_owned(),
        kind: ReportKind::BugReport,
        words: words.to_owned(),
        app_version: "1.2.3".to_owned(),
        platform: "linux".to_owned(),
        device_type: "Desktop".to_owned(),
        app_log_lines: vec!["app line one".to_owned(), "app line two".to_owned()],
        pictures: Vec::new(),
    };
    let guest = actor("tablet", None, None);
    assert!(matches!(
        feedback.file_from_app(&guest, report("  \n ")),
        Err(FeedbackError::NoWords)
    ));
    let key = feedback
        .file_from_app(&guest, report("\nThe lights stay on\nand more"))
        .unwrap();

    for admin_phone in ["ian-phone", "ana-phone"] {
        let delivered = inboxes.delivered(admin_phone);
        assert_eq!(delivered.len(), 1, "{admin_phone}");
        assert_eq!(delivered[0].notification.body, "The lights stay on");
        // An open list of reports is told to read again.
        let sent = inboxes.inboxes.lock().unwrap();
        let sent = &sent[&device(admin_phone)];
        assert!(sent.iter().any(|envelope| envelope.is::<ReportsChanged>()));
    }
    let preview = feedback.preview(&key.0, &admin()).unwrap();
    assert_eq!(preview.title, "The lights stay on");
    for expected in [
        "App version: 1.2.3",
        "Platform: linux",
        "Bug | Desktop | From a guest",
        "[app] app line one",
        "[app] app line two",
        "[server] line one",
        "[server] line two",
    ] {
        assert!(preview.body.contains(expected), "{expected}");
    }
}

#[test]
fn a_report_whose_notification_cannot_be_stored_is_not_kept() {
    let directory = MemoryDirectory::new()
        .add_person(person("ian"), "Ian", true)
        .add_device(
            device("ian-phone"),
            "Ian's phone",
            Some(person("ian")),
            true,
        );
    let db = Database::open_in_memory().unwrap();
    let inboxes = Arc::new(Inboxes::default());
    let notifications = Arc::new(
        NotificationService::new(
            db.clone(),
            Arc::new(FakeClock::new(Timestamp(1_000_000))),
            Arc::new(directory),
            Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
            inboxes.clone(),
        )
        .unwrap(),
    );
    notifications.device_connected(&device("ian-phone"));
    let vault_dir = tempfile::tempdir().unwrap();
    let feedback = service(
        db.clone(),
        notifications,
        Arc::new(RecordingTracker::default()),
        &vault_dir,
    );
    let run = |statement: &str| {
        db.with(|connection| connection.execute_batch(statement))
            .unwrap();
    };
    let report = || AppReport {
        device_report_key: "one-report".to_owned(),
        kind: ReportKind::BugReport,
        words: "The lights stay on".to_owned(),
        app_version: "1.2.3".to_owned(),
        platform: "linux".to_owned(),
        device_type: "Desktop".to_owned(),
        app_log_lines: Vec::new(),
        pictures: Vec::new(),
    };
    let guest = actor("tablet", None, None);

    run(
        "CREATE TRIGGER no_notifications BEFORE INSERT ON notifications \
         BEGIN SELECT RAISE(ABORT, 'no'); END",
    );
    assert!(feedback.file_from_app(&guest, report()).is_err());
    assert!(feedback.reports(&admin()).unwrap().is_empty());
    assert!(inboxes.delivered("ian-phone").is_empty());

    // The resend files it afresh, and one more resend tells nobody.
    run("DROP TRIGGER no_notifications");
    let key = feedback.file_from_app(&guest, report()).unwrap();
    assert_eq!(feedback.file_from_app(&guest, report()).unwrap(), key);
    assert_eq!(feedback.reports(&admin()).unwrap().len(), 1);
    assert_eq!(inboxes.delivered("ian-phone").len(), 1);
}

/// File a report through the module tool, and return its key.
fn file_through_tool(feedback: &Arc<FeedbackService>, filer: &Actor, title: &str) -> String {
    let tools = feedback_tools(feedback.clone());
    let tool = tools
        .iter()
        .find(|tool| tool.spec().name == "feedback.report_bug")
        .unwrap();
    let member = context(filer.clone());
    let result =
        block_on(tool.call(&member, json!({ "title": title, "words": "It breaks." }))).unwrap();
    result["report_key"].as_str().unwrap().to_owned()
}

/// The positions of the first fact and the server's first log line.
fn first_positions(feedback: &FeedbackService, key: &str) -> (i64, i64) {
    let report = feedback.report(key, &admin()).unwrap().unwrap();
    let position_of = |wanted_fact: bool| {
        report
            .attachments
            .iter()
            .find(|attachment: &&StoredAttachment| match &attachment.content {
                super::AttachmentContent::Fact { .. } => wanted_fact,
                super::AttachmentContent::LogLine(line) => {
                    !wanted_fact && line.starts_with("[server]")
                }
            })
            .unwrap()
            .position
    };
    (position_of(true), position_of(false))
}

#[test]
fn send_creates_issue_equal_to_preview() {
    let tracker = Arc::new(RecordingTracker::default());
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        tracker.clone(),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");

    let (fact, log) = first_positions(&feedback, &key);
    feedback
        .remove_attachment(&key, revision_of(&feedback, &key), fact, &admin())
        .unwrap();
    feedback
        .remove_attachment(&key, revision_of(&feedback, &key), log, &admin())
        .unwrap();
    let preview = feedback.preview(&key, &admin()).unwrap();
    assert_eq!(preview.repository, "ianwijma/virtual-assistant-feedback");
    assert!(!preview.body.contains("App version"));
    assert!(preview.body.contains("| From a member\n"));
    assert!(!preview.body.contains("sam@"));
    assert!(!preview.body.contains(&sam.person.as_ref().unwrap().0));
    assert!(!preview.body.contains("sam-phone"));
    assert!(
        preview
            .body
            .starts_with("```\nBug | Tablet | From a member\n```\n")
    );
    assert!(preview.body.contains("Platform: linux"));
    assert!(!preview.body.contains("line one"));
    assert!(preview.body.contains("line two"));
    let revision = preview.review_revision;

    // No token: refused, and the report still waits.
    assert!(matches!(
        block_on(feedback.send(&key, revision, &preview.repository, &admin())),
        Err(FeedbackError::NoGitHubToken)
    ));
    // A member may not send.
    let member = actor("sam-phone", Some("sam"), Some(Role::Member));
    assert!(matches!(
        block_on(feedback.send(&key, revision, &preview.repository, &member)),
        Err(FeedbackError::NotAnAdmin)
    ));

    block_on(feedback.set_github_token(&admin(), "test-token")).unwrap();
    // A token that cannot be used is refused, and the one there is stays.
    assert!(matches!(
        block_on(feedback.set_github_token(&admin(), "expired")),
        Err(FeedbackError::TokenNotAccepted)
    ));
    assert!(matches!(
        block_on(feedback.set_github_token(&admin(), "no-rights")),
        Err(FeedbackError::TokenLacksRight)
    ));
    // A stale revision is refused, and nothing is created.
    assert!(matches!(
        block_on(feedback.send(&key, revision - 1, &preview.repository, &admin())),
        Err(FeedbackError::ReportChanged)
    ));
    // A repository other than the one the preview showed is refused too.
    assert!(matches!(
        block_on(feedback.send(&key, revision, "someone/else", &admin())),
        Err(FeedbackError::ReportChanged)
    ));
    // A tracker error leaves the report waiting.
    *tracker.fail.lock().unwrap() = true;
    assert!(matches!(
        block_on(feedback.send(&key, revision, &preview.repository, &admin())),
        Err(FeedbackError::Tracker(_))
    ));
    assert_eq!(
        feedback.report(&key, &admin()).unwrap().unwrap().status,
        ReportStatus::WaitingForReview
    );
    *tracker.fail.lock().unwrap() = false;

    let sent = block_on(feedback.send(&key, revision, &preview.repository, &admin())).unwrap();
    assert_eq!((sent.issue.number, sent.pictures_problem), (7, None));
    assert_eq!(
        *tracker.created.lock().unwrap(),
        vec![(
            preview.repository.clone(),
            "test-token".to_owned(),
            preview.title.clone(),
            preview.body.clone()
        )]
    );
    assert_eq!(
        feedback.report(&key, &admin()).unwrap().unwrap().status,
        ReportStatus::Sent
    );
    assert!(matches!(
        block_on(feedback.send(&key, revision, &preview.repository, &admin())),
        Err(FeedbackError::AlreadySent)
    ));
    assert_eq!(tracker.created.lock().unwrap().len(), 1);
    // A sent report can no longer be edited.
    let (fact, _) = first_positions(&feedback, &key);
    let sent_revision = revision_of(&feedback, &key);
    assert!(
        feedback
            .remove_attachment(&key, sent_revision, fact, &admin())
            .is_err()
    );
    assert!(
        feedback
            .undo_removal(&key, sent_revision, fact, &admin())
            .is_err()
    );
}

fn revision_of(feedback: &FeedbackService, key: &str) -> i64 {
    feedback
        .report(key, &admin())
        .unwrap()
        .unwrap()
        .review_revision
}

#[test]
fn a_change_from_an_older_preview_changes_nothing() {
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        Arc::new(RecordingTracker::default()),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    let (_, log) = first_positions(&feedback, &key);

    // One admin removes a line, then another removes all of them.
    feedback
        .remove_attachment(&key, revision_of(&feedback, &key), log, &admin())
        .unwrap();
    let shown_to_the_first = revision_of(&feedback, &key);
    feedback
        .remove_all_logs(&key, shown_to_the_first, &admin())
        .unwrap();

    // The first one's Undo is late: nothing comes back.
    assert!(matches!(
        feedback.undo_removal(&key, shown_to_the_first, log, &admin()),
        Err(FeedbackError::ReportChanged)
    ));
    assert!(matches!(
        feedback.undo_remove_all_logs(&key, shown_to_the_first, &admin()),
        Err(FeedbackError::ReportChanged)
    ));
    let body = feedback.preview(&key, &admin()).unwrap().body;
    assert!(!body.contains("line one") && !body.contains("line two"));
}

#[test]
fn a_spoken_report_has_the_facts_and_lines_of_its_device() {
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        Arc::new(RecordingTracker::default()),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    let body = feedback.preview(&key, &admin()).unwrap().body;
    let server_version = format!("Server version: {}", crate::update::running_version());
    for expected in [
        "App version: 1.0.0",
        "Platform: linux",
        "Device: Tablet",
        &server_version,
        "[app] spoken line",
        "[server] line one",
    ] {
        assert!(body.contains(expected), "{expected}");
    }
}

#[tokio::test]
async fn only_the_pictures_an_admin_left_in_go_into_the_issue() {
    let tracker = Arc::new(RecordingTracker::default());
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let start = || {
        service(
            db.clone(),
            Arc::new(NoNotifier(db.clone())),
            tracker.clone(),
            &vault_dir,
        )
    };
    let feedback = start();
    let file = |device_report_key: &str| {
        let photo = STANDARD.encode(photo_with_hidden_facts());
        let report = AppReport {
            device_report_key: device_report_key.to_owned(),
            kind: ReportKind::BugReport,
            words: "It looks odd.".to_owned(),
            app_version: String::new(),
            platform: String::new(),
            device_type: String::new(),
            app_log_lines: Vec::new(),
            pictures: super::clean_pictures(&[photo.clone(), photo]).ok().unwrap(),
        };
        feedback.file_from_app(&sam, report).unwrap().0
    };
    let files = || std::fs::read_dir(vault_dir.path().join("feedback-pictures")).unwrap();
    let key = file("one");
    // The same report again leaves no files behind.
    assert_eq!(file("one"), key);
    assert_eq!(files().count(), 2);
    assert!(matches!(
        feedback.picture(&key, 0, &sam),
        Err(FeedbackError::NotAnAdmin)
    ));
    let kept = feedback.picture(&key, 1, &admin()).unwrap();

    feedback.set_github_token(&admin(), "token").await.unwrap();
    let send = async |key: &str| {
        let preview = feedback.preview(key, &admin()).unwrap();
        let sent = feedback
            .send(key, preview.review_revision, &preview.repository, &admin())
            .await;
        sent.unwrap()
    };
    let shown = revision_of(&feedback, &key);
    feedback
        .set_picture_removed(&key, shown, 0, true, &admin())
        .unwrap();
    assert!(matches!(
        feedback.set_picture_removed(&key, shown, 0, false, &admin()),
        Err(FeedbackError::ReportChanged)
    ));
    assert_eq!(send(&key).await.pictures_problem, None);
    assert_eq!(*tracker.pictures.lock().unwrap(), [kept]);
    let text = tracker.edited.lock().unwrap().pop().unwrap();
    assert!(text.ends_with("## Pictures\n\n![Picture 1](https://github.com/7/0)\n"));

    // The issue stays when its pictures cannot be stored, and says so.
    let set = |flag: &Mutex<bool>, on: bool| *flag.lock().unwrap() = on;
    let issue_text = || block_on(tracker.issue_text("", "", 7)).unwrap();
    let is_missing = |feedback: &FeedbackService, key: &str| {
        let reports = feedback.reports(&admin()).unwrap();
        let report = reports.iter().find(|one| one.report_key == key).unwrap();
        report.is_missing_pictures
    };
    set(&tracker.refuse_pictures, true);
    let two = file("two");
    let problem = send(&two).await.pictures_problem;
    assert_eq!(problem.as_deref(), Some("GitHub said 403"));
    assert!(issue_text().ends_with("The Heem server still has them.\n"));
    assert!(is_missing(&feedback, &two) && !is_missing(&feedback, &key));
    let review = feedback.review(&two, &admin()).unwrap();
    assert_eq!(review.pictures_problem, problem);

    // Another try, but not into a repository that everyone can open.
    set(&tracker.refuse_pictures, false);
    set(&tracker.is_public, true);
    let stored = tracker.pictures.lock().unwrap().len();
    let again = feedback.add_pictures_again(&two, &admin()).await.unwrap();
    assert!(again.pictures_problem.unwrap().contains("is not private"));
    assert_eq!(tracker.pictures.lock().unwrap().len(), stored);

    // The next try puts them where the line was, and leaves the rest alone.
    set(&tracker.is_public, false);
    let changed = issue_text().replace("It looks odd.", "It looks odd. Seen by me too.");
    tracker.edited.lock().unwrap().push(changed);
    let again = feedback.add_pictures_again(&two, &admin()).await.unwrap();
    assert_eq!((again.issue.number, again.pictures_problem), (7, None));
    let text = issue_text();
    assert!(text.contains("Seen by me too."));
    assert!(text.contains("![Picture 2]") && !text.contains("still has them"));
    assert!(!is_missing(&feedback, &two));
    assert!(matches!(
        feedback.add_pictures_again(&two, &admin()).await,
        Err(FeedbackError::AlreadySent)
    ));

    // A stop while they are added counts as failed, and an admin can leave it so.
    let running = super::store::PictureUpload::Running;
    super::SqliteFeedbackStore::new(db.clone())
        .set_picture_upload(&two, &running, 0)
        .unwrap();
    let lost = vault_dir.path().join("feedback-pictures/lost.jpg");
    std::fs::write(&lost, "of no report").unwrap();
    let count = files().count();
    let restarted = start();
    assert!(!lost.exists());
    assert_eq!(files().count(), count - 1);
    assert!(is_missing(&restarted, &two));
    // The pictures are in the issue already: it is not changed again.
    let edits = tracker.edited.lock().unwrap().len();
    let again = restarted.add_pictures_again(&two, &admin()).await.unwrap();
    assert_eq!(again.pictures_problem, None);
    assert_eq!(tracker.edited.lock().unwrap().len(), edits);

    set(&tracker.refuse_pictures, true);
    let three = file("three");
    assert!(send(&three).await.pictures_problem.is_some());
    let already_sent = |done| matches!(done, Err(FeedbackError::AlreadySent));
    // An old page on which the report still waits: marking it leaves the pictures.
    assert!(already_sent(feedback.mark_reported(&three, &admin())));
    assert!(is_missing(&feedback, &three));
    // Another admin tries again: an old page does not end that.
    let store = super::SqliteFeedbackStore::new(db.clone());
    store.set_picture_upload(&three, &running, 0).unwrap();
    assert!(already_sent(feedback.leave_pictures_out(&three, &admin())));
    let failed = super::store::PictureUpload::Failed("no answer".to_owned());
    store.set_picture_upload(&three, &failed, 0).unwrap();
    assert!(matches!(
        feedback.leave_pictures_out(&three, &sam),
        Err(FeedbackError::NotAnAdmin)
    ));
    feedback.leave_pictures_out(&three, &admin()).unwrap();
    assert!(!is_missing(&feedback, &three));
    assert!(already_sent(feedback.leave_pictures_out(&three, &admin())));
}

/// A place is given once, when the report comes in: removing one part never
/// moves another, whatever was removed before.
#[test]
fn a_removal_takes_out_the_part_at_its_place_and_no_other() {
    let tracker = Arc::new(RecordingTracker::default());
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        tracker.clone(),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    let text_of = |attachment: &StoredAttachment| match &attachment.content {
        super::AttachmentContent::Fact { label, value } => format!("- {label}: {value}\n"),
        super::AttachmentContent::LogLine(line) => format!("{line}\n"),
    };
    let parts = feedback
        .report(&key, &admin())
        .unwrap()
        .unwrap()
        .attachments;
    let (removed, kept): (Vec<_>, Vec<_>) = parts.iter().partition(|part| part.position % 2 == 0);
    for part in &removed {
        let revision = revision_of(&feedback, &key);
        feedback
            .remove_attachment(&key, revision, part.position, &admin())
            .unwrap();
    }
    let preview = feedback.preview(&key, &admin()).unwrap();
    block_on(feedback.set_github_token(&admin(), "test-token")).unwrap();
    let (revision, repository) = (preview.review_revision, &preview.repository);
    block_on(feedback.send(&key, revision, repository, &admin())).unwrap();
    let created = tracker.created.lock().unwrap();
    let sent = &created[0].3;
    assert_eq!(*sent, preview.body);
    assert!(removed.iter().all(|part| !sent.contains(&text_of(part))));
    assert!(kept.iter().all(|part| sent.contains(&text_of(part))));
}

#[test]
fn an_admins_edit_goes_into_the_issue_and_the_persons_words_are_kept() {
    let tracker = Arc::new(RecordingTracker::default());
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db.clone())),
        tracker.clone(),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    let shown = revision_of(&feedback, &key);
    let edit = |revision, title: &str, words: &str, by: &Actor| {
        feedback.edit_text(&key, revision, title, words, by)
    };
    assert!(matches!(
        edit(shown, "Lamp", "It blinks.", &sam),
        Err(FeedbackError::NotAnAdmin)
    ));
    assert!(matches!(
        edit(shown, "  ", "It blinks.", &admin()),
        Err(FeedbackError::NoWords)
    ));
    // Every `@` gets an invisible break, so this title is too long for GitHub.
    assert!(matches!(
        edit(shown, &"@".repeat(200), "It blinks.", &admin()),
        Err(FeedbackError::TitleTooLong)
    ));
    edit(shown, "Lamp", "It blinks.", &admin()).unwrap();
    assert!(matches!(
        edit(shown, "Late", "Too late.", &admin()),
        Err(FeedbackError::ReportChanged)
    ));
    edit(shown + 1, "Lamp blinks", "All night.", &admin()).unwrap();

    assert_eq!(feedback.reports(&admin()).unwrap()[0].title, "Lamp blinks");
    let preview = feedback.preview(&key, &admin()).unwrap();
    block_on(feedback.set_github_token(&admin(), "test-token")).unwrap();
    block_on(feedback.send(&key, preview.review_revision, &preview.repository, &admin())).unwrap();
    let created = tracker.created.lock().unwrap();
    assert_eq!(created[0].2, "Lamp blinks");
    assert!(created[0].3.contains("All night."));
    assert!(!created[0].3.contains("It breaks."));
    let written: String = db
        .with(|connection| {
            connection.query_row("SELECT words FROM feedback_reports", [], |row| row.get(0))
        })
        .unwrap();
    assert_eq!(written, "It breaks.");
}

#[test]
fn only_an_admin_may_undo_or_preview() {
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        Arc::new(RecordingTracker::default()),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    let (fact, _) = first_positions(&feedback, &key);
    feedback
        .remove_attachment(&key, revision_of(&feedback, &key), fact, &admin())
        .unwrap();

    assert!(matches!(
        feedback.undo_removal(&key, revision_of(&feedback, &key), fact, &sam),
        Err(FeedbackError::NotAnAdmin)
    ));
    assert!(matches!(
        feedback.preview(&key, &sam),
        Err(FeedbackError::NotAnAdmin)
    ));
}

#[test]
fn remove_all_logs_is_undone_in_one_step() {
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        Arc::new(RecordingTracker::default()),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    let before = feedback.preview(&key, &admin()).unwrap();
    assert!(before.body.contains("line one"));

    feedback
        .remove_all_logs(&key, before.review_revision, &admin())
        .unwrap();
    let removed = feedback.preview(&key, &admin()).unwrap();
    assert!(!removed.body.contains("line one"));
    assert!(removed.review_revision > before.review_revision);

    feedback
        .undo_remove_all_logs(&key, removed.review_revision, &admin())
        .unwrap();
    let restored = feedback.preview(&key, &admin()).unwrap();
    assert!(restored.body.contains("line one") && restored.body.contains("line two"));
    assert!(restored.review_revision > removed.review_revision);
}

#[test]
fn undo_remove_all_logs_keeps_a_line_removed_earlier() {
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        Arc::new(RecordingTracker::default()),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    let (_, log) = first_positions(&feedback, &key);
    // "line one" is removed on its own first, as it may hold a secret.
    feedback
        .remove_attachment(&key, revision_of(&feedback, &key), log, &admin())
        .unwrap();
    feedback
        .remove_all_logs(&key, revision_of(&feedback, &key), &admin())
        .unwrap();
    // The last step is the one an undo takes back.
    let last_step = || feedback.review(&key, &admin()).unwrap().log_undo;
    assert_eq!(last_step(), Some(LogRemoval::AllLogs));
    feedback
        .undo_remove_all_logs(&key, revision_of(&feedback, &key), &admin())
        .unwrap();

    let body = feedback.preview(&key, &admin()).unwrap().body;
    assert!(!body.contains("line one"));
    assert!(body.contains("line two"));
    assert_eq!(last_step(), Some(LogRemoval::OneLine(log)));
}

#[test]
fn a_send_with_a_lost_answer_is_not_sent_again() {
    let tracker = Arc::new(RecordingTracker::default());
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        tracker.clone(),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    block_on(feedback.set_github_token(&admin(), "test-token")).unwrap();
    let preview = feedback.preview(&key, &admin()).unwrap();
    let send =
        || block_on(feedback.send(&key, preview.review_revision, &preview.repository, &admin()));

    *tracker.lose_answer.lock().unwrap() = true;
    assert!(matches!(send(), Err(FeedbackError::SendUncertain(_))));
    *tracker.lose_answer.lock().unwrap() = false;

    // Nothing runs any more, as after a restart: the outcome is unknown.
    assert!(feedback.review(&key, &admin()).unwrap().is_send_uncertain);
    assert!(matches!(send(), Err(FeedbackError::AlreadySent)));
    assert!(tracker.created.lock().unwrap().is_empty());
    // A report held by a send takes no change, and says so.
    assert!(matches!(
        feedback.remove_all_logs(&key, preview.review_revision, &admin()),
        Err(FeedbackError::AlreadySent)
    ));
    // The admin finds the issue on GitHub, and says so.
    feedback.mark_reported(&key, &admin()).unwrap();
    assert!(!feedback.review(&key, &admin()).unwrap().is_send_uncertain);
}

#[test]
fn a_report_filed_by_hand_is_marked_once_and_not_sent() {
    let tracker = Arc::new(RecordingTracker::default());
    let vault_dir = tempfile::tempdir().unwrap();
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        tracker.clone(),
        &vault_dir,
    ));
    let key = file_through_tool(&feedback, &sam, "Crash");
    assert!(matches!(
        feedback.mark_reported(&key, &sam),
        Err(FeedbackError::NotAnAdmin)
    ));
    assert!(matches!(
        feedback.mark_reported("other", &admin()),
        Err(FeedbackError::NotFound)
    ));
    feedback.mark_reported(&key, &admin()).unwrap();
    let review = feedback.review(&key, &admin()).unwrap();
    assert_eq!(review.report.status, ReportStatus::Sent);
    assert_eq!(review.issue_url, None);
    assert!(matches!(
        feedback.mark_reported(&key, &admin()),
        Err(FeedbackError::AlreadySent)
    ));

    block_on(feedback.set_github_token(&admin(), "test-token")).unwrap();
    let preview = review.preview;
    let sent =
        block_on(feedback.send(&key, preview.review_revision, &preview.repository, &admin()));
    assert!(matches!(sent, Err(FeedbackError::AlreadySent)));
    assert!(tracker.created.lock().unwrap().is_empty());
}

#[tokio::test]
#[ignore = "creates an issue on GitHub; needs HEEM_TEST_GITHUB_TOKEN"]
async fn live_send_creates_and_closes_a_github_issue() {
    let token = std::env::var("HEEM_TEST_GITHUB_TOKEN").expect("HEEM_TEST_GITHUB_TOKEN is set");
    let vault_dir = tempfile::tempdir().unwrap();
    let github = Arc::new(GitHubIssues::default());
    let db = Database::open_in_memory().unwrap();
    let sam = sam(&db);
    let feedback = Arc::new(service(
        db.clone(),
        Arc::new(NoNotifier(db)),
        github.clone(),
        &vault_dir,
    ));
    feedback.set_github_token(&admin(), &token).await.unwrap();
    let key = file_through_tool(&feedback, &sam, "[test] Feedback work package");

    let preview = feedback.preview(&key, &admin()).unwrap();
    let sent = feedback
        .send(&key, preview.review_revision, &preview.repository, &admin())
        .await
        .unwrap()
        .issue;
    let issue = github
        .get_issue(&preview.repository, &token, sent.number)
        .await;
    // Close first, so a failed comparison leaves no open issue behind.
    let closed = github
        .close_issue(&preview.repository, &token, sent.number)
        .await;
    let issue = issue.unwrap();
    assert_eq!(issue.title, preview.title);
    assert_eq!(issue.body.trim_end(), preview.body.trim_end());
    closed.unwrap();
    let after = github
        .get_issue(&preview.repository, &token, sent.number)
        .await
        .unwrap();
    assert_eq!(after.state, "closed");
}

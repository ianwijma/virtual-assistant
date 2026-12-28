//! Usage limits against fake companies on this machine.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use heem_core::fakes::FakeClock;
use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::usage_limits::{
    UsageAmount, UsageBalanceWarning, UsageLimit, UsageLimitsRead, UsageLimitsSettingsWrite,
    UsageLimitsState, UsageService, UsageUnit,
};
use heem_protocol::{Envelope, Message, MessageId};
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use super::companies::{Addresses, openrouter_start};
use super::notices::{Notice, NoticeLevel, Step, step_for, words};
use super::{CARTESIA_ADMIN_KEY, UsageLimitsService};
use crate::connection::{Command, Registry};
use crate::db::Database;
use crate::vault::Vault;
use crate::vendor_tools::VendorTools;
use crate::vendor_tools::install::HttpReleaseSource;

/// 28 December 2026, 12:00 UTC.
const NOW: i64 = 1_798_459_200_000;
const HOUR_MS: i64 = 60 * 60 * 1000;
/// The title that makes the next post to the admins fail.
const FAILS: &str = "fails";

#[derive(Clone)]
struct Fake {
    characters_used: Arc<Mutex<u32>>,
    dollars_left: Arc<Mutex<f64>>,
    is_down: Arc<Mutex<bool>>,
}

impl Fake {
    fn answer(&self, is_allowed: bool, body: Value) -> Response {
        if *self.is_down.lock().unwrap() {
            StatusCode::BAD_GATEWAY.into_response()
        } else if is_allowed {
            body.to_string().into_response()
        } else {
            StatusCode::FORBIDDEN.into_response()
        }
    }
}

fn is(headers: &HeaderMap, name: &str, value: &str) -> bool {
    headers.get(name).is_some_and(|sent| sent == value)
}

async fn subscription(State(fake): State<Fake>, headers: HeaderMap) -> Response {
    let used = *fake.characters_used.lock().unwrap();
    fake.answer(
        is(&headers, "xi-api-key", "eleven"),
        json!({
            "tier": "creator",
            "character_count": used,
            "character_limit": 100_000,
            "next_character_count_reset_unix": NOW / 1000 + 4 * 3600,
        }),
    )
}

async fn projects(State(fake): State<Fake>, headers: HeaderMap) -> Response {
    fake.answer(
        is(&headers, "authorization", "Token deep"),
        json!({"projects": [{"project_id": "p-1", "name": "Home"}]}),
    )
}

async fn balances(State(fake): State<Fake>) -> Response {
    let left = *fake.dollars_left.lock().unwrap();
    fake.answer(
        true,
        json!({"balances": [
            {"balance_id": "a", "amount": left, "units": "usd"},
            {"balance_id": "b", "amount": 3.0, "units": "hour"},
        ]}),
    )
}

async fn balance(State(fake): State<Fake>, headers: HeaderMap) -> Response {
    let is_allowed = is(&headers, "authorization", "Bearer admin")
        && is(&headers, "cartesia-version", "2026-08-14");
    fake.answer(
        is_allowed,
        json!({"remaining_credits": 91_500, "remaining_agent_cents": 0, "as_of": "2026-12-28T12:00:00Z"}),
    )
}

async fn key(State(fake): State<Fake>, headers: HeaderMap) -> Response {
    fake.answer(
        is(&headers, "authorization", "Bearer router"),
        json!({"data": {"limit": 20.0, "limit_remaining": 14.0, "limit_reset": "monthly", "usage": 80.0}}),
    )
}

struct World {
    service: Arc<UsageLimitsService>,
    fake: Fake,
    clock: Arc<FakeClock>,
    vault: Vault,
    database: Database,
    told: Arc<Mutex<Vec<(String, String)>>>,
    replies: UnboundedReceiver<Command>,
    _dir: tempfile::TempDir,
}

/// The service over `database`, as after a start of the server.
fn service_over(
    database: &Database,
    vault: &Vault,
    clock: &Arc<FakeClock>,
    registry: Arc<Registry>,
    told: &Arc<Mutex<Vec<(String, String)>>>,
    base_url: &str,
    dir: &std::path::Path,
) -> Arc<UsageLimitsService> {
    let vendor_tools = Arc::new(VendorTools::new(
        database.clone(),
        registry.clone(),
        clock.clone(),
        Arc::new(HttpReleaseSource::new()),
        dir.to_path_buf(),
    ));
    let told = told.clone();
    let stored_in = database.clone();
    let mut service = UsageLimitsService::new(
        database.clone(),
        vault.clone(),
        vendor_tools,
        registry,
        clock.clone(),
        || "Europe/Amsterdam".to_owned(),
        move |title, text, mark_told| {
            let mut told = told.lock().unwrap();
            // A test fills it with this to make the next post fail.
            if told.last().is_some_and(|(title, _)| title == FAILS) {
                told.pop();
                return Err(PortError::other("the notifications could not be saved"));
            }
            stored_in.with(|connection| {
                let transaction = connection.transaction()?;
                mark_told(&transaction)?;
                transaction.commit()
            })?;
            told.push((title.to_owned(), text.to_owned()));
            Ok(())
        },
    );
    service.addresses = Addresses {
        openrouter: base_url.to_owned(),
        elevenlabs: base_url.to_owned(),
        cartesia: base_url.to_owned(),
        deepgram: base_url.to_owned(),
    };
    Arc::new(service)
}

async fn world() -> (World, String) {
    let fake = Fake {
        characters_used: Arc::new(Mutex::new(62_300)),
        dollars_left: Arc::new(Mutex::new(41.2)),
        is_down: Arc::default(),
    };
    let app = Router::new()
        .route("/v1/user/subscription", get(subscription))
        .route("/v1/projects", get(projects))
        .route("/v1/projects/p-1/balances", get(balances))
        .route("/balance", get(balance))
        .route("/api/v1/key", get(key))
        .with_state(fake.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path().join("vault.json")).unwrap();
    let registry = Arc::new(Registry::new());
    let (commands, replies) = unbounded_channel();
    let connection = registry.register(commands);
    registry.set_device(connection, DeviceId("panel".into()));
    let clock = Arc::new(FakeClock::new(Timestamp(NOW)));
    let database = Database::open_in_memory().unwrap();
    let told = Arc::default();
    let service = service_over(
        &database,
        &vault,
        &clock,
        registry,
        &told,
        &base_url,
        dir.path(),
    );
    let world = World {
        service,
        fake,
        clock,
        vault,
        database,
        told,
        replies,
        _dir: dir,
    };
    (world, base_url)
}

impl World {
    fn send<M: Message>(&mut self, role: Role, message: &M) -> Envelope {
        let actor = Actor {
            device: DeviceId("panel".into()),
            person: Some(PersonId("ann".into())),
            role: Some(role),
        };
        let envelope = Envelope::new(MessageId(1), message).unwrap();
        assert!(self.service.handle(&actor, &envelope));
        match self.replies.try_recv().unwrap() {
            Command::Send(reply) => reply,
            _ => panic!("not a reply"),
        }
    }

    fn told(&self) -> Vec<(String, String)> {
        std::mem::take(&mut self.told.lock().unwrap())
    }
}

#[tokio::test]
async fn each_service_shows_only_what_it_tells() {
    let (mut world, _) = world().await;
    let denied = world.send(Role::Member, &UsageLimitsRead {});
    assert_eq!(denied.kind, "permission.denied");

    for (name, key) in [
        ("elevenlabs_api_key", "eleven"),
        ("deepgram_api_key", "deep"),
        ("openrouter_api_key", "router"),
        ("cartesia_api_key", "voice"),
    ] {
        world.vault.set(name, key).unwrap();
    }
    world.service.ask_all().await;
    let state: UsageLimitsState = world
        .send(Role::Admin, &UsageLimitsRead {})
        .decode()
        .unwrap()
        .unwrap();
    assert!(!state.is_asking);
    assert_eq!(state.warn_at_percent, Some(80));
    let names: Vec<_> = state.services.iter().map(|one| one.service_name).collect();
    // Nobody is signed in to Claude Code and Codex, so they are not there.
    assert_eq!(
        names,
        [
            UsageService::OpenRouter,
            UsageService::ElevenLabs,
            UsageService::Cartesia,
            UsageService::Deepgram
        ]
    );
    let amounts: Vec<_> = state
        .services
        .iter()
        .map(|one| one.limits.first().map(|limit| limit.amount))
        .collect();
    assert_eq!(
        amounts,
        [
            Some(UsageAmount::OutOf {
                used_amount: 6.0,
                limit_amount: 20.0,
                unit: UsageUnit::Dollars
            }),
            Some(UsageAmount::OutOf {
                used_amount: 62_300.0,
                limit_amount: 100_000.0,
                unit: UsageUnit::Characters
            }),
            None,
            Some(UsageAmount::Left {
                left_amount: 41.2,
                unit: UsageUnit::Dollars
            }),
        ]
    );
    assert!(
        state.services[2]
            .problem
            .as_ref()
            .unwrap()
            .contains("admin key")
    );

    world.vault.set(CARTESIA_ADMIN_KEY, "admin").unwrap();
    world.service.ask_all().await;
    let state = world.service.state().unwrap();
    assert!(state.has_cartesia_admin_key);
    assert_eq!(state.services[2].limits.len(), 1);

    // A failure that may pass keeps what was told, with its time.
    *world.fake.is_down.lock().unwrap() = true;
    world.clock.advance(HOUR_MS as u64);
    world.service.ask_all().await;
    let state = world.service.state().unwrap();
    assert_eq!(state.services[1].limits.len(), 1);
    assert_eq!(state.services[1].told_at, Some(Timestamp(NOW)));
    assert!(state.services[1].problem.is_some());
    // The limit starts again: how much of the new one is used is not known.
    world.clock.advance(4 * HOUR_MS as u64);
    assert!(world.service.state().unwrap().services[1].limits.is_empty());
}

#[tokio::test]
async fn the_admins_are_told_once_also_after_a_restart() {
    let (world, base_url) = world().await;
    world.vault.set("elevenlabs_api_key", "eleven").unwrap();
    world.service.ask_all().await;
    assert_eq!(world.told(), []);

    *world.fake.characters_used.lock().unwrap() = 81_000;
    // The first post fails: nothing is noted, so the next ask tells it.
    world
        .told
        .lock()
        .unwrap()
        .push((FAILS.to_owned(), String::new()));
    world.service.ask_all().await;
    assert_eq!(world.told(), []);
    world.service.ask_all().await;
    world.service.ask_all().await;
    assert_eq!(
        world.told(),
        [(
            "ElevenLabs is near its limit".to_owned(),
            "Characters: 81,000 of 100,000 characters used. It starts again today at 17:00."
                .to_owned()
        )]
    );

    let after_restart = service_over(
        &world.database,
        &world.vault,
        &world.clock,
        Arc::new(Registry::new()),
        &world.told,
        &base_url,
        world._dir.path(),
    );
    after_restart.ask_all().await;
    assert_eq!(world.told(), []);

    *world.fake.characters_used.lock().unwrap() = 100_000;
    after_restart.ask_all().await;
    after_restart.ask_all().await;
    let told = world.told();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, "ElevenLabs has reached its limit");
}

#[tokio::test]
async fn a_balance_warns_below_the_amount_an_admin_set() {
    let (mut world, _) = world().await;
    world.vault.set("deepgram_api_key", "deep").unwrap();
    world.service.ask_all().await;
    assert_eq!(world.told(), []);
    let settings = |service_name, warn_below_amount| UsageLimitsSettingsWrite {
        warn_at_percent: None,
        balance_warnings: vec![UsageBalanceWarning {
            service_name,
            warn_below_amount,
        }],
        cartesia_admin_key: None,
    };
    for wrong in [
        settings(UsageService::Codex, 5.0),
        settings(UsageService::Deepgram, 0.0),
    ] {
        assert_eq!(world.send(Role::Admin, &wrong).kind, "admin.refused");
    }
    let state: UsageLimitsState = world
        .send(Role::Admin, &settings(UsageService::Deepgram, 50.0))
        .decode()
        .unwrap()
        .unwrap();
    assert_eq!(state.warn_at_percent, None);
    assert_eq!(state.balance_warnings[0].warn_below_amount, 50.0);
    world
        .service
        .tell_what_is_new(UsageService::Deepgram)
        .unwrap();
    let told = world.told();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, "Deepgram is nearly empty");
    assert_eq!(told[0].1, "Money left: $41.20.");
}

fn percent(used_percent: f64, starts_again_at: i64) -> UsageLimit {
    UsageLimit {
        limit_key: "five_hour".to_owned(),
        limit_name: "5 hours".to_owned(),
        amount: UsageAmount::Percent { used_percent },
        starts_again_at: Some(Timestamp(starts_again_at)),
    }
}

#[test]
fn a_warning_comes_back_only_when_the_limit_started_again() {
    let step = |limit: &UsageLimit, noticed| step_for(limit, Some(80), None, noticed);
    let end = NOW + HOUR_MS;
    let near = Notice {
        level: NoticeLevel::Near,
        starts_again_at: Some(Timestamp(end)),
    };
    assert_eq!(step(&percent(79.0, end), None), Step::Keep);
    assert_eq!(step(&percent(80.0, end), None), Step::Tell(near));
    // It goes up and down around the warning, and the start moves a little.
    assert_eq!(step(&percent(79.0, end + 900), Some(near)), Step::Keep);
    assert_eq!(step(&percent(81.0, end - 900), Some(near)), Step::Keep);
    // The next window.
    let next = end + 5 * HOUR_MS;
    assert_eq!(step(&percent(2.0, next), Some(near)), Step::Forget);
    assert!(matches!(
        step(&percent(85.0, next), Some(near)),
        Step::Tell(_)
    ));
    // Reached covers near.
    let reached = Notice {
        level: NoticeLevel::Reached,
        ..near
    };
    assert_eq!(step(&percent(100.0, end), Some(near)), Step::Tell(reached));
    assert_eq!(step(&percent(99.0, end), Some(reached)), Step::Keep);
    // Without a percentage only a reached limit warns.
    assert_eq!(step_for(&percent(99.9, end), None, None, None), Step::Keep);
}

#[test]
fn the_limit_of_an_openrouter_key_starts_again_at_midnight_utc() {
    // Monday 28 December 2026, 12:00.
    let start = |cadence| {
        openrouter_start(cadence, Timestamp(NOW))
            .map(|at| jiff::Timestamp::from_millisecond(at.0).unwrap().to_string())
    };
    assert_eq!(start("daily").unwrap(), "2026-12-29T00:00:00Z");
    assert_eq!(start("weekly").unwrap(), "2027-01-04T00:00:00Z");
    assert_eq!(start("monthly").unwrap(), "2027-01-01T00:00:00Z");
    assert_eq!(start("yearly"), None);
}

#[test]
fn almost_reached_is_not_told_as_reached() {
    let (_, text) = words(
        "Claude Code",
        &percent(99.7, NOW + 48 * HOUR_MS),
        NoticeLevel::Near,
        Timestamp(NOW),
        &TimeZone::UTC,
    );
    assert_eq!(
        text,
        "5 hours: 99% used. It starts again on 30 December at 12:00."
    );
}

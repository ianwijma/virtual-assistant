//! The vendors' tools over a real connection: an admin lists their states and
//! a member is refused.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::vendor_tools::{VendorToolsList, VendorToolsStates};

const MEMBER_EMAIL: &str = "member@example.org";

#[tokio::test]
async fn an_admin_lists_the_vendor_tools_and_a_member_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, "admin@example.org").await;
    admin.invite_person(MEMBER_EMAIL, Role::Member).await;
    let mut member = TestClient::connect(&server).await;
    member.hello(None).await;
    member.sign_in_personal(&sink, MEMBER_EMAIL).await;

    let states: VendorToolsStates = admin.ask(&VendorToolsList {}).await;
    assert_eq!(states.tools.len(), 2);

    let id = member.send(&VendorToolsList {}).await;
    let (denied, envelope) = member.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));
    assert!(!denied.reason.is_empty());

    server.shutdown().await;
}

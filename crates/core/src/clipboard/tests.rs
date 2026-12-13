use heem_protocol::clipboard::ClipboardItemId;
use heem_protocol::ids::{DeviceId, Timestamp};

use super::{clean_html, copied_event};

#[test]
fn copied_html_is_cleaned() {
    let html = concat!(
        "<script>alert(1)</script>",
        "<link rel=\"stylesheet\" href=\"https://x/s.css\">",
        "<p onclick=\"evil()\"><b>bold</b></p>",
        "<img src=\"https://x/y.png\" srcset=\"https://x/z.png 2x\" alt=\"a chart\">",
    );
    let cleaned = clean_html(html);
    assert!(!cleaned.contains("script"), "{cleaned}");
    assert!(!cleaned.contains("onclick"), "{cleaned}");
    assert!(!cleaned.contains("https://"), "{cleaned}");
    assert!(!cleaned.contains("srcset"), "{cleaned}");
    assert!(cleaned.contains("<b>bold</b>"), "{cleaned}");
    assert!(cleaned.contains("data-remote-image=\"true\""), "{cleaned}");
    assert!(cleaned.contains("alt=\"a chart\""), "{cleaned}");

    let event = copied_event(
        ClipboardItemId("item".into()),
        None,
        Some("<p>one &amp; two</p>"),
        None,
        DeviceId("device".into()),
        Timestamp(1),
        false,
    );
    assert_eq!(event.content_kind, "html");
    assert_eq!(event.plain_text, "one & two");
}

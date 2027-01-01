//! Opt-in read-only smoke test against a live Miniflux instance.
//!
//! Run manually with:
//! `MINIFLUX_LIVE_URL=https://... MINIFLUX_LIVE_TOKEN=... cargo test -p jiyue-miniflux --test live_smoke -- --ignored --nocapture`

use jiyue_miniflux::{
    ClipOptions, EntryFilter, MinifluxClient, html_to_markdown, render_clipped_markdown,
    sanitize_filename_stem,
};

#[test]
#[ignore]
fn live_readonly_smoke() {
    let url = std::env::var("MINIFLUX_LIVE_URL").expect("MINIFLUX_LIVE_URL not set");
    let token = std::env::var("MINIFLUX_LIVE_TOKEN").expect("MINIFLUX_LIVE_TOKEN not set");
    let client = MinifluxClient::new(&url, Some(&token)).expect("create client");

    let me = client.me_blocking().expect("GET /v1/me");
    println!("ME: id={} username={}", me.id, me.username);

    let cats = client
        .list_categories_blocking()
        .expect("GET /v1/categories");
    println!("CATEGORIES: count={}", cats.len());
    for c in &cats {
        println!("  - [{}] {}", c.id, c.title);
    }

    let feeds = client.list_feeds_blocking().expect("GET /v1/feeds");
    println!("FEEDS: count={}", feeds.len());
    for f in &feeds {
        println!(
            "  - [{}] {} (cat={})",
            f.id,
            f.title,
            f.category.as_ref().map(|c| c.title.as_str()).unwrap_or("-")
        );
    }

    let unread = client
        .list_entries_blocking(&EntryFilter {
            status: Some("unread".into()),
            limit: 10,
            ..EntryFilter::default()
        })
        .expect("GET /v1/entries unread");
    println!(
        "UNREAD: total={} returned={}",
        unread.total,
        unread.entries.len()
    );

    let starred = client
        .list_entries_blocking(&EntryFilter {
            status: None,
            starred: Some(true),
            limit: 10,
            ..EntryFilter::default()
        })
        .expect("GET /v1/entries starred");
    println!(
        "STARRED: total={} returned={}",
        starred.total,
        starred.entries.len()
    );

    if let Some(entry) = unread.entries.first().or_else(|| starred.entries.first()) {
        let md = html_to_markdown(
            &entry.content,
            (!entry.url.is_empty()).then_some(entry.url.as_str()),
        );
        let stem = sanitize_filename_stem(&entry.title, entry.id);
        let clipped = render_clipped_markdown(
            entry,
            &md,
            &ClipOptions {
                folder: "Inbox/RSS".into(),
                clipped_date: "2027-01-01".into(),
                ai_summary: None,
            },
        );
        println!(
            "SAMPLE: id={} feed={} title={:?} stem={:?} html_len={} md_len={} clipped_len={}",
            entry.id,
            entry.feed_title(),
            entry.title,
            stem,
            entry.content.len(),
            md.len(),
            clipped.len()
        );
        println!("--- CLIPPED PREVIEW (first 25 lines) ---");
        for line in clipped.lines().take(25) {
            println!("{line}");
        }
    }
}

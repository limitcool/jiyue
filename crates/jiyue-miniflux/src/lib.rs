//! Lightweight client and Markdown clipper for self-hosted Miniflux (v1 REST API).

pub mod client;
pub mod clip;
pub mod config;
pub mod html2md;
pub mod model;
pub mod web_clip;

pub use client::{MinifluxClient, MinifluxError, normalize_base_url};
pub use clip::{
    ClipOptions, normalize_folder, note_has_miniflux_id, render_clipped_markdown,
    rewrite_markdown_images, sanitize_filename_stem,
};
pub use config::{DEFAULT_CLIP_FOLDER, MinifluxConfig};
pub use html2md::{decode_entities, html_to_markdown};
pub use model::{Category, EntriesResponse, Entry, EntryFilter, EntryStatus, Feed, MeResponse};
pub use web_clip::{
    WebClipResult, extract_web_article, fetch_web_article, render_web_clip_note, validate_clip_url,
};

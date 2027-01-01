//! Embedded stylesheet aligned with Jiyue's Paper (warm rice-paper + pine teal) and
//! Ink (deep obsidian + ice blue) SSOT palettes, CJK-friendly responsive typography,
//! modern `color-scheme` / `light-dark()` theming, and a clean print stylesheet for PDF.

pub(super) const CSS: &str = r##"
:root {
  color-scheme: light dark;
  --target-size: 24px;

  /* Paper (light) SSOT tokens */
  --bg: #fbf8f1;
  --surface: #ffffff;
  --panel: #f5efe2;
  --fg: #1c1917;
  --fg2: #57534e;
  --muted: #78716c;
  --accent: #0f766e;
  --accent-soft: rgba(15, 118, 110, 0.11);
  --accent-line: rgba(15, 118, 110, 0.32);
  --border: rgba(28, 25, 23, 0.12);
  --border-subtle: rgba(28, 25, 23, 0.08);
  --code-bg: #f3ede0;
  --quote-bar: rgba(15, 118, 110, 0.42);
  --mark-bg: rgba(245, 197, 66, 0.38);
  --tag-bg: rgba(15, 118, 110, 0.10);
  --tag-fg: #0f766e;
  --callout-bg: #f4f1e8;
  --callout-bar: #0f766e;
  --warn-bar: #c97a16;
  --danger-bar: #dc2626;
  --ok-bar: #15803d;
  --shadow: 0 2px 10px rgba(28, 25, 23, 0.05);
  --shadow-pop: 0 12px 28px rgba(28, 25, 23, 0.12);
  --sb-track: #f3ede0;
  --sb-thumb: #c4bbb0;
  --kw: #0f766e;
  --str: #b4531a;
  --com: #78716c;
  --num: #1d4ed8;
  --fn: #7c3aed;

  accent-color: var(--accent);
  scrollbar-color: var(--sb-thumb) var(--sb-track);
}
@media (pointer: coarse) {
  :root { --target-size: 44px; }
}
@media (prefers-color-scheme: dark) {
  :root:not([data-theme="light"]) {
    /* Ink (dark) SSOT tokens */
    --bg: #070a10;
    --surface: #0f141e;
    --panel: #161d2a;
    --fg: #e2e8f1;
    --fg2: #9ba8bb;
    --muted: #728197;
    --accent: #5aa9ff;
    --accent-soft: rgba(90, 169, 255, 0.15);
    --accent-line: rgba(90, 169, 255, 0.34);
    --border: rgba(160, 190, 255, 0.14);
    --border-subtle: rgba(160, 190, 255, 0.09);
    --code-bg: #111824;
    --quote-bar: rgba(90, 169, 255, 0.45);
    --mark-bg: rgba(230, 180, 80, 0.28);
    --tag-bg: rgba(90, 169, 255, 0.15);
    --tag-fg: #8ec5ff;
    --callout-bg: #111824;
    --callout-bar: #5aa9ff;
    --warn-bar: #e6b450;
    --danger-bar: #f06a6a;
    --ok-bar: #5fcf8f;
    --shadow: 0 2px 12px rgba(0, 0, 0, 0.28);
    --shadow-pop: 0 14px 36px rgba(0, 0, 0, 0.48);
    --sb-track: #0b0f17;
    --sb-thumb: #334155;
    --kw: #5aa9ff;
    --str: #8fd19e;
    --com: #6c7a8f;
    --num: #7fd6d0;
    --fn: #e6bd70;
  }
}
:root[data-theme="light"] {
  color-scheme: light;
}
:root[data-theme="dark"] {
  color-scheme: dark;
  --bg: #070a10;
  --surface: #0f141e;
  --panel: #161d2a;
  --fg: #e2e8f1;
  --fg2: #9ba8bb;
  --muted: #728197;
  --accent: #5aa9ff;
  --accent-soft: rgba(90, 169, 255, 0.15);
  --accent-line: rgba(90, 169, 255, 0.34);
  --border: rgba(160, 190, 255, 0.14);
  --border-subtle: rgba(160, 190, 255, 0.09);
  --code-bg: #111824;
  --quote-bar: rgba(90, 169, 255, 0.45);
  --mark-bg: rgba(230, 180, 80, 0.28);
  --tag-bg: rgba(90, 169, 255, 0.15);
  --tag-fg: #8ec5ff;
  --callout-bg: #111824;
  --callout-bar: #5aa9ff;
  --warn-bar: #e6b450;
  --danger-bar: #f06a6a;
  --ok-bar: #5fcf8f;
  --shadow: 0 2px 12px rgba(0, 0, 0, 0.28);
  --shadow-pop: 0 14px 36px rgba(0, 0, 0, 0.48);
  --sb-track: #0b0f17;
  --sb-thumb: #334155;
  --kw: #5aa9ff;
  --str: #8fd19e;
  --com: #6c7a8f;
  --num: #7fd6d0;
  --fn: #e6bd70;
}
@supports not (scrollbar-color: auto) {
  :root::-webkit-scrollbar { width: 10px; height: 10px; }
  :root::-webkit-scrollbar-track { background: var(--sb-track); }
  :root::-webkit-scrollbar-thumb { background: var(--sb-thumb); border-radius: 999px; }
}
* { box-sizing: border-box; }
html { -webkit-text-size-adjust: 100%; }
body {
  margin: 0;
  background: var(--bg);
  color: var(--fg);
  font-family: system-ui, -apple-system, "Segoe UI", "PingFang SC", "Hiragino Sans GB",
    "Microsoft YaHei", "Noto Sans CJK SC", "Source Han Sans SC", sans-serif;
  font-size: 1rem;
  line-height: 1.78;
  text-align: start;
  overflow-wrap: break-word;
}
.page {
  max-inline-size: 48rem;
  margin-inline: auto;
  padding: max(2.25rem, env(safe-area-inset-top)) max(1.25rem, env(safe-area-inset-right))
    max(4.5rem, env(safe-area-inset-bottom)) max(1.25rem, env(safe-area-inset-left));
}
h1, h2, h3, h4, h5, h6 {
  line-height: 1.32;
  margin: 1.7em 0 0.65em;
  font-weight: 680;
  letter-spacing: -0.01em;
}
h1, h2, h3, th { text-wrap: balance; }
h1 { font-size: clamp(1.6rem, 1.3rem + 1.2vw, 2.15rem); border-bottom: 1px solid var(--border); padding-bottom: 0.35em; }
h2 { font-size: clamp(1.28rem, 1.12rem + 0.6vw, 1.55rem); border-bottom: 1px solid var(--border-subtle); padding-bottom: 0.22em; }
h3 { font-size: 1.2rem; }
p, li, blockquote { text-wrap: pretty; }
p, ul, ol, table, pre, blockquote, .callout, .jiyue-embed { margin: 0.95em 0; }
:where(a, code) { overflow-wrap: anywhere; }
a { color: var(--accent); text-decoration: none; text-underline-offset: 0.2em; }
a:hover { text-decoration: underline; }
ul, ol { padding-inline-start: 1.55em; }
li + li { margin-top: 0.25em; }
li > input[type="checkbox"] { margin-inline-end: 0.45em; }
blockquote {
  margin-inline-start: 0;
  padding: 0.5em 1.05em;
  color: var(--fg2);
  background: var(--panel);
  border-inline-start: 3px solid var(--quote-bar);
  border-radius: 0 8px 8px 0;
}
hr { border: 0; border-top: 1px solid var(--border); margin: 2.2em 0; }
img, video { max-inline-size: 100%; block-size: auto; border-radius: 8px; }
code, kbd, pre { font-family: ui-monospace, "Cascadia Code", "JetBrains Mono", Consolas, "Sarasa Mono SC", monospace; }
:not(pre) > code {
  background: var(--code-bg);
  border: 1px solid var(--border-subtle);
  padding: 0.1em 0.38em;
  border-radius: 5px;
  font-size: 0.88em;
}
pre.jiyue-code {
  background: var(--code-bg);
  border: 1px solid var(--border-subtle);
  padding: 0.95em 1.15em;
  border-radius: 10px;
  overflow-x: auto;
  font-size: 0.875rem;
  line-height: 1.6;
  white-space: pre;
  overflow-wrap: normal;
}
pre.jiyue-code code { background: none; border: 0; padding: 0; }
.tok-kw { color: var(--kw); }
.tok-str { color: var(--str); }
.tok-com { color: var(--com); font-style: italic; }
.tok-num { color: var(--num); }
.tok-fn { color: var(--fn); }
table { border-collapse: collapse; inline-size: 100%; display: block; overflow-x: auto; border-radius: 8px; }
th, td { border: 1px solid var(--border); padding: 0.5em 0.8em; text-align: start; vertical-align: top; }
th { background: var(--panel); font-weight: 600; color: var(--fg); }
del { color: var(--muted); }
mark, .jiyue-mark { background: var(--mark-bg); color: inherit; padding: 0.05em 0.22em; border-radius: 4px; }
.jiyue-tag {
  display: inline-block;
  background: var(--tag-bg);
  color: var(--tag-fg);
  border: 1px solid var(--accent-line);
  padding: 0.05em 0.55em;
  border-radius: 999px;
  font-size: 0.86em;
  font-weight: 500;
  white-space: nowrap;
}
.jiyue-link { border-bottom: 1px dotted var(--accent); }
.jiyue-missing { color: var(--muted); border-bottom: 1px dashed var(--muted); cursor: help; }
.jiyue-embed {
  background: var(--surface);
  border: 1px solid var(--border);
  border-inline-start: 3px solid var(--quote-bar);
  border-radius: 10px;
  padding: 0.55em 1.1em;
}
.jiyue-embed h1, .jiyue-embed h2 { font-size: 1.18rem; border: 0; }
.jiyue-block-id { display: inline-block; width: 0; }
.jiyue-math { font-family: "Cambria Math", "STIX Two Math", serif; }
.jiyue-math-block { text-align: center; margin: 1.1em 0; overflow-x: auto; }
.jiyue-mermaid { text-align: center; margin: 1.2em 0; overflow-x: auto; }
.jiyue-mermaid svg { max-inline-size: 100%; block-size: auto; }

/* Encrypted block card aligned with desktop & mobile Jiyue security card */
.jiyue-enc-placeholder {
  display: flex;
  align-items: center;
  gap: 0.85rem;
  margin: 1.15em 0;
  padding: 0.85rem 1rem;
  border: 1px solid var(--accent-line);
  border-radius: 12px;
  background: var(--surface);
  box-shadow: var(--shadow);
}
.jiyue-enc-icon {
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  inline-size: 2.25rem;
  block-size: 2.25rem;
  border-radius: 9px;
  background: var(--accent-soft);
  border: 1px solid var(--accent-line);
  color: var(--accent);
}
.jiyue-enc-copy { min-inline-size: 0; flex: 1; }
.jiyue-enc-title { font-size: 0.92rem; font-weight: 600; color: var(--fg); line-height: 1.35; }
.jiyue-enc-sub { font-size: 0.8rem; color: var(--muted); line-height: 1.45; margin-top: 0.12rem; }

.callout {
  background: var(--callout-bg);
  border: 1px solid var(--border-subtle);
  border-inline-start: 4px solid var(--callout-bar);
  border-radius: 10px;
  padding: 0.8em 1.05em;
}
.callout-title { font-weight: 650; margin-bottom: 0.3em; color: var(--fg); }
.callout-body > :first-child { margin-top: 0; }
.callout-body > :last-child { margin-bottom: 0; }
.callout-warning { border-inline-start-color: var(--warn-bar); }
.callout-danger { border-inline-start-color: var(--danger-bar); }
.callout-success, .callout-tip { border-inline-start-color: var(--ok-bar); }
.callout-quote { border-inline-start-color: var(--quote-bar); }
.callout-quote .callout-title { color: var(--muted); }

.toc {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 0.85em 1.15em;
  margin: 1.2em 0 2em;
  box-shadow: var(--shadow);
  font-size: 0.9rem;
}
.toc-title { margin: 0 0 0.45em; font-weight: 650; color: var(--fg); }
.toc ul { list-style: none; padding-inline-start: 0; margin: 0; }
.toc li { margin: 0.18em 0; }
.toc a { display: inline-flex; align-items: center; min-block-size: var(--target-size); }
.toc .toc-l2 { padding-inline-start: 1em; }
.toc .toc-l3 { padding-inline-start: 2em; }
.toc .toc-l4, .toc .toc-l5, .toc .toc-l6 { padding-inline-start: 3em; }

.properties { margin: 0 0 2em; font-size: 0.9rem; }
.properties table { display: table; background: var(--surface); border-radius: 10px; overflow: hidden; }
.properties th { inline-size: 9em; color: var(--muted); font-weight: 500; background: var(--panel); }
.properties td, .properties th { border-color: var(--border-subtle); }

.footnote-definition { font-size: 0.9rem; color: var(--fg2); }
.footnote-reference a { font-size: 0.8em; }
.footnotes { margin-top: 2.5em; padding-top: 0.75em; border-top: 1px solid var(--border); font-size: 0.9rem; color: var(--fg2); }
.footnotes li { margin: 0.35em 0; }
.footnote-backref { text-decoration: none; margin-inline-start: 0.3em; }

/* Site chrome (used by jiyue-export site pages). */
.site-top {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem 1rem;
  align-items: center;
  justify-content: space-between;
  padding: 0.7rem 1rem;
  margin-bottom: 1.75rem;
  border-radius: 12px;
  background: var(--surface);
  border: 1px solid var(--border);
  box-shadow: var(--shadow);
  font-size: 0.92rem;
}
.site-top .site-name {
  font-weight: 700;
  color: var(--fg);
  display: inline-flex;
  align-items: center;
  min-block-size: var(--target-size);
}
.search { flex: 1 1 14rem; max-inline-size: 22rem; min-inline-size: 0; position: relative; }
.search input {
  inline-size: 100%;
  min-block-size: max(2.25rem, var(--target-size));
  padding: 0.42rem 0.75rem;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--bg);
  color: var(--fg);
  font: inherit;
}
.search input:focus { outline: 2px solid var(--accent-line); border-color: var(--accent); outline-offset: 1px; }
.search-results {
  list-style: none;
  padding: 0.35rem;
  margin: 0.4rem 0 0;
  border: 1px solid var(--border);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: var(--shadow-pop);
  max-block-size: 60vh;
  overflow-y: auto;
  position: absolute;
  inset-inline: 0;
  z-index: 10;
}
.search-results:empty { display: none; }
.search-results li { border-radius: 7px; }
.search-results li:hover { background: var(--accent-soft); }
.search-results li a { display: block; padding: 0.45rem 0.65rem; min-block-size: var(--target-size); }
.search-results .snippet { color: var(--muted); font-size: 0.84rem; display: block; margin-top: 0.15rem; }
.backlinks { margin-top: 3rem; border-top: 1px solid var(--border); padding-top: 1.15rem; font-size: 0.94rem; }
.backlinks h2 { font-size: 1.05rem; border: 0; margin: 0 0 0.5rem; color: var(--muted); }
.folder-list h2 { font-size: 1.08rem; border: 0; color: var(--muted); margin-top: 1.6rem; }
.muted { color: var(--muted); }

@media (max-width: 600px) {
  .page { padding: 1.25rem 0.9rem 3rem; }
}

@media print {
  :root { color-scheme: light; }
  body { background: #fff; color: #000; font-size: 11pt; line-height: 1.5; }
  .page { max-inline-size: none; padding: 0; }
  .site-top, .search, .search-results, .toc, .backlinks { display: none !important; }
  a { color: #000; text-decoration: none; }
  a[href^="http"]::after { content: " (" attr(href) ")"; color: #555; font-size: 0.85em; }
  pre.jiyue-code, blockquote, .callout, table, img, .jiyue-mermaid, .jiyue-math-block, .jiyue-enc-placeholder {
    break-inside: avoid;
  }
  pre.jiyue-code { white-space: pre-wrap; border: 1px solid #ccc; background: #f6f6f6; }
  h1, h2, h3 { break-after: avoid; }
  .callout, .jiyue-enc-placeholder { background: #fff; border: 1px solid #bbb; box-shadow: none; }
  .callout { border-inline-start-width: 4px; }
  .tok-kw, .tok-str, .tok-com, .tok-num, .tok-fn { color: #000 !important; }
  .tok-com { font-style: italic; }
  .jiyue-tag { background: none; color: #000; border: 1px solid #999; }
  mark { background: none; text-decoration: underline; }
}
"##;

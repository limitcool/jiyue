#!/usr/bin/env python3
"""Fail the build when the UI ships text that never reaches Fluent.

Three independent checks:

1. No CJK string literal in a rendering path. Comments, `#[cfg(test)]` blocks and lines marked
   `// i18n-allow-cjk: <reason>` are exempt; the marker is how a search key stays Chinese.
2. `en-US/app.ftl` and `zh-CN/app.ftl` have exactly the same message ids.
3. Every `t!("id")` in `crates/jiyue-app/src` names an id that exists in both files. Without this a
   typo silently renders the raw id, because `translate` falls back to `key.to_string()`.

Run from the repository root: `python3 scripts/check-i18n.py`.

Progress on the CJK check is tracked against scripts/i18n-baseline.json, which lists how many
literals each file may still ship. A file over its number fails, and so does a file under it: the
counts only go down, so migrating a file without updating the baseline is also caught.

`--write-baseline` rewrites that file from the current tree. Only run it after a migration, and
review the diff: a count going up means new hardcoded text.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "crates" / "jiyue-app" / "src"
LOCALES = ROOT / "crates" / "jiyue-app" / "resources" / "locales"
BASELINE = ROOT / "scripts" / "i18n-baseline.json"
LOCALE_IDS = ("zh-CN", "en-US")

CJK = re.compile(r"[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff\uff65-\uff9f]")
ALLOW_MARKER = "i18n-allow-cjk"
FTL_ID = re.compile(r"^([A-Za-z][\w-]*)\s*=", re.M)
T_CALL = re.compile(r'\bt!\(\s*"([^"]+)"')

# Greek iota in `\u1fbf`-style ranges is not CJK; the ranges above cover kana, CJK ideographs and
# halfwidth katakana only.


def strip_non_code(text: str) -> list[str]:
    """Return the source with comments blanked out, line structure preserved.

    Strings are kept: they are what the CJK check looks at. Block comments spanning lines become
    blank lines so reported line numbers still match the file. A `// i18n-allow-cjk:` comment is
    kept verbatim, because it annotates the line it sits on and the CJK check reads the result.
    """
    out: list[str] = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        two = text[i : i + 2]
        if two == "//":
            end = text.find("\n", i)
            end = n if end == -1 else end
            comment = text[i:end]
            out.append(comment if ALLOW_MARKER in comment else " " * len(comment))
            i = end
        elif two == "/*":
            end = text.find("*/", i + 2)
            end = n if end == -1 else end + 2
            out.append("".join(c if c == "\n" else " " for c in text[i:end]))
            i = end
        elif ch == "r" and re.match(r'r#*"', text[i:]) and not (out and (out[-1][-1:].isalnum() or out[-1][-1:] == "_")):
            # Raw string: no comment or escape handling inside.
            m = re.match(r'r(#*)"', text[i:])
            assert m is not None
            hashes = m.group(1)
            close = '"' + hashes
            start = i + len(m.group(0))
            end = text.find(close, start)
            end = n if end == -1 else end + len(close)
            out.append(text[i:end])
            i = end
        elif ch == '"':
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    j += 2
                    continue
                if text[j] == '"':
                    j += 1
                    break
                j += 1
            out.append(text[i:j])
            i = j
        else:
            out.append(ch)
            i += 1
    return "".join(out).split("\n")


def test_module_lines(lines: list[str]) -> set[int]:
    """0-based indexes of lines inside a test-only module (brace matched).

    Handles `#[cfg(test)]`, `#[cfg(all(test, windows))]`, and several attributes stacked above one
    `mod`, which is how this code base writes platform-specific test modules.
    """
    inside: set[int] = set()
    i = 0
    while i < len(lines):
        if not lines[i].lstrip().startswith("#["):
            i += 1
            continue
        # Collect the stacked attributes starting here.
        attr: list[str] = []
        j = i
        while j < len(lines) and lines[j].lstrip().startswith("#["):
            attr.append(lines[j])
            # A multi-line attribute ends where the brackets balance.
            while attr[-1].count("[") > attr[-1].count("]") and j + 1 < len(lines):
                j += 1
                attr.append(lines[j])
            j += 1
        is_test = any("cfg(" in a and "test" in a for a in attr)
        if not is_test:
            i = j
            continue
        # The module body starts at the next `mod … {`.
        k = j
        while k < len(lines) and "{" not in lines[k] and not re.search(r"\bmod\s+\w+", lines[k]):
            k += 1
        depth = 0
        started = False
        while k < len(lines):
            depth += lines[k].count("{") - lines[k].count("}")
            if "{" in lines[k]:
                started = True
            inside.add(k)
            if started and depth <= 0:
                break
            k += 1
        i = k + 1
    return inside


def check_cjk() -> list[str]:
    problems: list[str] = []
    for path in sorted(SRC.rglob("*.rs")):
        raw = path.read_text(encoding="utf-8", errors="replace")
        lines = strip_non_code(raw)
        skip = test_module_lines(lines)
        for idx, line in enumerate(lines):
            if idx in skip:
                continue
            if CJK.search(line) is None:
                continue
            if ALLOW_MARKER in line:
                continue
            if idx > 0 and ALLOW_MARKER in lines[idx - 1]:
                continue
            rel = path.relative_to(ROOT).as_posix()
            problems.append(f"{rel}:{idx + 1}: CJK literal outside Fluent: {line.strip()[:110]}")
    return problems


def load_baseline() -> dict[str, int]:
    """The allowlist. JSON after a `#` comment header, so it can explain itself."""
    text = BASELINE.read_text(encoding="utf-8")
    return json.loads(text[text.index("\n{") :])


def check_baseline(problems: list[str]) -> list[str]:
    """Compare per-file counts against the allowlist in both directions."""
    per = Counter(p.split(":")[0] for p in problems)
    allowed = load_baseline()
    out: list[str] = []
    for path, count in sorted(per.items()):
        limit = allowed.get(path)
        if limit is None:
            out.append(f"{path}: {count} CJK literal(s) but the file is not in scripts/i18n-baseline.json")
        elif count > limit:
            out.append(f"{path}: {count} CJK literals, {count - limit} over the baseline of {limit}")
        elif count < limit:
            out.append(
                f"{path}: {count} CJK literals, {limit - count} fewer than the baseline of {limit}"
                " — lower it with --write-baseline"
            )
    for path, limit in sorted(allowed.items()):
        if path not in per:
            out.append(f"{path}: {limit} allowed but none found — lower or delete this baseline entry")
    return out


def ftl_ids(locale: str) -> dict[str, int]:
    text = (LOCALES / locale / "app.ftl").read_text(encoding="utf-8")
    return {m.group(1): i for i, m in enumerate(FTL_ID.finditer(text))}


def check_parity() -> list[str]:
    sets = {loc: set(ftl_ids(loc)) for loc in LOCALE_IDS}
    problems: list[str] = []
    for loc in LOCALE_IDS:
        others = [o for o in LOCALE_IDS if o != loc]
        for other in others:
            missing = sorted(sets[other] - sets[loc])
            for key in missing:
                problems.append(f"{LOCALES.name}/{loc}/app.ftl: missing id '{key}' present in {other}")
    return problems


def check_t_keys() -> list[str]:
    known = {loc: set(ftl_ids(loc)) for loc in LOCALE_IDS}
    problems: list[str] = []
    for path in sorted(SRC.rglob("*.rs")):
        text = path.read_text(encoding="utf-8", errors="replace")
        rel = path.relative_to(ROOT).as_posix()
        for m in T_CALL.finditer(text):
            key = m.group(1)
            line = text.count("\n", 0, m.start()) + 1
            for loc in LOCALE_IDS:
                if key not in known[loc]:
                    problems.append(f"{rel}:{line}: t!(\"{key}\") has no entry in {loc}/app.ftl")
    return problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--write-baseline",
        action="store_true",
        help="rewrite scripts/i18n-baseline.json from the current tree (after a migration)",
    )
    args = parser.parse_args()

    cjk = check_cjk()
    if args.write_baseline:
        per = Counter(p.split(":")[0] for p in cjk)
        header = (
            "# Allowlist for scripts/check-i18n.py: how many CJK literals each file still ships.\n"
            "#\n"
            "# The gate fails when a file exceeds its number, and also when a file has *fewer* than\n"
            "# listed, so the count only goes down and the list cannot silently rot. Delete a line\n"
            "# once a file is migrated.\n"
            "#\n"
            "# To migrate: move the string into crates/jiyue-app/resources/locales/{zh-CN,en-US}/app.ftl\n"
            '# and call `crate::t!("key")`. A string that must stay Chinese because it is matched\n'
            "# rather than displayed (pinyin keys, search keys) gets a `// i18n-allow-cjk: <reason>`\n"
            "# comment instead.\n"
            "#\n"
            "# Regenerate after a migration: python3 scripts/check-i18n.py --write-baseline\n"
        )
        lines = [f"  {json.dumps(f)}: {n}" for f, n in sorted(per.items())]
        BASELINE.write_text(header + "\n{\n" + ",\n".join(lines) + "\n}\n", encoding="utf-8")
        print(f"wrote {BASELINE.relative_to(ROOT)}: {len(per)} files, {sum(per.values())} literals")

    groups = [
        ("hardcoded CJK in the UI", check_baseline(cjk)),
        ("locale parity", check_parity()),
        ("unknown t!() keys", check_t_keys()),
    ]
    failed = False
    for label, problems in groups:
        if not problems:
            print(f"ok   {label}")
            continue
        failed = True
        print(f"FAIL {label} ({len(problems)})")
        for p in problems[:60]:
            print(f"  {p}")
        if len(problems) > 60:
            print(f"  … {len(problems) - 60} more")
    if failed:
        print("\nSee crates/jiyue-app/resources/locales and the i18n section of docs/ci.md.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

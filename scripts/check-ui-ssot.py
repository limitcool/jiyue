#!/usr/bin/env python3
"""UI Single Source of Truth (SSOT) static gate for crates/jiyue-app/src/ui/.

Prevents regressions back to legacy theme tokens, raw hex colors, or hand-rolled
duplicate search bars outside `ui/widgets/`.

Exit code 0 when clean, 1 on violations. Add `// ui-ssot-allow: <reason>` on a
line for documented, intentional exceptions (e.g. QR black/white modules or
canvas strokes).
"""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
UI_DIR = ROOT / "crates" / "jiyue-app" / "src" / "ui"

# Document rendering / syntax highlighting / diagram canvas files where `t.raised`
# or `t.line` are intentional document-surface primitives rather than app chrome.
LEGACY_TOKEN_SKIP_FILES = {
    "editor.rs",
    "text_input.rs",
    "highlight.rs",
    "live/diagram_widget.rs",
    "widgets/line_input.rs",  # `layout.line` is a GPUI field, not `theme.line`
}

# Files that define the SSOT controls themselves (allowed to style track fills, etc.).
SSOT_OWNER_PREFIXES = (
    "widgets/",
)

LEGACY_TOKEN_RE = re.compile(
    r"\b(?:t|theme)\.(raised|line|st|selected)\b"
)
RAW_COLOR_RE = re.compile(
    r"\b(?:gpui::)?(?:rgb|rgba)\(\s*0x[0-9a-fA-F_]+\s*\)|\bargb\(\s*0x[0-9a-fA-F_]+\s*\)"
)
BG_ACTIVE_RE = re.compile(r"\.bg\(\s*(?:t|theme)\.active\s*\)")
HAND_SEARCH_ICON_RE = re.compile(r'icon\(\s*"search"')
DEFERRED_POPOVER_RE = re.compile(r"\b(?:gpui::)?deferred\(")
SOFT_BANNER_BG_RE = re.compile(
    r"\.bg\(\s*(?:t|theme)\.(?:danger_soft|warn_soft|ok_soft)\s*\)"
)
RAW_ANIMATION_RE = re.compile(r"\.with_animation\(")
RAW_SCRIM_RE = re.compile(r"\b(?:(?:t|theme)\.scrim|scrim_colour\()")
LOCAL_WITH_ALPHA_RE = re.compile(r"\bfn\s+with_alpha\s*\(")
RAW_ZEBRA_HOVER_RE = re.compile(r"a:\s*(?:t|theme)\.hover\.a\s*\*")
TEST_MOD_RE = re.compile(r"^\s*#\[cfg\(test\)\]")


def rel_posix(path: pathlib.Path) -> str:
    return path.relative_to(UI_DIR).as_posix()


def strip_comment(line: str) -> str:
    idx = line.find("//")
    return line if idx < 0 else line[:idx]


def check_file(path: pathlib.Path) -> list[str]:
    rel = rel_posix(path)
    is_ssot_owner = rel.startswith(SSOT_OWNER_PREFIXES)
    skip_legacy = rel in LEGACY_TOKEN_SKIP_FILES

    lines = path.read_text(encoding="utf-8").splitlines()
    violations: list[str] = []

    for lineno, raw in enumerate(lines, start=1):
        # Stop at unit-test module at bottom of file
        if TEST_MOD_RE.match(raw):
            break

        if "ui-ssot-allow:" in raw:
            continue

        code = strip_comment(raw)
        if not code.strip():
            continue

        # 1. Legacy theme tokens forbidden in app chrome
        if not skip_legacy:
            m = LEGACY_TOKEN_RE.search(code)
            if m:
                tok = m.group(1)
                hint = {
                    "raised": "use t.elevated / t.surface",
                    "line": "use t.border_default / t.border_subtle",
                    "st": "use t.danger",
                    "selected": "use controls::selectable_row(&t, selected) / t.ac_soft",
                }[tok]
                violations.append(
                    f"{rel}:{lineno}: legacy theme token `.{tok}` forbidden in UI chrome ({hint})"
                )

            if not is_ssot_owner and BG_ACTIVE_RE.search(code):
                violations.append(
                    f"{rel}:{lineno}: `.bg(t.active)` forbidden in UI chrome "
                    "(use controls::selectable_row(&t, selected) or t.ac_soft; "
                    "for slider tracks add `// ui-ssot-allow: slider track`)"
                )

        # 2. Raw hardcoded hex colors forbidden outside widgets/ & document highlighters
        if not is_ssot_owner and not skip_legacy and RAW_COLOR_RE.search(code):
            violations.append(
                f"{rel}:{lineno}: hardcoded hex color forbidden in UI chrome "
                "(use ActiveTheme tokens, or annotate `// ui-ssot-allow: <reason>`)"
            )

        # 3. Hand-rolled search bar with borderless LineInput outside widgets/
        if not is_ssot_owner and HAND_SEARCH_ICON_RE.search(code):
            # Look ahead 8 lines to see if a LineInput is manually wrapped right next to icon("search")
            window = "\n".join(lines[lineno - 1 : min(len(lines), lineno + 8)])
            if ".h_full().child(" in window and "search_bar(" not in window:
                violations.append(
                    f"{rel}:{lineno}: hand-rolled search input shell detected "
                    "(use `widgets::controls::search_bar` instead)"
                )

        # 4. Raw gpui::deferred() popovers forbidden outside widgets/ (use overlay::modal or overlay::context_menu)
        if not is_ssot_owner and DEFERRED_POPOVER_RE.search(code):
            violations.append(
                f"{rel}:{lineno}: raw `deferred(...)` floating popover forbidden outside widgets/ "
                "(use `widgets::modal` or window-level `widgets::context_menu` instead)"
            )

        # 5. Hand-rolled semantic soft-tinted banners/badges forbidden outside widgets/
        if not is_ssot_owner and SOFT_BANNER_BG_RE.search(code):
            violations.append(
                f"{rel}:{lineno}: hand-rolled semantic tinted bg forbidden outside widgets/ "
                "(use `badge` / `callout_banner` / `callout_banner_action` / `status_banner`, "
                "or annotate `// ui-ssot-allow: <reason>`)"
            )

        # 6. Hand-rolled animations/spinners forbidden outside widgets/
        if not is_ssot_owner and RAW_ANIMATION_RE.search(code):
            violations.append(
                f"{rel}:{lineno}: raw `.with_animation(...)` forbidden outside widgets/ "
                "(use `controls::spinner` / `indeterminate_progress_bar` / `loading_banner` instead)"
            )

        # 7. Hand-rolled modal scrims forbidden outside widgets/
        if not is_ssot_owner and RAW_SCRIM_RE.search(code):
            violations.append(
                f"{rel}:{lineno}: raw modal scrim forbidden outside widgets/ "
                "(use `widgets::modal` / `modal_custom` / `confirm_dialog`, "
                "or annotate `// ui-ssot-allow: <reason>`)"
            )

        # 8. Duplicate `fn with_alpha` helpers forbidden outside widgets/
        if not is_ssot_owner and LOCAL_WITH_ALPHA_RE.search(code):
            violations.append(
                f"{rel}:{lineno}: duplicate `fn with_alpha` helper forbidden outside widgets/ "
                "(use `ActiveTheme::with_alpha` instead)"
            )

        # 9. Hand-rolled table zebra alpha formula forbidden outside widgets/
        if not is_ssot_owner and RAW_ZEBRA_HOVER_RE.search(code):
            violations.append(
                f"{rel}:{lineno}: duplicate zebra row formula forbidden outside widgets/ "
                "(use `t.table_zebra_bg()` instead)"
            )

    return violations


def main() -> int:
    if not UI_DIR.is_dir():
        print(f"ERROR: UI directory not found: {UI_DIR}", file=sys.stderr)
        return 2

    all_violations: list[str] = []
    checked = 0
    for rs in sorted(UI_DIR.rglob("*.rs")):
        checked += 1
        all_violations.extend(check_file(rs))

    if all_violations:
        print(f"FAIL ui-ssot gate ({len(all_violations)} violation(s) across {checked} files):")
        for v in all_violations:
            print(f"  - {v}")
        return 1

    print(f"ok   ui-ssot gate ({checked} files checked, 0 violations)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

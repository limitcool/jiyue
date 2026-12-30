# Local Patch to `gpui_platform_linux` 0.3.0

Upstream `gpui_platform_linux` 0.3.0 always prefers a 32-bit ARGB (`visual_set.transparent`)
X11 visual even when no X11 compositor is running. Under X11 servers with the Composite
extension enabled but without a compositor (for example Xvfb default mode or minimal window
managers such as IceWM/Openbox), windows render completely black.

## Changes
- `src/linux/x11/window.rs`: Added `has_x11_compositor(xcb, screen_index)` checking the ICCCM/EWMH
  `_NET_WM_CM_S{screen_index}` selection owner. When no compositor owns that selection, window
  creation falls back to `visual_set.inherit` (the root visual).
- Deliberately avoids checking `_NET_SUPPORTING_WM_CHECK` because non-compositing window managers
  still set it.

Remove this vendored patch once upstream `gpui_platform_linux` checks `_NET_WM_CM_S{screen}`
before selecting a transparent X11 visual.

> [!NOTE]
> Bar mode is an experimental feature and may be removed in v3.0.

# Capsule Changelog

All notable changes to Capsule are documented in this file.

## v2.6.0

### Improvements
- **Island**
  - Reworked spring physics to closely match iOS Dynamic Island motion with damped spring integration, momentum-preserving interruptions, target-normalized damping (preventing exaggerated bounce or pill crushing on large collapses), and subtle vertical recoil.
  - Updated default Island motion settings to `Spring` with `55%` bounciness and `squash_stretch` disabled by default, and synced bounciness, corner-radius morphing, and vertical recoil into the Island Settings motion preview.
  - Added GPU Gaussian blur-in/blur-out transitions with staggered outgoing/incoming separation across Island modules and Dashboard subviews, respecting `Fade`-only mode and `reduced_motion`.
  - Eliminated content jitter during module transitions by pixel-snapping capsule and inner content coordinates, anchoring content vertically without overshoot wobble, and applying GPU blur only above `1.2 px`.
  - Increased Wayland surface headroom (`1.16x`) to prevent clipping at high bounciness levels.
- **Orbits**
  - Orbits now absorb smoothly into the capsule edge whenever an expanded module opens and emerge back out when returning to idle (`Default` / `Lyrics`).
  - Added an iOS-style liquid metaball Bézier bridge, subtle elastic stretch, and progressive border/icon reveal when orbits detach from or retract into the edge.
  - Added delayed opacity and progressive GPU blur for expanded `Power` and `Usage` orbit panels.
- **Clock**
  - Redesigned the 12-hour clock format to display on a single baseline-aligned line with a smaller uppercase `AM`/`PM` suffix across the Island idle pill (preserving the `250 px` total width), Island expanded view, and Bar clock widget.

### Bug Fixes
- **Module Transition Cleanup**: Fixed outgoing module content cleanup and ensured size transitions update before starting content reveal so expand/collapse timing stays accurate.

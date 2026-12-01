# OpenKuma — DESIGN.md

> One GPUI codebase for Android and desktop. Material 3 structure, glass surfaces, Nothing X restraint.

## 1. Visual theme & atmosphere

A nocturnal control room for a pair of headphones. The product is the only photograph; the UI is a set of translucent instrument panels floating over a near-black field. One accent: signal red. Everything else is achromatic, precise, quiet.

- **Reference lineage:** Nothing X (monochrome + red, dot-matrix, battery ring, product hero), Apple (product-first, one shadow, SF-like tight display type), Sanity (near-black canvas, coral-red CTA, mono technical labels), DJI (studio product tiles, engineering pills).
- **Density:** low on Home, medium on Sound/Controls, dense only in the Flasher log.
- **Motion:** short, physical, never decorative. 160–240 ms ease-out; spring only for the battery ring and the plug.

## 2. Color tokens

| Token | Hex | Role |
|---|---|---|
| `bg` | `#08090A` | App canvas |
| `surface` | `#101113` | Base card |
| `surface-2` | `#16171A` | Elevated card |
| `glass` | `rgba(255,255,255,0.06)` | Glass fill |
| `glass-strong` | `rgba(255,255,255,0.10)` | Active glass |
| `border` | `rgba(255,255,255,0.10)` | Hairline |
| `highlight` | `rgba(255,255,255,0.16)` | Top specular line |
| `text` | `#F4F4F5` | Primary text |
| `muted` | `#9A9AA2` | Secondary text |
| `faint` | `#5E5E66` | Tertiary / disabled |
| `accent` | `#FF453A` | Red: primary action, LED, battery low |
| `accent-soft` | `rgba(255,69,58,0.14)` | Red wash |
| `success` | `#30D158` | Connected, charging |
| `warning` | `#FFB020` | Working, update |
| `danger` | `#FF453A` | Errors |
| `glass-border-top` | `rgba(255,255,255,0.18)` | 1 px top edge |

**Rules:** no second accent; red is the only chromatic signal. Status colors are semantic only.

## 3. Typography

| Token | Size / weight / tracking | Use |
|---|---|---|
| `display` | 44 / 700 / -0.03em | Hero "Your B2, unlocked." |
| `title` | 28 / 650 / -0.02em | Screen titles |
| `section` | 20 / 600 / -0.01em | Section heads |
| `body` | 16 / 400 / 0 | Body |
| `body-strong` | 16 / 600 / 0 | Emphasis |
| `caption` | 13 / 500 / 0.01em | Labels |
| `micro` | 11 / 600 / 0.06em uppercase | Technical eyebrows |
| `mono` | 12 / 400 | RCSP/firmware/log |
| `numeric` | 48 / 700 / -0.04em tabular | Battery %, EQ gain |

**Font:** system UI (`SF Pro` on Apple, `Roboto` on Android, `Inter`/`Noto Sans` on Linux); mono: `JetBrains Mono`/`SF Mono`/`Roboto Mono`. No display serif.

## 4. Spacing, shape, depth

- Space: 4 · 8 · 12 · 16 · 24 · 32 · 48 · 64.
- Radius: 14 (controls) · 20 (cards) · 28 (hero panels) · pill (999).
- Glass card: `bg(glass)` + 1 px `border` + top `highlight` line + 28–40 px blur + soft 24 px shadow.
- Only the product image gets a drop shadow: `0 24px 80px rgba(0,0,0,0.55)`.
- Elevation is colorimetric: `bg` → `surface` → `surface-2`; blur only for floating bars/sheets.

## 5. Components

- **GlassCard:** radius 20, 1 px border, top highlight, 20 px padding, optional accent edge.
- **PillButton:** primary red fill / ghost glass; 48 px min height; press scale 0.97.
- **GhostToggle:** 44×26 track, 20 px knob, red when on, spring 220 ms.
- **Segmented:** glass track, red selected pill, 44 px.
- **BatteryRing:** 220 px canvas ring, 12 px stroke, red under 20%, green charging, numeric center, dot-matrix ticks.
- **ProductHero:** 3D render, float 6 s ±7 px, red rim light, `0 24px 80px` shadow, no border.
- **EQGraph:** 20 Hz–20 kHz log axis, 10 draggable nodes, ±12 dB, red curve, glass grid.
- **DeviceRow:** icon, name, serial, status dot, chevron; 56 px.
- **UpdateCard:** version delta, size, changelog, progress, rollback.
- **FlasherLog:** mono, auto-scroll, severity color, copy button.

## 6. Screens

1. **Home** — product hero, battery ring, connection state, mode (BT/2.4G/USB), quick toggles (ANC, transparency, EQ, game), firmware chip.
2. **Sound** — 10-band PEQ graph, presets (Flat / Harman / Game / Audio), DRC/limiter, loudness, crossfeed, AutoEQ/REW import, per-unit profile.
3. **ANC** — ANC / Transparency / Off, level slider, wind reduction, experiment badge (1-mic), calibration.
4. **Controls** — button map (click/double/triple/hold/combos), remap, haptics, reset.
5. **Voice** — language, prompt set, per-event toggle, upload `.wts`, preview, restore stock.
6. **Device** — model, serial, firmware, codec (SBC/AAC/LHDC), battery, USB mode, factory reset.
7. **Update** — OTA check, changelog, download, install, rollback, BLAKE3 verify.
8. **Flasher** — USB device, backup, update, restore, verify, log; old-pair-only guard.
9. **Settings** — theme (dark only for v1), glass intensity, haptics, reduced motion, about, licenses.

## 7. Motion

- Page transition: 200 ms ease-out, 8 px slide + fade.
- Toggle: 220 ms spring (stiffness 320, damping 28).
- Battery ring: 600 ms spring on connect; pulse 1.6 s when working.
- Product float: 6 s sine ±7 px; red rim breathe 4 s.
- Press: scale 0.97, 90 ms.
- Reduce motion: disable float/pulse; keep opacity transitions.

## 8. Accessibility

- Contrast ≥ 4.5:1 for body, ≥ 3:1 for large text; muted on glass checked against worst-case backdrop.
- Touch targets ≥ 48 dp; 8 dp gaps.
- Focus ring: 2 px red, 2 px offset; keyboard reachable on desktop.
- TalkBack labels on every icon-only control; live regions for battery/update.
- Dynamic type up to 200%; layouts reflow, no clipped labels.
- No color-only state: icon + label + shape.

## 9. Performance (Android + desktop)

- GPUI GPU rendering; target 60 fps (120 where supported).
- Glass blur: only on floating bars/sheets and ≤ 3 cards per viewport; static surfaces use translucent fill + border instead of blur.
- Images: one hero PNG at 2× density; decode once; no per-frame scaling.
- Animations: GPU transforms only; no layout thrash; `with_animation` on stable nodes.
- Release profile: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`, `opt-level = 3` for UI, `s` for Android .so if size matters.
- Android: arm64-only for v1 (API 26+), Vulkan preferred, GLES fallback; `.so` stripped; APK AAB split by ABI.
- Cold start budget: < 400 ms to first frame on mid-range Android; < 150 ms desktop.
- Memory: < 120 MB Android, < 80 MB desktop idle.

## 10. Do / Don't

**Do**
- Let the product render own the Home screen.
- Use one red accent and achromatic everything else.
- Use glass only for floating layers; keep reading surfaces opaque.
- Keep the battery ring and connection state visible on every screen header.
- Label every estimate/measurement in the app's Lab section.

**Don't**
- No gradients as decoration (only product rim light and glass specular).
- No shadows on cards/text; only the product image.
- No more than 3 blurred layers at once.
- No second accent (blue/green/purple).
- No pure black `#000` canvas; use `#08090A`.
- No rounded-full cards; cards are 20–28 px, pills are for actions.

## 11. Agent prompt guide

> Build a GPUI screen on `#08090A`. Use `GlassCard` for floating panels, `PillButton` red for primary, ghost for secondary. Product hero on the right, battery ring top-right, status row under the title. Text: display 44/700, body 16/400, micro 11/600 uppercase. One red accent. Max 3 blurred layers. 60 fps target. All metrics labelled if they are estimates.

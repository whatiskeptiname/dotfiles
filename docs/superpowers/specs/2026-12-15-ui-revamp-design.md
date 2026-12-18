# UI revamp: calm, frosted, Apple-inspired desktop

Date: 2026-12-15 · Status: approved design (mockups: bar style "option 1", whole-desktop picture)

## Intent

The bar is hard to scan: icons are hard to find, it feels cluttered and
"too much info". Every reading and control must still be shown. The aim is
the same information, arranged so each thing is found at a glance, and a
desktop that looks modern and pleasing, inspired by macOS (not a 1:1 copy)
and by other people's sway/waybar setups.

## Goals

- Every current bar item stays visible (workspaces, CPU, GPU, memory, disk,
  battery, clock + pomodoro, media prev/now/next + visualizer, mic, volume,
  brightness, notifications, tray).
- Items are grouped into six floating pills, one per kind of thing, so each
  is found by shape and place.
- One visual family across bar, windows, launcher, notifications and the
  GTK panels (sound/brightness/pomodoro menus, display settings).
- Soft, modern look: rounded corners, frosted translucency, soft shadows.

## Non-goals

- A macOS clone: no dock, no global menu, no changes to keybindings or to
  what each item does when clicked/scrolled.
- Lock screen (swaylock), GTK app theme, cursor and icons: unchanged in this
  pass.
- Changing the OLED protection scheme (see Approaches: kept as is, for now).

## Anti-goals (failure even if it "works")

- Any reading or control lost or hidden behind a hover/click.
- Clicks no longer instant, or the hover lift / click bounce / scroll pulse
  animations broken (click.sh, bar_css.py hover-hold, battery-pulse.sh).
- Noticeable battery or GPU cost from effects.
- A config that no longer loads if SwayFX is removed again.

## Constraints

- sway 1.12 today; SwayFX comes from its official COPR (swayfx/swayfx),
  version 0.6, built on an older sway. Installing needs sudo, which only the
  user can run (one command at a time).
- `burn-in.sh` generates the live waybar config and CSS
  (/tmp/waybar-runtime.*) on every sway start: bar edge, side flip, order
  within groups, hue pair and wallpaper (with the frosted strip under the bar).
- Waybar 0.15 (supports `group/<name>` modules); GTK4 Python panels using
  gtk4-layer-shell (namespaces "bar-menu", pomodoro) and a normal window
  (displays.py, app_id dotfiles.Displays).
- OLED laptop screen: true dark backgrounds preferred.
- Never `swaymsg reload` the user's session without asking.

## Approaches considered

1. **OLED protection vs fixed layout.** A: fixed order, quiet protection
   (pixel drift, idle dim); B: fixed order, edge still swaps; C: keep today's
   shuffle and only restyle. **Chosen: C, "try first".** A/B stay open for a
   later pass.
2. **Compositor.** A: SwayFX (rounded windows, blur, shadows); B: plain sway
   (only self-drawn surfaces get the look). **Chosen: SwayFX.**
3. **Bar style.** Menu bar (flat strip), floating islands, grouped two-colour
   capsules. User liked C's colours and B's smoothness; of the hybrids
   (six pills vs three), **chosen: six pills with C's two colours.**

## Design (decided)

### Bar
- Transparent bar window, pills floating ~8 px from the screen edge and
  10 px from the sides; pill height ~34 px, fully rounded (radius = half the
  height), frosted: dark translucent fill (≈ rgba(22,18,38,.5)), 1 px light
  hairline border (≈ rgba(255,255,255,.1)), soft shadow; 8 px gaps between
  pills.
- Six pills, each a waybar group:
  1. workspaces (active one in a soft tinted rounded chip)
  2. system: CPU, GPU, memory, disk, battery
  3. clock (+ pomodoro when running), centred
  4. media: prev / now playing / next + visualizer
  5. controls: mic, volume, brightness, notifications
  6. tray (network, Bluetooth, …)
- Two colours per boot, as today's hue pair: icons in pill 2 use the "look"
  colour, icons in pills 4–5 the "click" colour; the clock its own blend
  colour. Values in near-white; secondary values (temperatures) dimmed.
  No underlines.
- Hover/click keep today's lift and bounce; additionally the item under the
  pointer gets a soft rounded highlight inside its pill.
- burn-in.sh keeps randomising: top/bottom edge, which side system vs
  media/controls go, the order inside the system and controls pills, the
  hue pair, and the wallpaper + frosted strip.

### Windows (SwayFX)
- 12 px corner radius; soft shadows; no title bars on tiled windows; gaps
  stay 10 px.
- Focused window: thin (≈1.5–2 px) outline in the "click" colour (set per
  boot with the hue pair); unfocused windows dimmed slightly instead of
  bordered.
- Blur behind translucent layers: waybar, rofi, swaync, the GTK panels.

### Launcher (Mod+d, rofi)
- Spotlight-like: centred frosted panel (~560 px wide, radius 16), large
  search line, results with app icons, selected row tinted in the "click"
  colour. Theme kept in the repo and symlinked.

### Notifications (swaync)
- Frosted cards, radius 16, app icon, bold title + dimmed body; the
  notification centre (Mod+n) in the same style. Config/style kept in the
  repo and symlinked.

### GTK panels (bar-menu, pomodoro panel, display settings)
- Same family: frosted card, radius 16, rows radius 10, selected row tinted
  in the "click" colour, sliders rounded with the "click" colour.

### Type
- Adwaita Sans (installed) for bar text, menus, launcher, notifications;
  the Nerd Font stays for icons and terminals.

## Calls made by the designer (user can override)

- SwayFX settings are applied at runtime by a small script only when the
  running sway is SwayFX, so plain sway still loads the same config cleanly
  (no unknown commands in sway/config).
- The frosted wallpaper strip under the bar stays (pills float over it).
- Dim of unfocused windows ≈ 10–15 %; shadow blur ≈ 20 px; blur radius
  modest, to keep GPU cost low.
- Adwaita Sans instead of Inter (Inter isn't installed).
- When burn-in.sh flips sides, the workspaces pill travels with the system
  pill, as workspaces travel with the sensors today.
- The bar's reserved space grows by the pills' margin (~8 px), so windows
  start a little further from the bar's edge.
- Tray icons are drawn by their apps and keep their own colours inside the
  tray pill.
- SwayFX needs its default (GLES2) renderer; this setup already uses the
  default (no WLR_RENDERER override), with `--unsupported-gpu` kept.

## Left to the builder

Exact pixel sizes, shades and opacities within the ranges above; how the
groups are expressed in waybar (groups vs CSS on adjacent modules) as long
as the six pills look and behave as designed; how burn-in.sh's colour
generation maps onto the two colours; layer namespaces for blur rules.

## Rollout and safety

- Build and check everything in the nested headless test session first
  (screenshots of bar, launcher, notifications, panels).
- Check the config under SwayFX before switching (`sway -C`).
- User runs, one at a time: enabling the COPR and swapping sway for swayfx.
  Rollback: swap back to sway; the config works on both.
- The look goes live only after the user agrees to a sway reload or a
  re-login.

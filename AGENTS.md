# Notes for agents

Sway + Waybar dotfiles for Fedora (Wayland). The bar's cells, menus and
panels are two Rust programs, `desk` and `desk-ui` (`rust/`); the rest is
bash. Everything reaches `~/.config` through symlinks into this checkout,
which can live anywhere.

## Setting it up

1. `./install.sh --dry-run` prints every change it would make; read it.
2. `./install.sh` installs the packages, builds the Rust programs and makes
   the links. It asks nothing, can run again any time, and moves a file in
   a link's place to `~/.config/dotfiles-backup/<time>/` instead of deleting
   it. Add `--with activitywatch,claude,...` only for the optional parts the
   user asked for (`./install.sh --help` lists them).
3. Exit codes: 0 done; 3 done except the steps under "Needs a person"; 1
   something failed (the output says what).
4. Steps needing sudo run only if sudo works without a password. Otherwise
   they're listed under "Needs a person" with the exact command: pass that
   list to the user as it is. Never ask for, store or type their password.
5. `./install.sh --check` changes nothing and must print "OK" (exit 0) once
   everything is in place.
6. The user then logs in to Sway, or presses Mod+Shift+c if it's running.
   Don't reload sway or restart their services yourself without asking.

Hardware-specific parts are applied only where they fit: `sway/environment`
(a hybrid laptop, other GPU as card1, NVIDIA as card0) and the swaync
drop-in (AMD beside NVIDIA). The sound filters (`sound/pipewire/`) apply
only to their own device (the Legion's speakers, the Simgot EW300 DSP) and
do nothing elsewhere. Details: `docs/install.md`, `docs/multi-monitor.md`.

## Layout

| Path | What |
| --- | --- |
| `sway/config`, `sway/scripts/` | Sway, and the scripts it runs (`burn-in.sh` builds the bar's config and colours on every start) |
| `waybar/` | The bar's config, style and scripts; `waybar/scripts/desk` and `desk-ui` link to `rust/target/release/` |
| `rust/` | `desk` (bar cells, watchers) and `desk-ui` (GTK 4 windows) |
| `rofi/`, `swaync/`, `swayosd/`, `cava/`, `starship/`, `icons/` | Launcher, notifications, popups, visualiser, prompt, icons |
| `sound/` | PipeWire filters: speaker tuning, EW300 correction, Headphones 3D (`atmos.sh` downloads its profile) |
| `activitywatch/`, `claude/`, `system/` | Optional: usage tracking, Claude Code hooks, udev and logind files |
| `tests/` | Checks; most run in a hidden headless sway |
| `bench/` | CPU and memory benchmarks, results in `bench/results/` |
| `docs/` | Installation, keybindings, features, displays, screen sharing |

## Changing things

- Build after changing `rust/`: `cargo build --release --manifest-path rust/Cargo.toml`
- Rust: `cargo test --release` and `cargo clippy --release --all-targets -- -D warnings` (in `rust/`)
- Python test helpers: `uv run --with pytest pytest -q tests/` (use `uv`, not pip)
- Desktop checks: `tests/*-check.sh` and `tests/cell-width-check.py`, each
  printing `ok ...` or `FAIL: ...`.
  They run in a hidden headless sway (`tests/nested-shot.sh`) with stand-ins
  for anything that would change the real desktop. Test windows and the bar
  there, never on the user's screen.
- `tests/install-check.sh` covers `install.sh`. Update `install.sh` when you
  add a file that needs a link in `~/.config`.
- End only processes you started, by PID. Never `pkill -f` a pattern, and
  never `pkill waybar` or `pkill cava` (`sway/scripts/stop-own.sh` ends this
  session's only).

## Rules

- The repo is public. Never commit personal data: names, e-mail addresses,
  IP addresses, host names, meeting or media titles, work or private project
  names. Screenshots and test fixtures use made-up data
  (`tests/readme-shots.sh` takes the screenshots that way).
- Never commit `~/.claude/settings.json`; `claude/settings.example.json` is
  the shareable part. `TODO.md`, if there is one, is the owner's: leave it
  uncommitted.
- One commit per finished change, with a message that says what it does for
  the user. No AI attribution trailers.

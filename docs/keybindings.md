# Keybindings

[← README](../README.md)

| Key | Action |
|-----|--------|
| `Mod+Return` | Terminal (kitty) |
| `Mod+d` | App launcher (rofi) |
| `Mod+Tab` | Window switcher: most recent first, the previous window preselected (rofi); with no windows open it says so, and that `Mod+d` opens the launcher |
| `Mod+c` | Google Chrome |
| `Mod+p` | VS Code |
| `Mod+o` | File manager (Thunar) |
| `Mod+n` | Toggle notification center (swaync) |
| `Mod+Shift+n` | Toggle focus mode (mute all notifications / DND) |
| `Mod+Shift+t` | Usage tracking off, or back on (on again at the next login) |
| `Mod+Ctrl+s` | Slow (eighth-speed) touchpad scrolling, or back to normal (normal again at the next login) |
| `Mod+Shift+p`, `XF86Display` | Display settings: arrange screens, resolution, refresh rate, scale, orientation (again: close it) |
| `Mod+Shift+s` | Screenshot — select region → annotate (grim+slurp+swappy) |
| `Mod+Escape` | Lock the screen |
| `Mod+Shift+Delete` | Power menu (rofi) |
| `Mod+Shift+c` | Reload sway config |
| `Mod+Shift+q` | Close window |
| `Mod+Shift+e` | Exit sway (with confirmation) |
| `XF86AudioRaiseVolume` | Volume up 5% (swayosd) |
| `XF86AudioLowerVolume` | Volume down 5% (swayosd) |
| `XF86AudioMute` | Toggle mute (swayosd) |
| `XF86AudioMicMute`, `Page Up` | Toggle mic mute, with a "Mic Muted" / "Mic Active" popup (swayosd) |
| `XF86MonBrightnessUp` | Brightness up 5% (`brightness.sh`, swayosd popup) |
| `XF86MonBrightnessDown` | Brightness down 5%, never below 1% (`brightness.sh`, swayosd popup) |

Mod is the Super (Windows) key. The media keys work on the lock screen too.

## Windows and workspaces

Sway's usual keys, unchanged:

| Key | Action |
|-----|--------|
| `Mod+h/j/k/l` or `Mod+arrows` | Focus left / down / up / right |
| `Mod+Shift+h/j/k/l` or `Mod+Shift+arrows` | Move the window |
| `Mod+1` … `Mod+0` | Workspace 1–10 (1–5 on the laptop screen, 6–10 on the external one) |
| `Mod+Shift+1` … `Mod+Shift+0` | Move the window to workspace 1–10 |
| `Mod+b` / `Mod+v` | Split the next window side by side / one above the other |
| `Mod+s` / `Mod+w` / `Mod+e` | Stacked / tabbed / split layout |
| `Mod+f` | Fullscreen |
| `Mod+Shift+space` | Float or tile the window |
| `Mod+space` | Focus between floating and tiled windows |
| `Mod+a` | Focus the parent container |
| `Mod+Shift+minus` / `Mod+minus` | Send the window to the scratchpad / show it again |
| `Mod+r` | Resize mode: `h/j/k/l` or arrows resize by 10 px, `Return` or `Escape` leaves |
| `Mod` + left drag / right drag | Move / resize a floating window |

## Power menu (`Mod+Shift+Delete`)
Lock · Shutdown · Reboot · Suspend · Exit Sway

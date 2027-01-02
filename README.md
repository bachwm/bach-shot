<div align="center">

<a href="https://bachwm.org">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">
    <img src="docs/logo-light.svg" width="240" alt="Bach">
  </picture>
</a>

<h1>bach-shot</h1>

Screenshots for Wayland in one small program.<br>Press a key, click a window or drag a region, draw on it, paste it.

</div>

![Drawing on a picture of the desktop: an ellipse, an arrow, a box, two labels, and the mist over a token](docs/drawing.png)

- **Pick.** The screens freeze. Click a window, drag a region, or press M for the whole monitor. Enter takes the active window and Esc cancels.
- **Paste.** The picture is already copied, and saved in `Pictures/Screenshots`. A small card shows it, with buttons to copy the picture again, copy its path, or edit it.
- **Draw.** Arrows, lines, boxes, ellipses, a pen, text, and a mist that hides what others should not see, right on the screen. What you drew can still be moved and resized.

![A window is picked while the rest of the screen is dark](docs/picking.png)

![The card with the copied picture](docs/card.png)

There is nothing to set up and nothing that runs in the background: it ends when something else is copied. It speaks English, Russian and Hebrew. Where `bach-theme` of a Bach newer than 0.3.0 runs, it takes the colours of your theme. Elsewhere it has its own.

## Where it works

| Desktop | Region, monitor, drawing | Click a window |
|---|---|---|
| Hyprland 0.55 or newer | yes | yes |
| sway | yes | yes |
| [Bach](https://github.com/bachwm/bach) | yes | yes |
| niri | yes | no, niri does not tell where its windows are |

Others work when they offer `wlr-layer-shell` and either `ext-image-copy-capture` or version 3 of `wlr-screencopy`. Copying needs `ext-data-control`. GNOME does not offer these.

## Install

It needs Rust 1.97 and libxkbcommon: `libxkbcommon` on Arch, `libxkbcommon-dev` on Debian and Ubuntu, `libxkbcommon-devel` on Fedora.

```bash
git clone https://github.com/bachwm/bach-shot
cargo install --locked --path bach-shot
```

This puts it in `~/.cargo/bin`. On Arch, `makepkg -si` in `packaging/arch` builds a package instead.

## Give it a key

Name the whole path, `~/.cargo/bin/bach-shot`, if your desktop does not find it.

Hyprland, in `hyprland.conf` or in `hyprland.lua`:

```
bind = , Print, exec, bach-shot
```

```lua
hl.bind("Print", hl.dsp.exec_cmd("bach-shot"))
```

sway:

```
bindsym Print exec bach-shot
```

niri, inside `binds`:

```
Print { spawn "bach-shot"; }
```

Bach, inside `keys` in `wm.kdl`:

```
bind "Print" run "bach-shot"
```

## Keys while drawing

| Key | Does |
|---|---|
| A, L, B, E, P, T, X | arrow, line, box, ellipse, pen, text, mist |
| 1 to 4 | the colour |
| [ and ] | thinner and thicker |
| F | a background behind the text |
| Shift | keeps a line straight and an ellipse round |
| Delete | removes what is chosen |
| Ctrl+Z | takes the last step back |
| Enter | done: saves and copies |
| Esc | goes back without the drawing |

## Where it comes from

bach-shot is the screenshot tool of [Bach](https://github.com/bachwm/bach), a Wayland compositor, made to work without it. What its windows are made of, such as the text, the shapes, the keyboard and the mouse, comes from Bach's library [`bach-kit`](https://github.com/bachwm/bach/tree/main/crates/bach-kit), which cargo fetches by itself.

It is under the GPL, version 3 or later. The fonts in it, Manrope and Heebo, are under the SIL Open Font License. Reports and changes are welcome: `cargo fmt`, `cargo clippy --all-targets` and `cargo test` are the checks.

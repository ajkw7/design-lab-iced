# design-lab-iced

Design-language visualiser in [iced](https://iced.rs) 0.14. It started as a Liquid Glass prototype and now covers several surface styles.

## Quick start

```sh
cargo run --release
```

The page scrolls when the window is too short for it.

## Styles

- **Glass (10):** ultra-thin, thin, regular, thick, forced dark, forced light, clear, frosted, tinted, neon.
- **Other design languages (7):** neumorphic, brutalist, brutal pop, flat, material elevation, clay, terminal.
- **Native desktop (4):** macOS window, macOS sidebar, Windows 11 (Mica) and Windows acrylic, with traffic-light or caption-button chrome in the preview.
- **Live sliders** for opacity, border alpha and width, highlight, radius, shadow alpha/blur/offset X/Y, emboss (the opposing light shadow used by neumorphism and clay) and tint hue/amount. Picking a preset reloads its values. Toggling dark/light keeps the sliders you moved and reloads the rest. "Reset to preset" discards slider edits.
- **Saved styles:** name the live style to keep it for the next session. It is stored as its preset plus the sliders you moved, so it works in dark and light.
- **Backdrops:** cards, orbs, stripes (animated) and solid. Non-glass presets switch to solid automatically.

## Saving and exporting

Saved styles are in `design-lab-iced/styles.json` under `%APPDATA%` (Windows), `~/Library/Application Support` (macOS) or `$XDG_CONFIG_HOME`, by default `~/.config` (Linux). A file that is damaged or from a newer version is not loaded, and is copied to `.bak` before a new one is written.

**Copy as Rust** puts the live style (preset plus slider edits) on the clipboard as a `GlassStyle` literal, which only this app understands. For use elsewhere:

- **iced container:** an `iced::widget::container::Style` literal. An iced container has one shadow, so the emboss is left out, with a comment saying so.
- **CSS:** declarations, with the emboss as a second `box-shadow`.
- **JSON:** the slider values, plus the final `background` and `text` colours. Colours are `#rrggbbaa`.

## Contrast

The preview shows the WCAG contrast ratio of its text, at its lowest over any colour in the current backdrop. The text uses the style's own colour while that meets AA (4.5:1), otherwise whichever is most readable of that colour, white and dark ink.

Primary buttons use the style's accent (or its ink colour, or a default blue) with a label picked for contrast. The animation clock only runs while the backdrop moves.

## How it works

Every style is one `GlassStyle` struct, so adding a language means adding one match arm in `Material::style`.

iced has no backdrop-filter or OS-vibrancy hook, so the glass is alpha-blended translucency with a specular border and shadow, not a blur. Neumorphism needs two shadows per surface, which iced does not offer, so it is drawn as two nested containers.

## Testing

```sh
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

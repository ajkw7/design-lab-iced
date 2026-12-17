# design-lab-iced

Design-language visualiser in [iced](https://iced.rs) 0.14. It started as a Liquid Glass prototype and now covers several surface styles.

- **Glass (10):** ultra-thin, thin, regular, thick, forced dark, forced light, clear, frosted, tinted, neon.
- **Other design languages (7):** neumorphic, brutalist, brutal pop, flat, material elevation, clay, terminal.
- **Live sliders** for opacity, border alpha and width, highlight, radius, shadow alpha/blur/offset X/Y, emboss (the opposing light shadow used by neumorphism and clay) and tint hue/amount. Picking a preset, or toggling dark/light, reloads its values. "Reset to preset" discards slider edits.
- **Backdrops:** cards, orbs, stripes (animated) and solid. Non-glass presets switch to solid automatically.

```sh
cargo run --release
```

Every style is one `GlassStyle` struct, so adding a language means adding one match arm in `Material::style`.

iced has no backdrop-filter or OS-vibrancy hook, so the glass is alpha-blended translucency with a specular border and shadow, not a blur. Neumorphism needs two shadows per surface, which iced does not offer, so it is drawn as two nested containers.

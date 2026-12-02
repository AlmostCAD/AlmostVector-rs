# Notice

This directory is a copy of the `craft-theme` crate (`crates/theme`) from
https://github.com/storytold/craft-libs at revision
`b0d422cf0c23baccdaca314b916458a89c0952e0`, under the same license
(`MIT OR Apache-2.0`, see the `license` field in `Cargo.toml`).

The only changes from the original:

- The display names of four built-in themes (the `name` field in their JSON
  files under `themes/`). Theme ids and all colors are unchanged.
  - "ArtCraft" -> "Sky" (`themes/artcraft.json`)
  - "VectorCraft Modern" -> "Ember" (`themes/vectorcraft-modern.json`)
  - "VectorCraft Modern Medium" -> "Ember Medium" (`themes/vectorcraft-modern-medium.json`)
  - "Adwaita" -> "Slate" (`themes/adwaita.json`)
- `Cargo.toml`: fields and dependencies that used `workspace = true` now carry
  the literal values from the craft-libs workspace at that revision, and the
  `[lints]` table is removed.

It is used through a `[patch]` entry in the root `Cargo.toml`.

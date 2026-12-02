# AlmostVector: a fork of VectorCraft

AlmostVector is based on VectorCraft (MIT OR Apache-2.0).

Upstream: https://github.com/storytold/vectorcraft (git remote `upstream`).

## What changed, and why

### Brand removal

The upstream brand terms (`docs/brand/LICENSE-brand.txt`, removed with the files) require a modified
version to remove the upstream brand's name, wordmark and mark and not to present itself as made or
endorsed by the brand's owner. So this fork:

- deleted `docs/brand/` (all logo files and the brand licence text) and every use of those images
  (README header and footer, the app's own use of the mark);
- removed the brand name from everything a user sees: UI strings, About, Help menu, web page title, the
  README, the Windows install-folder default, installer metadata, the translation catalogs;
- removed the community links and menu items instead of repointing them: the Discord title-bar button,
  Help > Discord, Website and app-page items, the About community links, the installer's about, help and
  update URLs, the AppStream homepage and contact URLs, the README community sections;
- turned the update check off: Help > Check for Updates is gone and the updater is never created, so the
  app never asks any release feed for anything. The start-up check setting is forced off;
- removed the folder probe for the brand's sibling apps (Windows `ArtCraft\PhotoCraft`) and the Flatpak
  permission for the brand launcher's versions folder;
- removed the release workflow's secret for the upstream services dispatch.

The upstream copyright notices stay: `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION*` and
`licenses/` are unchanged (they still name the upstream brand and the deleted files; that is why a search
for the brand name finds them).

### Rename

What a user sees is called "AlmostVector" instead of "VectorCraft": window and app titles, About, Help,
CLI and app `--help`, the web page title, shortcuts, the Windows product details, Start Menu and desktop
shortcuts, the macOS bundle display names, the Linux desktop entry and AppStream name, and the creator /
producer written into exported files (PDF, EPS and AI, glTF, the native file's `generator`). Readers still
accept the old `VectorCraft` generator and creator strings. Publisher, vendor and manufacturer are
"AlmostWorks". The Windows installer has a new UpgradeCode, so it does not upgrade an upstream install.

About says: "AlmostVector is based on VectorCraft (MIT OR Apache-2.0)."

### File ending

AlmostVector saves its drawings as `.avec`. Files ending `.vectorcraft` (and the older `.drawcraft`) still open as normal
native files, and Save writes them back to the same path. The format id `vectorcraft` and the `format` name inside
the file are unchanged.

### Icon

The app icon (`assets/app-icon/`: `.ico`, `.icns`, PNGs, SVG wrappers, Nightly variants) is the AlmostCAD
swirl, the artwork of the AlmostVector project owner, all rights reserved (`assets/app-icon/LICENSE.txt`).

### Link to the upstream project

There is no link to the upstream project in Help, About or the CLI. The Help menu item "VectorCraft on
GitHub" and its commands `help.github` and `help.links` were removed (with `community.rs` and the
engine's `cmd/help.rs`). About holds one plain line, "AlmostVector is based on VectorCraft
(MIT OR Apache-2.0).", and this file and the README say the same.

### Second rename pass: what it renamed

- Settings, data and log names: the settings folder (`AlmostVector` / `almostvector`), the portable
  markers (`AlmostVector.portable`, `AlmostVectorData`), `window.json` next to the preferences, log files
  (`almostvector.log`), the Windows install folder (`AlmostWorks\AlmostVector`), the macOS bundle,
  executable and icon names, the plugin-grant keychain service and the Windows registry/hook names.
- Names users meet: the preset "AlmostVector Default" (PDF) and "AlmostVector Defaults" (shortcuts),
  "AlmostVector Templates", "AlmostVector Preferences.json", "AlmostVector Shortcuts.*", the preview and
  Save for Web folders, the script temp folders, the generic CMYK profile name, the composite font sample.
- Identifiers: app id, icon, desktop, AppStream, MIME and Flatpak files are `com.almostworks.almostvector*`
  (document MIME type `application/x-almostvector`, template `application/x-almostvector-template`).
- Files and markers written: recovery copies, `Arrowheads.avec`, `Bevels.avec` and the editing copy
  inside PDFs end in or are named for `.avec`; EPS `%AlmostVector_BeginData`/`EndData`, the AI symbol keys,
  the legacy-AI procset, the PDF plate and clip markers and the PNG/TIFF clip keyword are written in the
  new spelling.
- Still read: every old marker and name above (EPS and AI data sections, symbol keys, procset, plate and
  clip markers, clip keyword, the editing-copy file name, "VectorCraft Default(s)", the old generic CMYK
  name, `.vectorcraft` and `.drawcraft` files). Tests cover each.
- Removed: the Help item and commands above, the AppStream bug-tracker, help and screenshot URLs, and the
  GPU help text's upstream link.

## Names that stay VectorCraft's, on purpose

Crates (`vectorcraft-*`), Rust identifiers, module paths, the `vectorcraft` executables and the release
asset names built from them, the file format id `vectorcraft` and `"format": "vectorcraft"`,
`window.vectorcraft` and the MCP server name, environment variable names, and upstream-history comments
are unchanged: renaming them would turn every upstream change into a merge conflict. The plug-in grant
HMAC domain string (`b"VectorCraft plug-in grants v1\0"` in `grant_keys.rs`) is also unchanged: it is a
cryptographic domain separator that is never shown, and changing it would invalidate every stored grant.
Provenance lines in `ASSETS.md` ("VectorCraft contributors") keep naming the authors.

## Licenses of what the program is built from

`tools/third_party_licenses.py` reads `cargo metadata` and writes `licenses/crates/<name>-<version>/` (the
license texts each package ships) and `licenses/crates/INDEX.md` (every package, its license and the option taken
where it offers a choice). Run it again after a dependency changes; it fails on a package with no license text
or with a license outside the permissive list. The upstream `NOTICE` stays byte for byte as upstream has it, so two
licenses it does not mention are recorded here:

- **MPL-2.0: `option-ext` 0.2.0**, reached through `dirs-sys`. It is used unmodified, as published on crates.io
  (https://crates.io/crates/option-ext/0.2.0, source https://github.com/soc/option-ext). Its MPL-2.0 text is
  `licenses/crates/option-ext-0.2.0/LICENSE.txt`. The MPL's file-level terms apply to that crate's files only.
- **CDLA-Permissive-2.0: `webpki-roots` 1.0.12**, reached through `ureq`. It is data (the root certificate list);
  the agreement's text is `licenses/crates/webpki-roots-1.0.12/LICENSE`, which has to travel with it.

Other choices the list records: `self_cell` is taken under Apache-2.0 (it offers GPL-2.0-only too), and `r-efi`
under MIT. `jpeg-encoder` is `(MIT OR Apache-2.0) AND IJG`; the IJG note is in `licenses/jpeg-encoder-0.6.1/` and
`licenses/crates/jpeg-encoder-0.6.1/`. A few crates publish no license file; for those the list keeps the text of the
same crate's other version, of a sibling in the same repository, or the license's standard text with the holders
from the crate's `authors`, each with a `SOURCE.txt` in `tools/license-fallbacks/`.

## Pull upstream updates

```sh
git fetch upstream && git merge upstream/main
```

Expect conflicts in the UI menus, `chrome.rs`, `credits.rs`, `updates_ui.rs`, the i18n catalogs, the README and the packaging files. Rename any new user-visible "VectorCraft"
string; do not take new links to the brand's sites, community or update servers.

## Not done / to know

- The screenshots in `docs/images/` were made upstream and still show its names and art. Retake them
  before publishing.
- `.github/workflows/` still call upstream's reusable workflows and signing policy; replace them in the fork.
- Builds are not code-signed.

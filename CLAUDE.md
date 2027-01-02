# Tapete project instructions

**Tapete** (formerly Proxy Builder; the name changed in 4.0.0, plan `plans/20261109 - tapete/`) is a desktop
and Android app (Tauri 2 + Rust + React/TypeScript) to prepare, test and play Magic: The Gathering decks:
library, statistics, game table (solo, local or online), friends with encrypted messages, card editor and
print-ready PDF. It started as a clone of fabricard.net (MTG Proxy Tool) as an application.

🛑 **No trace of the old name** (Pablo, 2026-12-15, over what was decided on 2026-11-09): since 4.3 everything that is
written, sent or shown says `tapete`. What 4.2 and earlier wrote is **still read**: never remove a `LEGACY_*` or
`EARLIER_*` without Pablo. The whole table is in the wiki (`Rename-to-Tapete.md`).

| What | Now | Earlier, still read |
|---|---|---|
| Deck file and its `FORMAT` (`package.rs`) | `.tapdeck`, `tapete-deck` (version 4) | `.pbdeck`, `proxy-builder-deck` (≤ 3) |
| Codes (`net/code.rs`) | `TP1-`, `TPD1-` | `PB1-`, `PBD1-` |
| ALPN (`net/node.rs`) | `tapete/{table,img,deck}/1` | `proxy-builder/{mesa,img,deck}/1`: both are offered (`node::connect`) and accepted (`is_table`…) |
| mDNS service (`transfer/discover.rs`) | `tapdeck` | `pbdeck`, announced and searched too |
| `FILE_KIND` of the exported identity | `tapete-identity` | `proxy-builder-identidad` |
| `localStorage` | `tapete.*` | `proxybuilder.*`, moved by `lib/storage-keys.ts` |
| Program, package, crates, variables, log | `tapete`, `tapete_lib`, `tapete-core`, `TAPETE_*`, `tapete.log` | `/usr/bin/proxy-builder` is a script of the packages: 4.2 reopens itself by that path after updating |

🛑 **What still cannot be renamed**, because whoever already has the app would lose something:

| What | Where | What would break |
|---|---|---|
| Identifier `com.estigio.proxybuilder` and the data folders that come from it | `tauri.conf.json`, Android | Android does not install over it (and uninstalling deletes the library); on desktop decks and identity are “lost” |
| Signing keys of the updater and of the APK | outside the repo and GitHub secrets | Nobody would receive any more updates |
| `KEY_ALIAS` `proxy-builder-identidad` (Android Keystore alias) | `plugins/android-extra/…/AndroidExtraPlugin.kt` | The sealed identity would not open and would be lost for good |
| `proxybuilder://` scheme, accepted next to `tapete://` | `deep_link.rs`, `tauri.conf.json`, AndroidManifest | Links already sent would stop opening the app |
| The worker class names of 4.1 and 4.2 | `LegacyWorkers.kt` | Notifications with the app closed, from the update until it is opened |

**The plan that rules** is in `plans/20261012 - mtg-proxy-builder/` (outside
git, only on the local disk): the master plan and the sub-plan of Phase 4 (image
and PDF engine). Before touching something big, read the plan step that covers it.

## Architecture rules

- 🛑 **Everything heavy lives in Rust** (Pablo, 2026-10-12): list parsing,
  Scryfall, downloads, cache, page geometry, image processing, PDF and
  statistics. React only paints and keeps screen state.
- 🛑 **A single geometry for screen and paper.** `PagePlan` (in millimetres)
  is computed by `tapete-core::layout` and consumed by the preview and the PDF. The
  screen never recomputes positions on its own.
- 🛑 **Deck images live in the blob store**
  (`app_data_dir/blobs/`, by SHA-256), not in the cache: decks depend on
  them. The cache (`app_cache_dir/renders/`) only keeps derivatives and can be
  deleted without losing anything.
- 🛑 **The preview unmounts the images of the pages that are not visible**
  (IntersectionObserver with `root` = viewport of the `ScrollArea`).
- `src-tauri/crates/tapete-core` is pure: no Tauri, no network, no database.
  It has its own errors; the app converts them to `AppError`.
- `src-tauri/src/lib.rs` only starts up and registers commands; each area in
  `src-tauri/src/commands/<area>.rs`. It must not grow.
- Errors: commands return `Result<T, AppError>` (`{ code, params }`);
  the screen translates them with `useLang().message(e)`. Rust never writes prose
  for the user. An HTTP failure is always built with `error::network_error` or
  `error::http_status_error` (never `Network` by hand): they give the `reason` (`connection`,
  `timeout`, `response`, `refused` = 401/403 from Cloudflare/VPN, `status`) and
  record it in `tapete.log` with the whole chain of causes.
- Shared types: `#[derive(TS)] #[ts(export)]` in Rust, and `pnpm bindings`
  writes them to `src/bindings/` (they are not edited by hand).
- The screen talks to Rust ONLY through `src/lib/ipc.ts` (`call()`), never with a
  bare `invoke`.
- The web view does not go out to the internet: all networking is done by Rust. Exception: the tweakcn
  community gallery goes in an iframe of the themes dialog (Pablo, 2026-11-23; `frame-src https://tweakcn.com`
  in the CSP); the theme is still downloaded by Rust.
- 🛑 **TLS goes in a single place**, `src-tauri/src/tls.rs` (Pablo, 2026-11-02): no
  `reqwest::Client::builder()`, `with_platform_verifier` or `CaTlsConfig::` outside it
  (a test watches this). On desktop, the system verifier; on mobile, the embedded
  Mozilla certificates, because the system one panics on Android
  without its Kotlin part. It covers the HTTP clients (also the friends server one),
  the updater and the iroh node.
- 🛑 **NVIDIA froze the web view, and then nothing closed the window** (Pablo, 2026-12-08): with the
  proprietary driver (580), WebKitGTK 2.52 painting with Skia on the GPU hung the web process inside
  `libnvidia-eglcore` within minutes at the table (every `coredumpctl info` of `WebKitWebProcess` showed it).
  `webkit_env.rs` (first line of `run()`) sets `WEBKIT_SKIA_ENABLE_CPU_RENDERING=1` if `/proc/driver/nvidia/version`
  exists and the person did not set it. And since closing is decided by the screen (`onCloseRequested`), a hung
  web view left a window nothing could close: `confirm-close.tsx` answers `app_close_seen` first thing and, without
  that answer in 4 s, `lifecycle.rs` saves the game from Rust and exits by itself.
- 🛑 **Every command that reads or writes a file chosen by the person goes through
  `src-tauri/src/file_access.rs`**, never `std::fs` on a dialog path: on Android it is a
  `content://` (it is copied to the cache to read; it is written in the cache and copied to the destination).
  No extension or folder: the format and the name arrive as a parameter.
- 🛑 **The identity key on Android is sealed** with the Android Keystore (`identity/key.sealed`, `net::identity::Vault`, `android::vault`) and left out of the automatic backup (`res/xml/backup_rules.xml`, `data_extraction_rules.xml`). Whatever is found in clear text is sealed at startup, and it is never deleted without first checking that the sealed one opens and gives the same key: a lost identity cannot be recovered.
- 🛑 **What only Android does** (share, keep the screen on or full screen, `multicast`,
  install an APK, name of a `content://`) is in `plugins/android-extra/` (Kotlin) and is
  called **only from Rust** through `src/android.rs`; on desktop they are no-ops or `Unsupported`.
  The screen asks “mobile?” with `lib/platform.ts`.
- 🛑 **Stored and exchanged data are in English since 4.1.2, and the 4.1 names must keep being read.** The
  `compat-4.1` fixtures (in `src-tauri/tests/`, in `tests/` of `tapete-core` and `table_engine`, and in
  `src/lib/__tests__/`) are never regenerated. Where the old names are: `serde(alias)` on members and
  variants, and `legacy_tags!` for the tag keys (`table_engine/src/legacy.rs`); the migrations
  `store/migrations/0013_english_names.sql` and `0014_english_settings.sql`; `data_folders.rs` (data folders
  and files); `net/identity.rs` and `net/profile.rs` (identity and profile folders);
  `tapete-core/src/design/pack_legacy.rs` (frame packs of formats 1 to 3); `lib/stored-prefs.ts` (what is
  inside `localStorage`); `features/table/sparring/texts.ts` (saved games); and in Android
  `FriendNotificationsWorker.kt` and `AvisosAmigos.kt`.

## Design (inherited from judlex)

The factory theme is **Nature**, a green like the logo (Pablo, 2026-11-10): `lib/initial-theme.ts::DEFAULT_THEME` leaves it saved before mounting if there is none, because `theme-provider.tsx` (read-only) brings `amber-minimal`. The judlex theme system as is: `src/themes.css` (tweakcn),
`src/lib/themes.ts`, `components/theme-provider.tsx`, Hera/Zeus skins,
materials. Radius 14 px, density 10 px (`p-2.5`/`gap-2.5`), base text
`text-xs`, scroll always with the shared `ScrollArea` (never
`overflow-auto`), lists whose items have a border or ring get padding
(`p-1`) so they are not clipped, no native `title=` (it goes with `<Tooltip>`; watched by
`pnpm check:title`), and scrolling is tested on WebKitGTK, not on Chrome.
🛑 A CSS `round()` needs `@supports`: an Android WebView of Chrome 124 or older lacks it, and the sharp-text rule of
`index.css` without the guard left everything centred with `translate(-50%)` out of place (Pablo, 2026-12-13).
Text is not selectable (`src/index.css`, Pablo, 2026-10-20): only the
fields and the copy boxes, which carry `select-text`.

**The highlight of the chosen tab slides** (Pablo, 2026-12-22; `components/sliding-tabs.tsx`, geometry in `lib/tab-slide.ts`):
mounted once, it works by itself in every `ToggleGroup` and `TabsList`; another bar that is a single piece asks for it with
`data-sliding-tabs` on its group. While it moves, a copy of the group with everything lit lies on top and what moves is its
`clip-path`, so no label is ever unreadable; at rest there is nothing. 🛑 Only where it looks right: the tabs that are separate
buttons, each with its own frame (life screen, hand of the phone), change at once.
🛑 **A group of tabs is never split in two rows** (Pablo, 2026-12-22): no `flex-wrap` in a `ToggleGroup` or `TabsList`. Options with long texts use
`StackingToggleGroup` (`components/stacking-toggle-group.tsx`): one row if they fit, otherwise all of them in a column (it measures itself).

🛑 **Something that is turned on and off among menu rows with an icon** (Pablo, 2026-12-23) is a `ContextMenuToggleItem`/`DropdownMenuToggleItem`
(`components/menu-toggle.tsx`; `SheetToggle` on the phone): icon in line with the others, check on the right and the row lit with the primary
colour. shadcn's `CheckboxItem`, with its gap on the left, only where every row is one.
🛑 **In a grid of cards nothing animates `opacity`** (Pablo, 2026-12-23): WebKitGTK gives it a layer of its own, rounds again the cells below
(they measure fractions of a pixel) and the whole column jumps on pointing at a card. It is dimmed with a veil (`bg-card/55`, `transition-colors`).

**Icons: Iconify** (Pablo, 2026-10-29), as on the web: `<Icon
icon="prefix:name">` (`components/icon.tsx`), never `lucide-react` outside
`components/ui/` (read-only). The ids written literally are bundled
(`pnpm icons` → `src/lib/icons/bundled.ts`, from `@iconify/json`; `pnpm
check` fails if it is not up to date); game things, with `game-icons:*`. The ones
the person chooses: `components/icon-picker.tsx` (today, the icon of
tags), which Rust requests from the Iconify API (`icons.rs`, `ALLOWED`) and
keeps in `app_data_dir/icons/chosen.json` (catalogue in cache).

**Mobile and tablet** (Pablo, 2026-10-25 and 2026-11-02; plan `plans/20261025 - version-movil/`): a
single interface that changes with the form factor, never separate screens; the desktop does not change.
- Form factor with `useFormFactor()` (`lib/form-factor.ts`): `size` by width (< 640 phone, < 1024
  tablet; with a finger and short side < 600 dp it is a phone, like `sw600dp`), `touch`, `horizontal`;
  it puts `data-form-factor` and `data-touch` on `<html>`. `VITE_TAPETE_FORMATO=phone|tablet` forces it
  in development (with `minWidth: 960` on desktop the phone layout would not be seen). In touch the text
  goes at 108 % (`html[data-touch]` in `index.css`; at 116 % everything came out huge, Pablo,
  2026-11-03), buttons, fields and menu rows measure ≥ 2.5 rem and the shell respects the
  safe areas (`env(safe-area-inset-*)`, `dvh`, and `lib/keyboard.ts` for the keyboard). A
  button with `WithTooltip` does not carry `data-slot="button"` (the CSS covers `tooltip-trigger`).
- 🛑 **On Android the app is always full screen** (Pablo, 2026-11-03):
  `MainActivity.kt` hides the system bars (and repeats it on regaining focus) and leaves
  the notch and the keyboard outside with a margin on the WebView's view, which receives the safe
  areas as 0. 🛑 Edge to edge (Android 15+) the system does not shrink the window: without that margin the
  keyboard covers what is being typed (Pablo, 2026-11-04). Sideways with the keyboard only ~150 dp remain:
  whatever is not the field is hidden with `landscape:[[data-form-factor=phone][data-keyboard]_&]:hidden`. There is no full screen button on the phone. No document
  on the phone scrolls horizontally (`scrollWidth === innerWidth` on every screen).
- Common mobile pieces, so that everything looks the same: the top bar is
  `components/top-bar.tsx`; a menu or panel that slides up, `MenuSheet`
  (`components/menu-sheet.tsx`: 3 rem header with title and X, scrolling body;
  `MenuRow`, `MenuButton` “⋯” for secondary things); a deck's menu, `DeckMenuButton`; the
  name of a deck, `useDeckName()` (the factory one, in the current language; also in the
  file name, `safeName`). In touch, every `ScrollArea` of a dialog is a grid and
  the dialog has `overflow-y: auto` (`index.css`): a sheet or dialog never cuts off what does not fit.
- **Nothing only with the mouse** (`pnpm check:touch`): every `onPointerEnter`/`onMouseEnter`/
  `onPointerLeave`/`onContextMenu`… carries `// touch: …` (on its line or the three before it)
  saying how it is done with a finger: long press (500 ms, ≤ 8 px: `useLongPress`/
  `LongPress`; Radix already does 700 ms in `ContextMenu`), a tap or a “⋯” button. One
  gesture per element: “hold to drag” is not mixed with “hold for the menu”
  (slots are dragged by a handle; table cards, on moving more than 8 px).
  A global `keydown` treats `e.target` as possibly `document` (`instanceof Element`).
- Dialogs: `AdaptiveDialog` (full screen on phones; short notices, `compact`),
  never a bare `DialogContent` (except `ConfirmDialog`); panels: `Sheet`; with a finger the focus stays on the dialog, so the
  keyboard does not open by itself (a dialog only for typing: `autoFocus` on its field; 🛑 a menu that is closing takes the focus back, and `ContextualContent` and `AdaptiveDialog` are what prevent it); a dialog with sections
  uses `SectionList` + `SectionBar` and `onEscapeKeyDown={backOnEscape(…)}` for
  “back” (`registerBack` does not reach with a dialog open); with switches or checkboxes,
  `unsavedChanges={false}`. Tailwind with arbitrary variants, whole classes.
- Android “back” (`lib/back.ts`): closes the top Radix layer; otherwise, the last
  `registerBack` that handles it; otherwise, “Press again to exit” (`app_exit`).
- Tooltips: those that carry information → `WithHelp`/`TapHelp` (in touch, an “ⓘ” that opens
  a `Popover`); an icon button always carries `aria-label` (holding it pressed shows its
  name: `touch-labels.tsx`); menu shortcuts, with `ContextMenuShortcut`/
  `DropdownMenuShortcut` (the CSS hides them in touch). A tutorial step that names the
  mouse or the keyboard carries `touch: { text }`.
- 🛑 **On the phone, the same options as on desktop** (Pablo, 2026-11-04; it supersedes
  the “reduced Design on mobile” of 2026-10-25): what does not fit is redistributed, not removed. Each stacked row
  costs height, and sideways there are only ~360 dp: the tab bar turns into a rail (`MobileBottomBar`
  with `side`) and the main thing (the card, the cards of a list, the decks) keeps the screen.
- 🛑 **Context menus on the phone slide up as a sheet** (Pablo, 2026-11-05): Radix places them next to the finger
  and only shifts them vertically, so an 18 rem one does not fit on a 411 dp screen if you touch between 25 % and
  65 % of the width, and it goes off screen. `index.css` (`data-form-factor="phone"`) puts them at the bottom, full width and with
  the background dimmed, and the submenu slides up as a second sheet. Every `ContextualContent` inherits it: do not use `side`, `align`
  or widths meant for the pointer, and a new menu is tested on the emulator tapping left, centre and right. The card's «⋯» opens
  the whole menu through `useOpenCardMenu`, never by sending a `contextmenu` (with a finger that is the action ring).
- 🛑 **The phone is tested in every case, not by eye** (Pablo, 2026-11-04: “it has to look good on
  mobile in every case”): each screen and dialog, upright (411×914) and sideways (914×411), **with data**
  (results, long lists), with the keyboard and after rotating; on the emulator, over CDP, with a script that
  walks the open dialog and warns of `scrollWidth` > width, elements off screen and containers
  with horizontal scroll (and then the screenshots, for what a script does not see). Traps already found:
  a button with a tooltip that must shrink carries `min-w-0` (the touch minimum of `index.css` respects it); the
  inner `div` of the Radix `ScrollArea` is `display: table` (in touch dialogs it is forced to block); a
  `flex-col` `<button>` carries `items-stretch` or its `truncate` does not cut; grids, `minmax(0,1fr)`; sideways
  neither descriptions nor stacked footers fit (`index.css`, `orientation: landscape`).
- Designing on the phone is the same `Form` (six tabs): upright, the card (`DesignPreview` with
  `compact`: language, faces, margin and notices float at its sides) and the form below; sideways, the
  card at full height (`cardColumnWidth`) and the form on the right, in a single grid so that
  rotating does not mount the form again; the bar's tools, in the “⋯”. With the keyboard (`data-keyboard`) the footer is hidden. The editor of a list
  (`table/lists/game-list-dialog.tsx`) has “Commander” and “Cards” in tabs. Gestures on the card are counted per
  frame (`design/gestures.ts`); the `visualViewport` things, in `use-visible-height.ts`.
- The table on the phone is decided with `useMobileTable()`: one board at a time (`mobile` mode of
  `board-layout.ts`, which is neither chosen nor remembered), seat bar, “Hand” and life
  screen. Reading a card large, always through `useEnlarge`/`enlargeHandlers`
  (`table/enlarge.ts`), never a bare `onPointerEnter`; on the phone it is painted with
  `MobileEnlargedCard` (`table/mobile-enlarged-card.tsx`: whole, `object-contain`, the X outside the card).
  A card that is not on the table (a token to create, no `CardId`) goes through `useLooseEnlarge` (`table/loose-view.tsx`;
  with a finger, holding it, because a tap creates it).
  The table bar on the phone uses `MOBILE_BUTTON` (36 px, compact on purpose); the mulligan
  in landscape goes in one row (`cardInRow`); “Play” on the phone keeps in view the mode, format,
  list and one button, and the rest (name included) goes to the “Game options” sheet
  (`table/mobile-entry.tsx`). Battlefield cards go in a
  zoomable layer (`table/gestures.ts::withView`): never convert positions with `layout.battlefield` by
  hand; `touch-action: none` only on the board. A tooltip with information uses
  `TapHelp` or visible text.
  “Finger” is only `pointerType` `"touch"` (`!hasHover`): the stylus behaves like the mouse. With
  shared life (2HG), a team is a single target (`mobile/life-logic.ts`). 🛑 While the seat bar is open the battlefield starts
  after it (`seatBarWidth` → `layoutBoard`'s `left`): the engine places cards from the left and they ended up under it. A card is placed
  with `cardToPx`, never the bare `posToPx`: on a phone the engine's first spot (6 % of the width) left it half outside.
- On the phone there is no “close”: on going to the background everything is saved (`lib/lifecycle.ts` the
  deck and the card; `lifecycle.rs` the game) and on coming back the iroh node calls `network_change()`
  (never `install_android_jni_context`: tao already does it and twice panics).
- Read-only (inherited from judlex), besides `components/ui/`: `theme-provider.tsx`,
  `native-tooltips.tsx` and `smooth-scroll-client.tsx`.

Texts: always through `t()` with the source string in English; the translation goes
in **the 15 dictionaries** `src/i18n/<code>/<area>.json` (`en`, the source, which repeats each string; `es`, `fr`, `de`,
`it`, `pt`, `ro`, `pl`, `nl`, `ru`, `uk`, `ja`, `ko`, `zhs`, `zht`; Pablo,
2026-10-21), with the terms of `src/i18n/GLOSSARY.md`. A string with
`{n}` that counts goes as a plural (`{ one, few, many, other }`, the categories
of `Intl.PluralRules` of each language) and `n` is passed as a number, not
formatted; English too: its plural goes in the `en` dictionary
(`i18n-add.py` writes it if given `"en": { one, other }`, whose `other` is the source). The same English text
that needs two translations takes a context in the key (`Storage##counter`), which is never shown.
`pnpm i18n` fails if any is missing in any language, if an
`{x}` is lost or if a plural lacks a form. The table of languages
(code, own name, flag, locale, whether there are printed cards) is
`src/lib/languages.ts`; dates and numbers, with `localeOf(lang)`. A language that
lacks a string gets the English one.

## Tools

| For what | Command |
|---|---|
| Start | `pnpm tauri dev` (Vite on **1520**, HMR on 1521: 1420 is used by another project of Pablo's; Pablo, 2026-11-09. `TAPETE_PUERTO` changes it, with `--config '{"build":{"devUrl":"http://localhost:<port>"}}'`) |
| Everything cheap of the frontend (tsc + vitest + biome + title + touch + i18n + icons + knip) | `pnpm check` |
| Rust: warnings (blocking) | `pnpm check:clippy` |
| Rust: formatting | `pnpm check:rust-fmt` |
| Rust: tests | `pnpm test:rust` |
| Rust: warnings on Android (the `cfg(mobile)` branches) | `pnpm check:clippy-android` |
| Android environment (JDK 21, NDK 28.2, compilers) | `. scripts/android-env.sh` |
| New texts in the 15 languages, without overwriting each other | `python3 scripts/i18n-add.py <area>` (JSON on stdin) |
| Rust types to TypeScript | `pnpm bindings` |
| Known flaws in the dependencies (run by `audit.yml` every Monday, apart from CI; the exceptions, in `src-tauri/.cargo/audit.toml`) | `cargo audit` from `src-tauri/` |

- **pnpm 12, not npm** (Pablo, 2026-10-12). Its configuration goes in
  `pnpm-workspace.yaml`: `minimumReleaseAge: 1440` (only versions older than
  one day, the pnpm 11 value) and `allowBuilds` (esbuild). Always regenerate the
  lockfile with the `packageManager` version (Pablo's): one made with pnpm 10 without that wait brought
  freshly published versions and Pablo's `pnpm install` rejected it.
- GitHub actions are pinned by SHA, with the version in a comment (`dtolnay/rust-toolchain` also asks for `toolchain: stable`). Anything that comes from outside and is painted with `dangerouslySetInnerHTML` goes through an allow list (`icons.rs::is_safe`), never a deny list.
- Tabs everywhere except Rust (four spaces, `rustfmt`). In lint-staged it is bare
  `rustfmt --edition 2021`, never `cargo fmt`.
- Clippy with `-D warnings`; no `unwrap()`/`expect()` outside tests
  (`#![cfg_attr(not(test), deny(...))]`).
- 🛑 **Fundamental rule: `codebase-memory-mcp` to search code, in all the
  folders** (Pablo, 2026-10-20 and 2026-11-09). Every code search (symbols, calls,
  text) goes first through `search_graph`, `search_code`, `trace_path` and
  `get_code_snippet`, **not** through `grep`/`rg`/`find` in Bash, and it applies equally to the
  four folders of the work: the app (`tapete-app`), the wiki (`tapete.wiki`), the
  packs (`tapete-app-packs`) and the server (`/home/estigio/Projects/Nextjs/tapete`).
  Each has its index; if one is not indexed (or the index points to an old
  path), it is indexed before searching. `grep` only for what is not code (configs,
  JSON, markdown) or if the graph returns nothing. It is reindexed on closing each phase.

## Quick map

- `src/features/<area>/`: `decklist` (left panel and its actions),
  `preview` (sheets, slots, menu, drag), `export` (right panel,
  align rows, presets), `variants` (add card, variants, Scryfall
  grid), `card-editor`, `library`, `stats`, `set-browser`, `shell`,
  `design` (the “Design” view of the 2.0 card editor), `search` (the
  “Search” tab: look up any card without a deck; Rust in `commands/search.rs`, state in
  `stores/search-store.ts`), `tutorial`
  (the guided tour of each screen: steps with their `data-tutorial` anchor;
  it comes out by itself the first time and with the help button of the bar), `table`
  (the “Play” tab: entry, board, menus, dialogs, shortcuts, `net/`
  for the direct code), `friends` (friends, encrypted messages and invitations), `transfer` (send and receive decks between devices), `recognize` (identify
  real cards from a photo and the live scanner on Android).
- `src/stores/`: `deck-store` (deck, history, autosave), `plan-store`
  (the `PagePlan` from Rust with a 100 ms wait), `ui-store` (zoom, selection,
  dialogs, preferences, `table` = Settings > Game table), `job-store` (the
  long job in progress), `table-store` (the engine's view and its patches;
  selectors with stable references: `NONE` or `useShallow`),
  `chat-store` (muted, speech bubbles, unread), `replay-store`,
  `net-store` (direct code and network status), `friends-store`,
  `originals-store`, `live-store` (the others' movement live),
  `recognize-store` (the “Identify from a photo” tray).
- `src/lib/jobs.ts`: launch a Rust job with progress events
  (it listens before launching). `src/lib/image-url.ts`: `tapimg://` URLs.
- File dialogs ONLY through `src/lib/dialogs.ts` (`openForImport`,
  `saveForExport`): they remember in Rust (`commands/folders.rs`,
  `app_settings`) the last import folder and the export one, separately.
- **Game table: where each thing is.**
  - `src-tauri/crates/table_engine/src/`: the pure engine (`model`, `action`,
    `resolve`, `apply`, `log`, `visibility`, `view`, `random`,
    `fingerprint`, `format`, `matches`, `death`, `absence`, `summary`,
    `list`, `sparring/`, `combat/`, `linked/`); tests in `crates/table_engine/tests/` (catalogue in
    `tests/catalogo/v<N>.json`).
  - `src-tauri/src/table/`: the game open in the app (`session`, `combat_text`,
    `setup`, `saved_game`, `history`, `replay`, `matches`,
    `images`, `playmat`, `dice`, `originals`); commands in
    `commands/table.rs`; history in `store/games.rs`, lists in
    `store/game_lists.rs`.
  - `src-tauri/src/net/`: online play with iroh (`node`, `protocol`,
    `host`, `guest`, `spectator`, `latency`, `images`, `code`,
    `identity`, `profile`, `succession`); commands in `commands/net.rs`;
    links in `deep_link.rs`.
  - `src/features/table/`: the “Play” tab (`entry`, `table-screen`,
    `board`, `mini-board`, `board-layout`, `menus/`, `dialogs/`,
    `chat`, `log-panel`, `game-over`, `replay`,
    `general-history`, `dice/`, `sparring/`, `lists/`, `net/`; the
    pure logic in `*-logic.ts`).
- **Game table** (Pablo, 2026-10-24; plan `plans/20261024 - mesa-de-juego/`).
  Pure engine in `src-tauri/crates/table_engine` (no Tauri, network, database, clock
  or randomness from outside; never `HashMap` in the model): `Intent` → `resolve`
  (permissions and randomness: seed per event) → `Event` → `apply` (total: on
  a copy, `Err` changes nothing) → `view`/`patch` per viewer (of a
  hidden zone only the number). `log.rs` undoes with `Change::Restore`
  (the whole game), redoes by re-resolving intents and replays with snapshots
  every 50. Online each one undoes and redoes only their own, as many as they want until somebody else plays; 🛑 what is left to redo
  comes from the events (`log.rs::asked`), so it survives saving, resuming and changing host. 🛑 `Action`/`Change` are never changed or removed: a new variant
  = bump `CATALOG_VERSION` and write `tests/catalogo/v<N>.json` (the one exception was 4.1.2: catalogue 9 is
  catalogue 8 under English names, and what versions 1 to 8 wrote is still read through aliases).
  The app: `src-tauri/src/table/` (`setup.rs` from the deck to the table, with the
  images at 745 px in `app_cache_dir/mesa/` served by `tapimg://…/m/`;
  `session.rs` the open game, which sends view and patches through a
  `tauri::ipc::Channel`; `saved_game.rs` in `app_data_dir/games/current.json.gz`
  every 50 events, after 20 s with something unsaved and on exit; `playmat.rs`
  with `blob_refs` of kind `table`) and `commands/table.rs`. The screen never
  decides rules: it sends `Action` through `table_action` and paints what comes back; the
  log is written by `features/table/event-texts.ts` with `t()`. A
  rejection arrives as `Rejected` with `reason` (`lib/errors.ts`). With the table
  open there is no restart to install an update: the screen leaves it
  queued (`useUpdate.onLeaveTable`) and installs it on leaving the table;
  Rust keeps rejecting `update_install` with `Busy`, `reason: game_open`.
  **Game lists** (Pablo, 2026-10-26): a deck with more cards than
  are played (design variants, alternatives) chooses a list: the
  commander (a specific copy) and 99 more. `table_engine::list` (data and
  check: size, copies except basics, colour identity; it only
  warns about identity), table `deck_game_lists` (migration 0005, apart from the
  deck like the tags: autosave does not overwrite it; it travels in the
  `.tapdeck`), `store/game_lists.rs`, `table_list*` commands and
  `features/table/lists/`. Commander with more than 100 that count does not start
  without a list (`reason: missing_list`). Each list shows its price, with the breakdown, in its row and
  in the editor (`list-prices-dialog.tsx`, `deck_list_prices`; Pablo, 2026-12-13).
  **Sparring** (Phase D): the ghost rival of solo play, like
  Playgroup's (tables, not AI). `table_engine::sparring::react(before, after,
  event, random)` (counters on casting, removes/bounces/sacrifice on
  entering the battlefield, wipes on passing with creatures; of lands it only removes the very strong ones —legendary or `STRONG_LANDS`—, and mana rocks and mana elves weigh less; Pablo, 2026-10-26); the session puts the reaction in
  as a `Change::Sparring` of the table and the player decides with
  `DecideSparring`. Bases, pace and intensities at the top of
  `sparring/reactions.rs`, calibrated with `tests/sparring.rs` (500
  games per intensity, Playgroup's distribution ±5 points); the 128 cards
  of the ghost in `table_engine/assets/sparring/cards.json`, by name
  (`table_sparring_card` looks them up on Scryfall). Screen in
  `features/table/sparring/`.
  **Dice and coins** (`features/table/dice/`): Rust decides the result
  and the animation only shows it. Three levels (Settings > Game table): 3D with
  three.js and deterministic Rapier physics (`physics.ts` simulates the whole
  roll, looks at which face ended up on top and `withResult` puts the engine's
  number on it), low poly CSS 3D (`css3d.tsx`, the final pose already computed) and 2D
  (`flat.tsx`). three and Rapier go with `import()` in separate chunks; Rapier
  needs `'wasm-unsafe-eval'` in the CSP. Each player's look
  (colour, numbers, finish, own image, coin metal; Pablo,
  2026-10-26) is kept by `table/dice.rs` (`app_settings` `table.dice`, the
  image in blobs with `blob_refs` `table`/`dice`, to the screen as a `data:`
  URL so that WebGL can use it); `textures.ts` paints the background of the
  faces for the three levels. Synthesized sound (`sounds.ts`, Web Audio,
  no files) with the hits recorded by the physics; the other sounds, in
  Phase H. 🛑 Never take `state.db.conn()` and, while holding it, call something
  that asks for it again (`settings::set`…): the `Mutex` locks
  forever.
  **Online** (Phases E and F): iroh 1.4.1 (P2P QUIC with relay), in a star
  with the host: guests send intents (ALPN `tapete/table/1`,
  frames of `net/protocol.rs`), the host resolves and distributes events with the
  fingerprint every 50; each player keeps the whole game, the spectator only
  their view (`net/spectator.rs`, `AppState.spectator`). Images over `/img/1` through
  the host (`net/images.rs`, `app_cache_dir/mesa/r/`, always
  cleaned). The node key in `app_data_dir/identity/key`;
  `TAPETE_PERFIL` (debug) separates several instances on the same machine
  (`profiles/<x>/`). Direct code: `net_*` commands
  (`commands/net.rs`, `features/table/net/`, `stores/net-store.ts`).
  🛑 The server's rooms and playgroups were removed in 4.0 (Tapete plan, D7): playing with
  friends is always by direct code, and the invitation arrives through friend messages. Our own
  relay (Pablo, 2026-12-01): `OWN_RELAY` (`net/node.rs`) = `https://relay.tapete.zodhub.app`, an
  `iroh-relay` on the Zodhub server behind its proxy (the same one serves JUDLEX as `relay.judlex.com`),
  with n0's behind it (`Relay::OwnAndN0`), so nothing breaks while it is down. 🛑 It goes in as
  `RelayConfig::new(url, None)` (`own_config`), never `RelayConfig::from(url)` or `RelayMode::custom`:
  it has no UDP nor certificate of its own (TLS is the proxy's), so it does not do QUIC address
  discovery (n0's do). In debug, `TAPETE_RELAY` changes it (`TAPETE_RELAY=https://relay.tapete.zodhub.app` = only ours).
  **Room settings, changing deck and host leaving** (Pablo, 2026-10-27):
  in the waiting room the host chooses seats (the host, always first;
  `room-config.ts`, `game-settings.tsx` shared with the local game),
  teams, “best of” and who starts; `net_start(config, guests)`
  receives the room ids (`RoomMember.id`) per seat and rejects with
  `room_changed` if they are no longer those of the room. Guests carry the match
  score and whether changing deck is allowed (`FromHost::Match`, `deck_change`).
  🛑 **There is no sideboard at the table** (Pablo, 2026-12-09: what is played is the list, and
  it led to confusion and cheating): `table_sections` leaves the marked and written sideboard out,
  `session::playable` strips it from the decks of games saved by earlier versions (the engine
  still deals `TableSection::Sideboard` to `Zone::Sideboard`: the fingerprint of a new game depends
  on it), and the screen has no sideboard zone. Instead, if the game was created with “Change deck
  between games” (`TableConfig::deck_change`, off by default; `game-settings.tsx`), when a game ends
  each player changes deck or list for the next one (`table_change_deck`, a job like starting;
  `change-deck-dialog.tsx`; also before “Another game”) and everyone is told
  (`TableMessage::DeckChanged`, a toast). Online each one changes only their own: the guest sends it
  prepared (`ToHost::ChangeDeck`, validated like `Preparation`) and the host answers everyone with
  `FromHost::DeckChanged` (or `DeckChangeRefused` to whoever sent it). `AskSideboard`,
  `SwapSideboard`, `Sideboard` and `SideboardRefused` are only read (`compat-4.1`). The next game is
  opened by the host, and after a handover it cannot be (`no_decks`: each one keeps only their own
  deck). If the host leaves
  on purpose (`Host::leave`, also on closing the window) with a direct
  code and some player connected, **hands over the game** (`FromHost::Handover`,
  successor = lowest connected seat; the one who left does not count for the
  majority, `gone`) instead of closing it. `PROTOCOL` = 27 (catalogue v21: what is piled keeps what it has, `as_they_are`; Pablo, 2027-01-02: see «Piles» below); before 26 (catalogue v20: a pause that stops the clock, `Pause.clock`; what dies when ghosts attack each other, `GhostClash.dead`; «Empower Jace», `OfferDoes::Empower`, `LoyaltyStep::Empower`; Pablo, 2027-01-01); before 25 (catalogue v19: `Loyalty`, `LinkEdit` and the groups by toughness; Pablo, 2026-12-31: see «Loyalty abilities» and «Linked effects» below); before 24 (catalogue v18: the ghosts that fight, `GhostBlocks`, `GhostMana`, `Change::Action.ghosts`; Pablo, 2026-12-31: see «Ghosts that fight» below); before 23 (catalogue v17: `Pair`/`Unpair`, `Game.pairs` and `Targets::Pair`; Pablo, 2026-12-31: see «Paired creatures» below); before 22 (the helper cards of a deck go to the tokens section when a game starts, by `is_game_piece` in `table_engine::setup`: a peer that splits them by the old rule starts a different game); before 21 (catalogue v16: diving, `Lasts::CombatDamage` and `Change::Action.dealt_damage`; Pablo, 2026-12-26: see «Diving» below), before 20 (catalogue v15: `AttackFromPile`, a pile split between several targets in one event, `dialogs/pile-attack.tsx`; Pablo, 2026-12-25), before 19 (catalogue v14: `SetPt`, a row of the power and toughness of all the chosen cards in one event, `dialogs/pt-dialog.tsx`; the screen no longer sends `Pt`; Pablo, 2026-12-25), before 18 (what a group gives in power and toughness only reaches what can have it, `filter::can_have_pt`, and the cards it leaves out are in the event, `resolve::left_out`: an earlier copy would count a kindred Equipment and its games would split; Pablo, 2026-12-24), before 17 (the experimental cards, `CardInfo.experimental`; Pablo, 2026-12-23; the catalogue does not change), before 16 (catalogue v13: the linked effects, `CardInfo.offers`; Pablo, 2026-12-21: see «Linked effects» below), before 15 (the shared commander tax, `Variants.shared_tax`, and the unidentified cards, `CardInfo.unidentified`; the catalogue does not change), before 14 (catalogue v12: the combat assistance, `ArrowKind::Block`, `ResolveCombat`, `CombatEffect` and the combat traits of `CardInfo`; Pablo, 2026-12-13: see «Combat assistance» below), before 13 (catalogue v11: `PileLands` and `ControlTurn`; Pablo, 2026-12-12: see «Controlling another player's turn» below), before 12 (no sideboard, changing deck between games; Pablo, 2026-12-09), before 11 (optional phases, reminders and proliferate, catalogue v10; Pablo, 2026-12-06: see «Optional phases» below), before 10 (4.1.2: English names in every message, catalogue v9; 7 to 9 are noted below), before 6 (catalogue v5: 14 friendly chat phrases as variants of `QuickMessage`, which each screen writes in its language with `t()` and `FRIENDLY_MESSAGES`; Pablo, 2026-11-03), before 5 (catalogue v4: poison and arrows to the ghost, notes attached to cards, `Place` to drop several cards in a single event; Pablo, 2026-10-29), before 4 (notes and 16 label colours; catalogue v3) and 3 (Pablo, 2026-10-29: `ToHost::Nickname`; in the waiting room each one changes their name and their deck/list on the fly, `features/table/net/room-choice.tsx`, commands `net_nickname`, `net_deck`, `net_host_deck`; the name is remembered in `features/table/name.ts`). Test with real
  processes: `net/process_tests.rs` (`#[ignore]`, `--ignored`); a host
  killed with `SIGKILL` is noticed after ~30 s (QUIC idle timeout).
  **Real time and links** (Phase E closed): `net/latency.rs` sends by
  datagrams heartbeat/echo (RTT and clock offset with the host, which counts the
  turn timer), the links table (`NetNotice::Links`) and the
  ghosts/rings (`table_ghost`, `table_signal`; the host sets the sender,
  60/s per player, to the spectator only what they see). “Original cards in my language”
  is screen only (`table/originals.rs`, `table_originals`). With
  `OWN_RELAY` set, our own **and** n0's are used (`Relay::OwnAndN0`).
  Exportable/importable identity (`net_identity_export/import`, `Busy`
  with a game or room). Links `proxybuilder://unirse/<code>` and, since
  3.6.0, `tapete://unirse/<code>` (`deep_link::SCHEMES`, both registered; since 4.0 the
  app **generates** the web ones, `https://tapete.zodhub.app/join/<code>`, without IP) in
  `deep_link.rs` (`tauri-plugin-deep-link` + single-instance, the latter only without
  `TAPETE_PERFIL`; `rust-ini` pinned to 0.21.1 in `Cargo.lock`); the link only
  fills in “Join with a code”, joining is pressed by the person.
  **The menu of «Play» follows the mode** (Pablo, 2026-12-31): Solo, Local or Online on top (`table/entry-mode.tsx`, `table.entryMode`), one main
  button, and the options of that mode in tabs (`table/section-tabs.tsx`: Game, Opponents, Assists; Players instead of Opponents in the local game
  and the waiting room). 🛑 A new option goes only in the tab of the modes where it means something (`sections` in `entry.tsx`; `GameRules`,
  `GameAssists`, `TeamSettings` in `game-settings.tsx`), never loose nor in all of them. In a local game, life and mulligan `null` = the format's.
  **Several players** (Phase G; Pablo, 2026-10-27): from 1 to 10 in a local
  game (“Local”, `local-game.tsx` + `local-config.ts`: who is
  being viewed is who plays, `table_view_as`) or online. Screen-only
  layouts (`board-layout.ts::distribute`: single, split, focus, grid,
  teams; `mini-board.tsx` thumbnails sampled at 10/s by `slow-store.ts`;
  remembered per number of players). What decides rules belongs to the engine:
  teams and friendly fire (`Game::opponents`, shared life, 2HG),
  turn order (the round goes up on passing the seat of the first one), who
  is out (`table_engine::out_of_game`, `death.rs`: it only **warns**; the person
  confirms with `Eliminate`), `absence.rs` and the best-of-1/3/5 match, without a
  sideboard (`table_engine::matches`; it lives in the session, `table/matches.rs`, not in
  the `Game`: `Action`/`Change` do not change). Disconnected players and kicking:
  `Datagram::Links.absent_players`, `net/host.rs::{watch_absent, kick}`,
  `Session::act_for`, `net_kick`; screen in
  `features/table/{death,damage-source}.tsx` and `net/absentees.tsx`.
  **More ghosts** (Pablo, 2026-11-05): in solo play, up to 9 imagined rivals
  (`Game.extra_ghosts`, catalogue v6, `PROTOCOL` 7), each with their life, poison and commander
  damage; only markers: 🛑 sparring does not read them, they bring no more reactions (with creatures of their own: «Ghosts that fight» below). On the phone, with
  several, small chips (they would cover the battlefield). Card badges with symbol and text, at the top and
  stacked (`badges.tsx`); on a card ≤ 96 px, only the symbol (container query).
  **Playmat mid-game and settings at the table** (Pablo, 2026-11-24): `Action::ChangePlaymat` (catalogue v8,
  `PROTOCOL` 9) changes one's own playmat in the `Game` and so it reaches everyone as one more event (the image travels over
  `/img/1` like any custom one); only a well-formed `ImageRef::Custom` (`apply::valid_playmat`). It is not part of the game
  (`Action::is_cosmetic`, `outside_game_rules`): it is not undone and `Restore` keeps the playmats, like notes; the session
  also records it in `decks` for “Another game”. It is launched by `table_playmat_in_game(deck)` from the `PlaymatDialog` with
  `inGame`; veil and blur do not travel. “Table settings” in the bar (`dialogs/settings.tsx`) opens the same
  settings as Settings > Game table (`TableSettings` with `inGame`, without the network identity) and the playmat.
  **3D effect** (Pablo, 2026-11-24; `table.effect3d`, on from the factory since 2026-12-22 and off in performance mode): screen only
  (`table/depth.ts`). 🛑 **The tilt is just enough to read as 3D** (Pablo, 2026-12-06: the first version, up to 32°
  with a close perspective, was exaggerated and looked bad): a far perspective (1050–1800 px) and at most 3–10°,
  watched by `depth.test.ts`; most of the depth is light. The dragged card tilts a little with speed (`tiltFor`), rises
  (scale), its contact shadow fades while the height shadow falls further, blurs and stays behind with speed
  (`trailFor`), and a soft glint slides across it as it turns (`glintFor`); `useLift` writes `--rx`, `--ry`, `--lift`,
  `--sx`, `--sy`, `--gx` on the drag layer per frame, without repainting React (`LIFTED_STYLE`, `GLINT_STYLE`). The hand
  leans back 4–10° on its bottom edge, with thickness (`CARD_EDGE`: a light top edge and a dark bottom one, over the
  image) and its shadow on the playmat; pointed at, it straightens, rises and the shadow moves away (`HAND_3D` in
  `table-card.tsx`, with the `handVars` variables); nothing with “Reduce animations”. How much it shows:
  `table.intensity3d`, four levels in `PRESETS_3D` (soft, medium —the factory one—, strong, extreme) that move
  everything at once. With the effect, the dragged card is opaque.
  **Card effects** (Pablo, 2026-12-22; screen only, no new setting: «Reduce animations» turns them all off). `card-changes.ts`
  (pure, tested) says what an `action` did to each card by comparing what this viewer saw before and now (turned over, landed,
  created, died, exiled, counters, left a pile's top); `effects.ts::announceCards` puts it on the bus (also in a short replay step),
  `card-fx.ts` keeps it for a moment with its times, and whoever paints a card plays it with `card-plane.tsx::useCardPlane`.
  🛑 **A card turns over as a single plane** (edge, change of image, edge), never two faces with `preserve-3d`: WebKitGTK without
  acceleration flattens them. 🛑 The outgoing side is only what that viewer was already seeing (of an unknown card, its back), and what
  is compared is the side, never the image. 🛑 Each layer has its own `transform`: place (`useFlip`), tapping, plane, lean of the
  hand. What happens often is over with the slide; only transforming and a commander take longer (and the gleam
  of 420 ms, which is only light: when transforming and when **entering the battlefield from another zone**, 🛑 never when it is moved,
  tapped or anything else is done to it there; Pablo, 2026-12-22); an event with many cards is
  one wave (`MAX_CARDS`). `departures.tsx` flies a copy of the cards that go under a pile; small miniatures only get an outline
  (`MiniCue`). `keyframes.test.ts`: an `animate-[name_…]` without its `@keyframes` fails in silence (the turn notice did).
  **Optional phases, reminders and proliferate** (Pablo, 2026-12-06; plan `plans/20261206 - mesa-viva/`; catalogue v10,
  `PROTOCOL` 11): `Variants.steps` is chosen **when the game is created and fixed for all of it** (a «Phases» switch in the
  settings of solo, local and online room games, `phases-switch.tsx`; the last choice is remembered in `table.phases`); there
  is no action to turn it on or off. `Turn.step` (`TableStep`) is a **marker, not a rule**: no priority, no stack that
  resolves by itself, nothing is blocked; `SetStep` has the permission of `PassTurn`, `start_turn` puts it at `Beginning`.
  The screen reads it only through `steps.ts`, and declaring an attack moves it to Combat (`targeting.ts::addArrows`).
  `Action::Reminder` is a private note on a card with a `ReminderMoment`; 🛑 the engine only stores it and **the screen
  decides when it goes off** (`reminders.ts`, pure and tested; `useReminderWatcher`; a notice before «Pass turn» with «Pass
  anyway»). `Action::Proliferate { cards, players }` adds 1 to each counter kind already there. New fields use
  `skip_serializing_if` so earlier games keep their fingerprint; `compat-4.1` fixtures untouched.
  **Combat assistance** (Pablo, 2026-12-13; plan `plans/20261213 - combate/`; catalogue v12, `PROTOCOL` 14): a switch
  «Combat assistance» when the game is created (`Variants.combat`, `combat-switch.tsx`, remembered in `table.combat`),
  🛑 **off by default**, and off there is no combat panel at all (each one counts their life by hand). On, the engine
  computes each combat in `table_engine::combat` (`propose`, in `GeneralView.combat`; `apply.rs::differences` marks
  `general` with any card change while there is an attack, so it never goes stale): who blocks whom are arrows
  (`ArrowKind::Block`), 🛑 an illegal block is only **warned** (`CombatWarning`), never refused; the damage steps,
  trample, deathtouch, lifelink, infect, wither, toxic, protection, exalted, battle cry, bushido, flanking, rampage,
  afflict, and the player effects (double damage, Torbran, a Fog…). The traits come from `CardInfo.combat_traits`
  (own lines of the text only, `table/combat_text.rs`: what a card gives others is never its own), `CardInfo.grants`
  (Auras/Equipment), the keyword counters by hand (`~` = this turn) and a curated catalogue of global effects
  (`assets/combat/effects.json`, keyed by the English name put at setup, `CardInfo.combat_effect`: every entry checked
  against Scryfall's oracle text). One-turn effects of a player (a Fog, Falter) are `CombatEffect` on
  `Player.combat_effects` (a new field, so `pass_turn` removing the `~` ones changes no old replay). The confirmer (the
  defender; against a ghost or one's own Siege, the attacker; on a local game, anyone) sends `ResolveCombat` with the
  proposal or corrected totals: one event, one undo; 🛑 it **closes the combat** (removes its arrows) so it cannot be
  confirmed twice, and 🛑 it **never moves a creature**: what would die waits in `Game.combat_deaths` for its
  controller's «To the graveyard». Screen: `combat-panel.tsx` (a sheet on the phone), `combat-logic.ts`,
  `combat-names.ts`, `dialogs/combat-effects.tsx`, «Block…» in the card menu and the `block` targeting mode.
  **Attacking with a pile** (Pablo, 2026-12-25): «Attack / target» on a pile is the whole pile at one target or «Split between targets…». 🛑 A
  pile of tokens is **one card that counts for all of its tokens** in `propose` (`AttackerView.count`): unblocked, N times the damage; a block
  stops only one, and only that one dies (`combat-logic.ts::deathsOf`, a `SwapPile` of −1). In a pile of real cards each has its own arrow.
  **Linked effects** (Pablo, 2026-12-21; plan `plans/20261221 - efectos-vinculados/`; catalogue v13, `PROTOCOL` 16): what a card gives
  to others while it is there (an Archdruid's +1/+1, an Equipment) and what it holds (exiled «until it leaves», stolen «while you control
  it»), in `table_engine::linked`. 🛑 **Never written on the cards**: `linked::applied` computes it every time (chosen cards or a living
  group), so proliferate does not touch it and nothing is subtracted at the end; whoever needs power, toughness or traits uses
  `linked::pt` and `traits_of` with that `Applied`, never the bare printed ones. 🛑 `settle` runs after **every** event in `apply` (a card
  keeps its `CardId` between zones: one that comes back is a new object); a source phased out, turned over or with its condition not met
  only suspends it. Stolen cards go back by themselves; exiled ones are **offered** (`Hold.released`); whoever is left with toughness 0
  waits in `combat_deaths`. A filter or a count never looks at another linked effect (the power ones go in a second pass), and a
  face-down card has no types for it. 🛑 What a **group** gives in power and toughness only reaches what can have them (Pablo, 2026-12-24;
  `filter::can_have_pt`): «other Merfolk you control» includes a kindred Equipment, which gets the keywords and never the +1/+1; creatures, Vehicles,
  Spacecraft, whatever is animated and the cards chosen by hand do. The text of a card is read at setup (`table/linked_text.rs` → `CardInfo.offers`): 🛑 a sentence is
  understood whole or nothing is offered, and it is **only offered** with a button (`linked/offers.tsx`, setting `offerBonus`), never
  applied by itself. `CardInfo.table_rules` (costs, prohibitions…) only reminds. Screen in `features/table/linked/`; choosing cards on the
  table is the `pick` targeting mode.
  🛑 **By hand, everything the texts do** (Pablo, 2026-12-26): «Give an effect…» keeps the effect in the engine's own types (`linked/draft.ts`, pure and tested; a
  card's offer can be opened in it), so a new thing in `Gives`, `CardFilter`, `Lasts`, `Condition` or `Count` gets its place there too. It stays small: a row
  with a `SelectField` each, and what a row needs opens under it (`filter-fields.tsx`, `ability-picker.tsx`), never more buttons.
  🛑 **Whoever gives an effect has to see what it will do** (Pablo, 2026-12-31): the form (`EffectForm`, «What it gives» / «Who gets it» / «Until when») always says above the buttons what is given, to whom and
  which cards it reaches now, or what is missing with a button that fixes it (`draft.ts::problemOf`). An effect in force is changed with `LinkEdit` (same form). A group may be asked for its power, its toughness or either (Tetsuko).
  What the combat assistance counts by itself (catalogue, Auras, Equipment) is told by the engine (`CardView.given`) and painted on the cards; and the name of an ability written as a tag or counter **is** that ability (`counters.ts::typedAbility`).
  **Loyalty abilities** (Pablo, 2026-12-31; catalogue v19, `PROTOCOL` 25): `table_engine::loyalty`, read from the text by `table/loyalty_text.rs` (also the ones a card gives to the others, Sanctum Lurker), menu in `features/table/loyalty/`.
  One event with the loyalty and the steps the table knows (ordinary actions, `may_do`); what is not understood is by hand. Once per turn and planeswalker, with `anyway` for the cards that allow more; the cost is always paid whole.
  **«Empower Jace N»** (Pablo, 2027-01-01; catalogue v20): an offer of the card's text, or a step of a loyalty ability. No action of its own: counters on the Jace token with the most loyalty or, without one, its token with
  N (`table_jace_for`; `loyalty/empower.ts`, one after another so that «Apply all» does not create two). An X that the card counts is asked.
  **Diving** (Pablo, 2026-12-26; catalogue v16, `PROTOCOL` 21): it can't be blocked **until it deals combat damage while attacking**, over as many turns as it
  takes. A state of the card (keyword counter `Diving`), never a `~` one. 🛑 Who has dealt damage is worked out by `resolve::dealt_damage` and travels in the event
  (`dealt_damage`); `apply` only obeys. It is looked at when confirming the combat, leaving the Combat step and passing the turn with attack arrows, so it also
  works without the assistance or the phases; power 0, prevented damage and blocking do not count, and an arrow taken off by hand is asked (`diving-ui.tsx`).
  **Paired creatures** (Soulbond; Pablo, 2026-12-31; catalogue v17, `PROTOCOL` 23): `table_engine::linked::pairs` and, on screen, `linked/pairs.ts`. The pair is of
  the table (`Game.pairs`), 🛑 not of the effect: some cards only say «the creature it's paired with» and two creatures may be paired by hand. What either text gives to
  both is a linked effect with `Targets::Pair`, born in the same event as the pair and gone with it; `pairs::settle` undoes it as soon as one is not a creature there,
  phases out or changes control. It is offered when either enters (`pairsOfferedBy`), never done by itself: the rules say «you may».
  **Ghosts that fight** (Pablo, 2026-12-31; plan `plans/20261231 - fantasmas-en-combate/`; catalogue v18, `PROTOCOL` 24): rivals that
  grow, block and attack, to see whether a deck holds: a switch in the «Opponents» tab of the solo game (`Variants.ghosts`, `table.ghostsFight`, off by default, with its strength
  `GhostPressure`), 🛑 apart from the sparring (one does not turn on the other; with both, a reaction is paid with the mana of a ghost, `SparringReaction.seat`/`.paid`). It turns on the combat assistance, which does the arithmetic. Engine in
  `table_engine::ghosts`: each ghost has a seat of its own from `FIRST_GHOST_SEAT` (200) with real cards on the battlefield, so everything a player does to a card
  works on them (destroy, exile, steal, an effect); 🛑 that seat is **not** in `Game.players`, so a name is always asked for with `ghosts/logic.ts::seatName`. What is done **for** a ghost (`PerPlayer` with its seat) is a closed list, `Action::done_for_a_ghost`: today only creating a token (Afterlife's Spirit). A ghost's turn goes inside `PassTurn`
  (`resolve` decides it, `Change::Action.ghosts` carries it, `apply` only obeys): at most one land per turn, never more lands than turns, what it draws without replacement from a deck by kinds
  (`assets/ghosts/curve.json`, measured on the ten sample decks by `scripts/ghost-curve.py`), and creatures only with the mana it has. 🛑 Its hand and library never reach the screen by kinds.
  It blocks **when asked** («Does it block?» in the combat panel, `GhostBlocks`; `ghosts/policy.rs`, with the reason of each block), so there is time for an instant before and after, and its blocks are arrows
  like any other. 🛑 The zones of a ghost that is removed stay, empty: a patch cannot say that a zone is gone. Screen in `features/table/ghosts/`: their side is a band over the board (`band.ts`, pure and tested; it folds; on the
  phone one ghost at a time, the one of the seat bar), and the creatures are painted (`ghost-face.tsx`), without an image or network.
  **They attack** in that same `PassTurn` (`ghosts/attack.rs`: whom, by a weighted draw; with what, with the reason of each one) the player, their planeswalkers and each other (`GhostClash`, already decided in the event;
  `GhostRules.hurt_each_other` = whether it takes life). 🛑 If anybody attacks the player the turn stops in `Turn.ghosts` and the player answers with what the table already has (block, exile them, a Fog, a creature with flash);
  the **second** `PassTurn` («My turn») starts their turn. No new action: undo, save and replay know nothing about ghosts. On screen, `ghosts/attack.ts` (pure) and `attack-panel.tsx` («All the attackers…», «Respond»), and
  before passing, what the engine would forget is asked (`questionBeforePass`: damage not confirmed, deaths not buried). The end shows `PressureSummary`: 🛑 what happened, never a percentage or a forecast. When they attack each other, whoever defends blocks with what suits it (with everything if it would die) and 🛑 what dies goes to the graveyard in the same event; one that goes for the player blocks no other ghost. The names of who attacks and who dies travel in the event: a token is no longer anywhere when the log is written.
  🛑 **They play like a table** (Pablo, 2026-12-31: they sat on eight lands with two creatures, never attacked him and could be attacked with everything): an attack is counted as **one combat**, not creature by creature (`push`, `clash`), the
  player is never left alone for more than two turns if there is something to gain, two to four ghosts join against whoever is far ahead (`allied`), each keeps blockers for the ghosts after it too, and their other spells make creatures and draw as measured in real decks.
  The strengths are pinned in `tests/ghosts.rs` (against whoever does nothing, defeat on turn 9 to 12 with the middle one; never before 7 with nine ghosts).
  **«Untap…»** (Pablo, 2026-12-26; `menus/untap-menu.tsx`): by kind, by creature type or everything; `U` is still everything. By kind it is a card's effect, not
  the untap step, so «doesn't untap» does not stop it.
  **Piles** (Pablo, 2027-01-02: his cats with different counters lost them when split; catalogue v21, `PROTOCOL` 27): only tokens that are **exactly alike** become one card with
  `amount` (`apply.rs::are_alike`); the others stay `grouped_under` the base as they are, and everything taken out is a full copy. 🛑 `resolve` marks it (`as_they_are`); an event without the
  mark replays as it was. On screen (`piles.ts`) a pile of tokens is one thing: `actionTargets` reaches all of them (`withTheirPile`), and «×N ≠» says they are not alike; of a pile of real cards only the one on top is touched.
  **«Select…»** (Pablo, 2027-01-02; `selecting.ts`, `menus/select-menu.tsx`, `dialogs/select-dialog.tsx`): choosing cards by kind, state, creature type, name or any filter of the linked effects, on the whole battlefield or among the chosen
  ones. Which cards they are is asked to the engine, like «Untap…»; the rest is only the selection.
  **Shared commander tax** (Pablo, 2026-12-21; `PROTOCOL` 15): a deck takes **as many commanders as wanted** (partner, a background, the four Ninja
  Turtles; more than the two of the official rules is only warned, `ListWarning::TooManyCommanders`), each with its own tax. The switch «Share commander tax» (`Variants.shared_tax`, `shared-tax-switch.tsx`, only in Commander, off by
  default, remembered in `table.sharedTax`) makes whoever plays several share it: 🛑 what counts is **losing** one (it goes back to
  the command zone, `apply::move_card`), not casting it, and it raises every `cast_count` of theirs at once (also by hand, `CastCount`).
  With a single commander nothing changes (`Game::shares_tax`, `PlayerView.shares_tax`).
  **Unidentified cards** (Pablo, 2026-12-21, to try decks with cards not released yet): the switch, now «Allow experimental
  cards» («Experimental decks» below; `TableConfig.unidentified`, `unidentified-switch.tsx`, 🛑 off by default and then everything as before; remembered in
  `table.unidentified`). Loading a list notes what was not found apart from the deck (`store/missing_cards.rs`,
  `deck_missing_cards`, migration 18, ids `missing:…`; it travels in the `.tapdeck`); on, those are played with a painted face
  that only has their name, and those and the unlinked custom images (`table/unidentified.rs::is_unidentified`) can be
  commanders and resolve to the battlefield (`CardInfo.unidentified`). 🛑 The table decides, not the deck: a guest always brings
  them marked and `settle` (in `session::playable`) takes them out when each game is created.
  **Controlling another player's turn, piles and the hand** (Pablo, 2026-12-12; catalogue v11, `PROTOCOL` 13):
  `Action::ControlTurn { player, mode }` (Mindslaver, Emrakul): `Turn.next_controllers` → `Turn.controller` at
  `start_turn`; the controller sees what that player sees (`visibility::controlled_seat`) and acts in their name with
  `PerPlayer`, which then admits any action. 🛑 Online the controlled player only talks, writes notes, concedes or ends
  it (`Rejection::TurnControlled`); at a local table nobody is blocked. The screen plays as `actingSeat` and
  `actions.ts::perform` wraps through `forControlledTurn` (`turn-control-logic.ts`). `Action::PileLands` piles by
  `CardInfo.mana` (Scryfall's `produced_mana`, `table/setup.rs::mana_of`); a pile of real cards is its base plus those
  `groupedUnder` it (`piles.ts::pileSize`): the menu splits both kinds. 🛑 No land goes to the command zone
  (`resolve::fits_in`, in `resolve` so old events still replay). The order of one's own hand (`hand-order.ts`,
  `table.handSort`) and of the boards (`board-order.ts`) are screen only, never actions.
  **Arrows one by one** (Pablo, 2026-11-17): `Action::RemoveArrow` (catalogue v7, `PROTOCOL` 8) removes
  one specific arrow of mine; “My arrows…” (right click on the empty battlefield, `dialogs/my-arrows.tsx`)
  lists them and highlights on the table the one being pointed at (`highlightedArrow`). With several chosen, “Attack /
  target” is a submenu “Only this one” / “Together (all selected)”: the mode keeps the others in `mode.others` and
  `targeting.ts::addArrows` sends one `Arrow` per card (no new variant).
  **The pause stops everything** (Pablo, 2026-12-31; `Action::goes_on_paused`, `Rejection::Paused`, `pause-logic.ts`, `paused-notice.tsx`): not one card
  moves, nor undo or redo; only resuming, talking, notes, the playmat, putting away a search and ending, restarting or conceding. 🛑 Asked in `Log::process`,
  never in `apply` (earlier games played on while paused), and pausing is not a play: undo skips over it, or it would pause again a game just resumed. The clock of the turn stops too (`Turn.paused_at`, `paused_ms`): 🛑 `since_ms` is never
  moved, the reminders tell one turn from another by it.
  **Who starts and whose turn it is** (Pablo, 2026-11-06): it is always drawn by the engine (`turn.first`); the roulette
  (`features/table/roulette/`) only shows it, like the dice. It spins while the table is being set up (`connection.ts::withRoulette`), slows
  down when the first view arrives, and that view waits to be seen. The guest sets up nothing: their roulette comes with the view (`awaitStartingPick`,
  `Started` notice). “Another game” arrives as `TableMessage::View { is_new: true }`; 🛑 it is not deduced from the log (`in_effect()` removes the
  new game event and undoing back to the beginning leaves the same). Without a draw (`MatchView.starter`: chosen by hand or lost) there is
  no roulette, nor in solo play, nor with `startingRoulette` off (Settings > Game table); that is why the host sends `FromHost::Match` also in a single game if it was chosen. The turn: `turn.tsx`
  (`TurnChip` in the bar, `TurnNotice` on advancing, `TurnRing` on the board), flag in `player-marks.tsx`. “Your turn” only online.
  🛑 **The roulette never waits for the app** (Pablo, 2026-12-31): while it turns, every image of the game is being prepared. The wheel is a layer of its own moved by
  the browser's animations (`moveWheel`, never per frame from React and without blur or shadows on top), the images are made in a rayon pool that leaves two cores free
  (`table/setup.rs`), Rust tells at most ten progress notices per second (`table/pace.rs`) and the screen reads them only in `job-progress.tsx`, never in the whole «Play» screen.
  **Notes** (Pablo, 2026-10-29): `Action::{AddNote,EditNote,RemoveNote}`
  (catalogue v3, `tests/catalogo/v3.json`) and `NoteOnCard`/`AttachNote` (v4: a
  note attached to a battlefield card, `Note.card`; it detaches by itself if the card
  leaves the battlefield). At the table: right click on a card or on the empty battlefield,
  loose sticky notes top left that are attached with one click and another on the
  card (`features/table/table-notes.tsx`); on the card, its badge
  (`badges.tsx`, with “Doesn't untap” and “Phase out”). The ghost is
  like one more player (`ghost-life.tsx`: damage, poison, commander, target
  of arrows with `Endpoint::Ghost`), and what each player carries (monarch,
  initiative, blessing, poison, commander damage) is seen in
  `player-marks.tsx`. and `Game.notes` (`Note`: author,
  text, `temporary` —deleted in `pass_turn`— and `private`). Each belongs to its
  author; `GeneralView.notes` is filtered per viewer (`Note::sees_it`, not even the
  “everything” replay shows private ones) and the log hides private ones
  (`visibleInLog`); they are not undone (`Action::is_note`) and their events do not
  reach the spectator (`visible_event`). Screen: “Notes” tab of the side
  panel (`features/table/notes.tsx`). Card labels have 16 colours
  (`LABEL_COLORS`; the first 7 do not move).
  **End, history, log, chat and sounds** (Phase H; Pablo, 2026-10-27):
  `table_engine::summarize` (`crates/table_engine/src/summary.rs`) counts placings, rounds and
  duration of the log (the screen never recounts). On `Finish`, the
  session gives a `NewGame` to the `table/history.rs` hook and
  `store/games.rs` saves it (migration 0006: `games`, `game_decks`,
  `log` BLOB; it does not hang from the decks, does not touch `updated_at`); an online
  guest saves the whole replay if their copy starts before the first
  turn (otherwise, only the summary) and under their deck (`net::my_deck`). The
  custom images of a game in the history are copied to
  `app_data_dir/games/images/` (migration 0008, `game_images`; they are
  deleted with the last game that uses them) and `table/images::serve`
  returns them to the cache if it was deleted. The guest preloads in the background the
  images of the others (`net/images::preload_guest`). 🛑
  `Session::game()` is always the real one; that of the replay point
  is `on_screen()`, only for the screen (never for the network or what is
  saved). Replay (`table/replay.rs`,
  `replay_*`, `features/table/replay.tsx`): the same session in “watch
  only” with the game of `Log::within`, from the end or from the deck's
  “Games” tab (`library/deck-games.tsx`). Side panel with
  Log and Chat (`log-panel.tsx`, `chat.tsx`; EmojiMart emoji button,
  `components/emoji/`: `Popover` on desktop and `MenuSheet` on the phone, in a chunk that
  is loaded on opening it; 🛑 without internet: data and translation always from the package,
  `native` set; Romanian goes in English and both Chinese with `zh`); `Action::Chat/QuickNotice/Signal`
  are now used (no new variants: the catalogue did not change). Synthesized
  sounds (`sounds.ts`, `audio.ts`, by groups in Settings). **Hands**
  (Pablo, 2026-10-27): another's hand is always seen as backs of that
  player's deck (also in the thumbnails, `MiniHand`, and double-faced);
  with teams, teammates see each other's hand (`sees_a_teammates_hand`,
  `Variants.private_hands_in_team` turns it off; the oracle of
  `tests/common::no_leaks` carries the same rule). The hands in the
  thumbnails are in a subtle fan (`fan` of `board-layout.ts`, to scale),
  and with their zones as on your board (`MiniZones`: command, library with the
  back, graveyard and exile with the top one). Without a custom back, the table
  uses the app's one (`BlobStore::generic_back`), not a drawn one.
  What was **shown to everyone** is seen from any board (Pablo, 2026-12-24): another's closed hand brings it in
  `ZoneView.visible`, never in `cards` (`mini-board.tsx::seenHand`), and the local game's curtain does not cover it. A player's
  menu is a single one, `PlayerMenuItems`, in their life and in their thumbnail.
  **General history** (Phase J; Pablo, 2026-10-27): `all_games(limit,
  from)` → `GeneralHistory` (all the games of all decks, by
  pages); each `HistoryPlayer` carries the game list used
  (`list_id`, `list_name`, `list_cards`, with `#[serde(default)]`: no migration;
  the name and size are recorded by `store::games::save` from
  `deck_game_lists`). Screen `features/table/general-history.tsx` (the
  “History” button of Play) with pure filters in `history-logic.ts`.
  **Host handover without a server** (Phase K; Pablo, 2026-10-27):
  `net/succession.rs`. With a direct code, the guest who does not get the
  host back tries the others by seat and, if it is their turn, carries on as host
  with their copy and the same secret (`Host::inherit`). 🛑 A direct code
  host only allows playing with more than half of the players
  connected (`no_majority`; it stops before the time another takes to activate)
  and a stopped one joins another (`yield_node`, `only_if_active`): so there are never two
  games. Hooks `Table::become_host`/`become_guest`.
- Rust: `commands/{cards,decklist,export,identify,layout,library,stats}.rs`,
  `package.rs` (.tapdeck; the folder and name of each image, in `package_layout.rs`), `render.rs` + `protocol.rs` (thumbnails),
  `ocr.rs` (optional OCR of the whole card with `ocrs`, at the original
  resolution: title, footer —where many custom ones carry the original name— and
  the rest; models downloaded the first time to `app_data_dir/models/`),
  `scryfall/names.rs` (Scryfall card name catalogue in `app_cache_dir`,
  renewed every week, to recognize locally what the OCR reads),
  `tapete-core::{layout,imaging,pdf,stats,decklist}`, `table_engine`.
- Statistics: all the computing in `tapete-core::stats` (`mod.rs` counts;
  `roles.rs` deduces ramp/draw/removal… from the rules text;
  `mana.rs` reads costs; `probability.rs` hypergeometric). `commands/stats.rs` asks
  through `/cards/collection` for what is missing, and gives
  the printings that are not in English the price of the English one (Scryfall
  gives them none). Each card is priced by default on its **cheapest playable printing**
  (`scryfall/price_basis.rs`; «chosen» and «most expensive» can be picked, and a chosen printing
  without a price takes the cheapest one's, never 0), and every price says which printing it is
  from and why (`PriceFrom`). 🛑 **A price already got is never asked for again by itself**
  (Pablo, 2026-12-14): only what is missing (a new card, another printing); everything again only
  with «Update prices». 🛑 **These prices never go out from a screen**: one background worker
  (`scryfall/price_queue.rs`) asks for them by priority with a pause, and after a 429 the client
  leaves the search endpoints alone for a minute (Scryfall blocked the app at 3–5 searches/s). A
  custom image is always linked on its cheapest playable printing; the printing its footer shows is
  kept apart (`CardMeta.imagePrinting`) and its price only shown, never added. The same table says each card's **bracket** (the lowest
  it lets the deck be in by itself, `CardBracket`: the official ones are the deck's) and, in its popover, its legal
  formats (`card-bracket.tsx`; Pablo, 2026-12-15), both without asking Scryfall for anything. 🛑 The brackets follow the
  **official rules of 14 December 2026** (limits in `tapete-core::stats`, `Bracket`) with lists renewed once a week
  (`scryfall/bracket_lists.rs`, built in as `assets/bracket-lists.json`), never with each card's saved data or its rules
  text; on an official update, look again at the limits, the names (`BRACKETS`) and `FAST_MANA`, which is by hand. The dialog (`features/stats/`) goes in tabs and only paints. It can be computed over one
  game list (`deck_stats` with `list`; «Ver completo» by default), where everything in the list counts, marked or
  not, except `copy` cards (Pablo, 2026-12-13). The €/$ choice is shared with the lists (`stats/currency.ts`).
- **Deck bracket and combos** (Pablo, 2026-12-16; plan `plans/20261216 - brackets-del-mazo/`): the «Bracket» tab of the statistics
  (`features/stats/bracket/`), like ScrollVault's. Level, reasons and cuts in `tapete-core::stats::bracket`; `combos.rs` says
  what each combo means: clear two-card ones raise it to 4, **doubtful ones only warn** (also the commander with two more cards), and
  one marked «not intended» stops counting (`deck_dismissed_combos`, migration 17; it travels in the `.tapdeck`). 🛑 The
  thousand games (`goldfish.rs`) and the power score (`power.rs`, our own figures, pinned by `tests/power.rs`) **never change the
  bracket**. 🛑 One level everywhere: tab, Summary and library go through `commands/stats.rs::with_combos`. The combos
  (`src-tauri/src/combos/`) come from the Tapete server (`POST /api/v1/combos`, unsigned: only oracle ids go out, never the
  deck's name or the identity), which renews Commander Spellbook's data at 00:00 UTC or by hand from its panel; if it does not
  answer, Commander Spellbook is asked for that deck (`find-my-combos`, by pages; never by the library). 🛑 Commander Spellbook changes its
  data without notice (Pablo, 2027-01-01: «better a clear error than a silent one»): read only what is needed, never its own estimate of a combo
  (`is_clear` looks at what it does), and never with `serde(default)`: a field that is gone is an error with its name, not a zero. A failure of the
  library's background question never stops a screen's (`combos/queue.rs`). No screen waits for them (`combos://updated`), and
  without having looked it says «not checked», never that there are none. On by default, with a switch (`combos.online`).
- **Sharp images** (Pablo, 2027-01-01: his cards in Spanish were blurry): of almost everything that is not in English Scryfall only has a small
  scan (`image_status: "lowres"`). `scryfall/image.rs::of` (🛑 the only way to get the image of a card for a deck) asks Gatherer, the catalogue of Wizards, for
  the same printing by its `multiverse_ids` and only takes it if it is the same card and much sharper (`tapete_core::imaging::sharper`: Gatherer answers with
  a back, the other face or a tiny image without saying so). Without Gatherer everything goes on with Scryfall's. The card says it in `meta.imageStatus`: `gatherer` (at the table
  its image is shared, never Scryfall's address) or `sharp` (Scryfall called it low resolution and it was not). Decks from before: «Sharpen blurry images» in the list panel (`cards_sharpen`), 🛑 never by itself.
- Linked custom cards: `CardSource::Custom { scryfallId?, external? }`
  (`external`: `ExternalRef { source, id }`, a card Scryfall does not have;
  an optional field and not a new variant, so that 2.2.0 keeps opening the
  decks). The image is still the custom one; the link gives the card info and
  the statistics. `CardMeta.imageLang` is the language of the custom image.
  One by one (`link-dialog`) or in bulk (`batch-link`: `identify_batch`
  in Rust with progress, scores each proposal exact/probable/none and the
  screen lets it be reviewed before linking; with a selection, only those).
- **Sources other than Scryfall** (Pablo, 2026-10-19; plan
  `plans/20261019 - fuentes-idioma-release-balatro/`). Every download from outside
  goes through `sources::ExternalFetcher`: closed list of site + path (`ALLOWED`),
  each redirect is checked again, size cap reading in parts, and
  images are always decoded and re-encoded
  (`sanitize_image`: JPEG 95 if they were JPEG or large PNG). `sources/cockatrice.rs`
  (tokens Scryfall does not have; they show up in Link, Add card and on resolving
  the list), `sources/mtgio.rs` and `sources/mtgjson.rs` (names in other
  languages; the MTGJSON index is downloaded in Settings to SQLite).
  `scryfall/auto_tokens.rs` gets the tokens from the English printings
  (`all_parts` is only complete there); “Detect tokens” in the list
  panel (`tokens-dialog`).
- 🛑 **Tokens and helper cards are looked for like any other card** (Pablo, 2026-12-30: the variants of a Food came out empty and
  The Ring did not come with Frodo). Scryfall hides them unless asked: every query by name is built with `scryfall/query.rs`
  (`EXTRAS`, `exact_name`, `typed`), never by hand. What a deck needs besides its cards (tokens, The Ring, The Monarch, dungeons,
  emblems, Day // Night…) comes from `all_parts` through `auto_tokens::is_helper`. «Is it a card of the deck?» is decided only by
  `tapete_core::model::is_game_piece`. And a failed search is never shown as «there are none», nor a list cut in silence.
- **Identify from a photo** (Pablo, 2026-11-21; plan `plans/20261121 - identificar-por-foto/`): **real**
  cards from a photo, with their printing, like ManaBox. “Identify from a photo” button in Search (opens the
  card details) and in “Add card” (to the deck, with `at`/`slot`). Pure engine in `tapete-core::photo` (`detect`: the
  four corners, Douglas-Peucker starting at a corner and card ratio ±20 % without the contour band —with it a 16:9 TV got through—; `rectify` to
  630×880; `Signature` of the art and of the whole card); the app in `src-tauri/src/recognize/`
  (`recognize` → OCR with `identify::{read_image, propose}`, upside down it is read rotated; `printing.rs`: the
  footer if it is of the same card, otherwise the most similar art, threshold `IMAGE_THRESHOLD` 0.30 —above it,
  “from the name only”— and within the winning art the language and the frame; thumbnails in
  `app_cache_dir/reconocer/`). 🛑 **Live scanner only on Android**: `CardScanner.kt` puts CameraX
  **behind** the transparent web view (like the `windowed` mode of the QR reader, same CameraX 1.5.1) and
  hands the frames to Rust **over JNI** (`NativeBridge.wantsFrame`/`NativeBridge.deliverFrame`, `recognize/live.rs`: a slot
  for one frame, `Tracking` decides when to read and that the same card is not counted twice until it
  leaves); never over IPC or `getUserMedia`. The screen, in a portal outside `#root` with
  `html[data-scanner]` (`index.css`). Screen in `features/recognize/`, store `recognize-store.ts`; with
  the dialog open the global drag does not add custom cards. Desktop: drop or choose photos, no webcam.
- OCR: `originals.rs` looks for the original name in any line read
  (n-grams against the local name index, scored by area) and
  `read_footer` gets set, number and language from the footer.
- Export: the “Export PDF” button is split; the three dots
  (`features/export/export-menu.tsx`) copy the list for Moxfield, Arena,
  MTGO or as plain text, save it for MTGO (`.txt`) and save the
  `.tapdeck`. The list is written by `tapete_core::decklist::export_list` (from the
  deck's cards; the sections, by the name in the written list; without
  tokens or blank slots).
- **Card marks** (Pablo, 2026-10-19): `DeckCard.mark` = design
  variant, optional or sideboard (“Mark” submenu of the slot, violet
  badge). They are printed, but `tapete_core::model::counted` leaves them out of the
  size, the copies and the statistics (of the variants of a card one counts
  if none is unmarked; `DeckStats.setAside` says how many) and out of the
  exported list (the sideboard goes to the sideboard). On loading the list, the
  Sideboard section arrives as sideboard and the Maybeboard (if included) as optional.
- Deck language by hand: `decks.lang_override` (migration 0004; does not touch
  `updated_at`), `deck_lang_set`, “Language” submenu of the library.
- **Deck format by hand** (Pablo, 2026-11-24): `decks.kind_override` (migration 0012; does not touch `updated_at`),
  `deck_kind_set`/`deck_kind_get`, “Format” submenu of the library and the selector of the statistics (which now
  saves). It rules over `stats::deduce` (applied in `library::details` after the cache) and, in “Play”, over
  everything (`deckFormat`); without it, a game list with a commander is Commander. It travels in the `.tapdeck`
  (`Library.deck_kind`). `deduce`: Commander with 90 cards or more almost singleton, with no upper cap (the
  alternatives of a Commander take it past 110).
- **tweakcn themes** (Pablo, 2026-10-19): `themes.rs` downloads a theme by id or
  link (`tweakcn.com/r/themes/<id>`; the community has no API: its gallery goes in
  an iframe inside the dialog, its share button copies the link and Ctrl+V anywhere
  in the dialog shows it), turns it into CSS in the format of
  `themes.css` (`[data-theme="tw-<id>"]`, only variables with checked name and
  value) and downloads its Google Fonts fonts to `app_data_dir/themes/`,
  served by `tapimg://…/f/<fingerprint>.woff2`. On screen,
  `lib/installed-themes.ts` puts them at the end of `THEMES` and in a `<style>`
  before mounting (`main.tsx`): `theme-provider.tsx` is read-only
  (inherited from judlex) and only accepts themes that are in `THEMES`. The modal is
  `features/settings/tweakcn-themes.tsx` (“More themes…” in Appearance).
- **App icon in the theme color** (`lib/live-icon.ts` → `app_icon`, `src-tauri/src/app_icon.rs`; Pablo, 2026-12-07 for
  Windows and macOS): the window icon everywhere, and the tray one; on Linux the user icon theme, a launcher copy and the desktop
  shortcuts; on Windows the `.lnk` of the Start menu, desktop and pinned taskbar point to a color `.ico`
  (`app_icon/win.rs`, COM; `tapete_core::icon::ico`); on macOS the Dock (`applicationIconImage`) and the bundle's custom
  icon (`app_icon/mac.rs`, `NSWorkspace.setIcon`). 🛑 Only shortcuts that open this app and keep its icon (or one of
  ours) are touched; factory colors restore the original; it is redone at startup (updates rewrite shortcuts and bundle).
- **In-app updates** (Pablo, 2026-10-19): `updater.rs` +
  `commands/updater.rs` (`tauri-plugin-updater`, only from Rust). It reads
  `releases/latest/download/latest.json` (only published releases
  count), downloads the package of the installer it was installed with
  (`.deb`/`.rpm` through `pkexec`, AppImage, NSIS, `.app`), checks the signature
  (`requireSignedVersion`) and installs with `request_restart`. Never with a
  long job in progress (`Busy`), and it saves the deck first. On screen:
  `stores/update-store.ts`, `features/shell/auto-update.tsx`
  (at startup and every 6 h if `ui-store.autoUpdate`, on from the factory;
  button in the bar; the notices —downloading with the %, ready to restart,
  failure— are put up by `useUpdateNotices`, whether it downloads by itself or from Settings),
  the little dot on the Settings button (amber while downloading, the app's colour
  when it is ready) and `features/settings/updates.tsx` (with
  “Restart and update” also in the Settings header).
  🛑 The private key is in Pablo's `~/.tauri/proxy-builder.key` (without a
  password) and in the `TAURI_SIGNING_PRIVATE_KEY` secret; the public one, in
  `tauri.conf.json`. If it is lost, nobody receives any more updates.
  `pnpm release` puts the notes in the draft's `latest.json`.
- **The fixed Windows installer** (Pablo, 2026-12-24; `lib/first-update.ts`, `features/shell/first-update.tsx`): the
  website always offers the same `.exe` (chosen in the server's panel, Downloads), because SmartScreen trusts an unsigned
  file by how many people have run it. On Windows a fresh install updates itself **before** `App` is mounted, and so does
  one that finds data from a newer version (`tapete.lastVersion`), which never opens by itself without updating. 🛑 That old
  version has to be able to jump to the latest for ever: never change the signing key or the address of `latest.json`, and
  no migration may stop an earlier version from opening the database.
- **System tray** (Pablo, 2026-12-20; `src-tauri/src/tray.rs`, `features/shell/tray-menu.tsx`, `settings/tray.tsx`): closing
  the window hides it without asking (`tray_hide`, after saving) and the app stays in the tray; `ui-store.closeToTray`, on by
  default. The menu opens it where it was or on a tab (`tray://view` → `changeView`) and «Exit Tapete» (`tray://exit`) is the real
  close, through `ConfirmClose` and the watchdog. The texts arrive from the screen (`tray_set`) and the color from `app_icon.rs`.
  🛑 On Linux it only hides if somebody shows the icons (`tray::available`, asked on every close): GNOME without its extension
  would leave an app nobody can reach. 🛑 Hiding a window on X11 gives a false move that window-state would save: `tray::hide`
  keeps the good state and `tray::on_exit` puts it back. 🛑 The window is brought back only with `tray::show` (Pablo, 2026-12-23): on Linux
  Tauri's `show` + `set_focus` left it behind the app in use (the focus is dropped while it is hidden, and asked for without a time);
  `to_front` presents it with the time of the X server.
- **Support Tapete** (Pablo, 2026-12-22; `features/settings/about.tsx`, `support_open`): Settings > «About» opens
  `/support` of the server in the browser, 🛑 never a donation platform's address, with nothing about the person, and the
  app never brings it up by itself. 🛑 Donating unlocks nothing. Whether there are donations is said by the server (its
  `/admin/support`, off by default).
- **Help and suggestions** (Pablo, 2026-12-31; `contact.rs`, `features/settings/contact-dialog.tsx`, `POST /api/v1/contact`; the web has the same in
  `/contact` and the server's panel reads it in `/admin/contact`): Settings > «About». The email is required. With it goes a random code made up only
  for this (`contact.device`), 🛑 never `usage.id` nor the Friends key, which would then say whose they are: that is why it is not signed. 🛑 Whoever is
  blocked is never told, here either: the server answers them the same.
- **The devices that open the app** (Pablo, 2026-12-28; `usage.rs`, `/api/v1/device`): with Friends on or off, so that the server's panel
  knows them. A random identifier made up only for this (`usage.id`), told at every startup and as soon as something changes
  (`Usage::changed`: language, Friends). 🛑 **No name** (Pablo decided on anonymous; the automatic one is the computer's) and never through
  `friends/client.rs`: the signature would join the device with the person. Another field means changing the server's privacy page.
  On by default, switch in Settings > About (`usage.count`), which also deletes it from the server; a debug build only tells with `TAPETE_SERVER`.
- **Leaving with things half done asks.** Exiting (or closing the window without a tray)
  (`features/shell/confirm-close.tsx`, `onCloseRequested`) saves the deck and,
  if there is a long job, an update downloading, the card being designed
  not saved or a dialog with something in progress or unsaved, stops the close and
  asks (`lib/close-guard.ts`; with the card unsaved, “Save and close”).
  Changing card or screen from Design asks the same way and offers
  “Save and continue” (`ConfirmDialog` with `alternativeAction`;
  `stores/editing-store.ts` says how to save the card). A dialog with a
  process or changes of its own declares it with `useCloseGuardState`
  (`lib/open-dialogs.ts`): `components/ui/` is read-only. 🛑 Closing
  is done by `destroy()`, with the `core:window:allow-destroy` permission
  (`capabilities/default.json`): without it the window does not close.
- The window starts hidden and with a dark background (`tauri.conf.json`) and
  `main.tsx` shows it after the first frame (no white flash); the
  window-state does not save visibility.
- **Card editor (2.0).** The plan is `plans/20261014 - editor-de-cartas/`.
  - Out of beta since 2026-10-19 (Pablo): always mounted, without a
    switch in Settings or a “Beta” label.
  - **Design languages** (Pablo, 2026-10-21; plan
    `plans/20261021 - idiomas-y-emoji/`): `DesignLang` has the 15 of the
    interface. `ByLang` always keeps `es` and `en` and the others only if
    they exist (`others`), so adding languages changes neither an es/en design nor its
    fingerprint (the fingerprints changed once, with the 4.1.2 names; tests
    `spanish_and_english_fingerprints_are_unchanged` and `old_design_rewrites_with_only_new_names`,
    with `tests/compatibility/design-2.5.9.json`). On screen they are read with
    `lib/by-language.ts` (`ts-rs` only sees `es`/`en`). Printed names and “no
    text” of the other languages in `FaceData.printed_names` and
    `CardData.textless` (by code; `printed_name_es` and `textless_es`
    are still separate fields). The app always downloads Spanish and also the
    deck's design language (`draft::full_data`, `add_language`); on
    changing it, `design_complete_lang` (`design/language.rs`) completes the
    cards that need it. `ro`, `pl`, `nl`, `uk` have no cards: rules
    in English and type from `tapete-core::design::language_types` (tables taken from
    real cards; those of these four, without an official source). The fixed words
    (“LEVEL”, Fuse, the footer code) in `engine_texts.rs`. Japanese,
    Korean and Chinese: Noto Sans JP/KR/SC/TC downloaded separately
    (`design/cjk_fonts.rs`, `assets/cjk-fonts.json`, to
    `app_data_dir/cjk-fonts/`); without them, `MissingFonts` notice. Whatever Latin or Cyrillic
    a font lacks comes out in Spectral or Montserrat
    (`Fonts::set_fallbacks`).
  - Engine in `tapete-core::design`: `model` (CardDesign, CardData, Collection),
    `effective` (card > collection > factory, and the fingerprint), `pack` (frame
    format, see `docs/frame-packs.md`), `text` and `paint` (parley +
    tiny-skia), `render` (one face on a canvas of any size),
    `compose` (split, aftermath, flip, battle, meld, large ones),
    `layout_engine` (card layout and body of each face), `structure`
    (abilities, chapters, levels… of the text, and the dungeon floor plan:
    rooms joined with their doors, like the printed ones), `bodies` (sections with
    badges), `emoji` (colour emoji: embedded Noto Color Emoji COLRv1,
    parley's generic emoji family, layers, gradients and blend modes
    painted with skrifa's `ColorPainter`; Pablo, 2026-10-20 and 2026-10-21),
    `engine_texts` (fixed words by language) and `language_types` (type
    lines without network). House pack in `assets/frames/builtin/`; fonts in
    `assets/fonts/`. Goldens in `tests/goldens/` and `tests/goldens/layouts/`
    (with real data in `layouts/data/`, downloaded by
    `draft::live_tests::data_for_layouts`).
  - App: `design/{draft,resources,paint,preview,art,batch,png,translation}.rs`
    and `commands/design.rs`. Design images are protected from the gc
    with `blob_refs`; the preview goes through `tapimg://…/d/<fingerprint>/<width>`.
    The PDF paints each designed card from the design at its size and PPI.
  - Large cards (planes, schemes, Vanguard): their own sheets at the end of the
    `PagePlan` (`big_grid`, `big_cells`, `Page.big`).
  - 🛑 **“Original” frames** (Pablo, 2026-10-15): M15 image frames from
    Card Conjurer (PNG layers of the pack). They do not go in the repo or in the
    installers: they are downloaded on choosing them (`design/original.rs`, fixed
    commit and SHA-256 of each PNG in `tapete-core/assets/frames/original/images.json`).
    Classic, extended and borderless have the same marble and parchment (Pablo,
    2026-10-21): pieces of the normal frame over the others with `mask` and
    `from` of the PNG layers (pack format 3). If a new version asks for
    images that are not there, it loads without those styles (`original::load`) and
    downloads them by itself at startup (`original::complete`).
  - **Free fonts to download** (Pablo, 2026-10-15): OFL catalogue from
    Google Fonts in `src-tauri/assets/free-fonts.json` (fixed commit and
    SHA-256 of each file; for titles, with a classic/medieval/fantasy air, and
    for rules, all readable and without thin strokes). `design/free_fonts.rs`
    downloads them and imports them as custom fonts; the screen samples
    are PNGs in `src/assets/fonts/`. Pixelify Sans also serves as a free
    alternative to the font of the Balatro pack.
  - **Downloadable packs** (Pablo, 2026-10-19): `design/downloadable_packs.rs` with
    the manifest `assets/downloadable-packs.json` (fixed commit and SHA-256 per
    file) of the repo `PoolFlamingo/tapete-packs` (formerly `proxy-builder-packs`; Pablo uploads it; on
    changing a pack, `python -I source/manifest.py . <commit>`, from the pack folder, gives its
    new entry). At startup, `downloadable_packs::complete` brings an already
    downloaded pack up to date with the files of this version's manifest (one never downloaded is not
    touched). If a deck asks for known frames that are not there (Original, Balatro: a deck
    that came from another device), `packs_missing` + `MissingPacksNotice` warn about it with a
    “Download” button (in Design and in the table entry); nothing is downloaded without it. By hand they are downloaded in “Fonts,
    frames and symbols” (not on the phone), in the pack selector and in Settings > Frame
    packs (`settings/frame-packs.tsx`, the fixed place on the phone). The first one is **Balatro** (pixel art, 7 templates as styles
    of the pack itself, with their variants). A card with its own frame from another pack
    that its collection does not use does not use the collection's fonts if the pack brings its own
    (`EffectiveDesign::other_pack`). The pack format (version 4; own styles, conditions by type/colours, pixel scaling,
    own symbols and labels…) is in `docs/frame-packs.md`; packs of versions 1 to 3 are still read. The
    pack work (PSD → layers, `source/convert.py` and `source/build.py`) is
    that repo, cloned next to this one (`../tapete-app-packs/`, Pablo,
    2026-10-19; it has its own sessions), with folders and files in
    English (`layers/`, `fonts/`, `symbols/`, `labels/`, `extras/{cards,tokens,backs,lands}`);
    the style ids (`land`, `planet`, `spectral`, `voucher`) and the keys of
    the JSON files are English too; the Spanish ones of earlier versions are still read, because decks and packs on disk have them.
  - Squeezing of the title and the type: limit (`title_squeeze_min`, 55–75 %) and
    a minimum that is always applied (`title_squeeze_base`, 100 % = nothing), in the
    collection or in the card (`text::fitted_line_with_base`).
  - Fine tuning (`FineTuning`, in the collection or the card's own):
    height of each text, size of each one (`titleSize`… in proportion; in
    the rules, without a value it is “automatic”) and line spacing of rules and footer,
    more opaque rules box, radius of the art
    window (`artWindow` of the pack) and of the card (without it, rounded on
    screen and square when printing).
  - Frame colour and rules box in image frames (Original,
    Balatro): hand-made gradient = two blended layers, own colour = the tinted
    neutral layer (`render::FrameExtra`), and the requested box is painted in the
    `rulesBoxTint` layers of the pack. The definition of the Original frames on
    disk is brought up to date on loading (`original::refresh_definition`).
  - Real-time preview: `lib/live-image.ts` (requested at the pace of the
    change, the last one wins, smaller while dragging).
  - Moving the art (drag, wheel, framing sliders) does not
    wait for Rust: `design_overlay` paints the card without art once
    (`render_overlay`, only normal faces) and says where the hole goes;
    `design/live-art.tsx` puts the art underneath (`tapimg://…/b/`)
    with the same computation as `paint_art` (`design/framing.ts`). On stopping
    the exact card comes in. Composed and large ones still go the normal way.
- **Experimental decks** (Pablo, 2026-12-23): for cards not out yet. The mark is `decks.experimental` (migration 19; does not touch `updated_at`,
  travels in the `.tapdeck`; properties and menu of the deck, `stores/experimental-store.ts`); what each card is goes in `DeckCard.own_data`
  (a `CardData` written by hand, apart from the design: a photo can stay as the image). Pure part in `tapete-core::design::own_card` (cost, type
  line in any language, a pasted spoiler, what the OCR reads: `from_lines`), app in `src-tauri/src/design/own_cards.rs` and
  `commands/own_cards.rs`, screen in `features/own-card/`. 🛑 `DeckCard::own()` only gives it for a card linked to nothing: a link always wins.
  🛑 The mark only allows creating; taking it off loses nothing. On loading a list, what is not found goes in as a proxy with its name, and
  🛑 one that was already written keeps its data (`proxiesForList`). They have no price or legality, and none is invented
  (`DeckStats.unreleased`). At the table, only with «Allow experimental cards», off by default,
  🛑 but the game list editor always shows them (`unidentified::in_the_editor`; Pablo, 2026-12-23): making a list is not playing it. «Are they out yet?» asks Scryfall by exact name.
- **Library** (`features/library/`): the user's tags (`store/tags.rs`,
  tables `tags` and `deck_tags`), favourites, notes and chosen cover
  (`decks.pinned/notes/cover_card_id`, migration 0003; they do not touch `updated_at`).
  The details of each deck (colours, kind, price, languages, formats…) are
  computed by `library.rs` without network with the Scryfall cache and kept in
  memory by `updated_at`. On screen: `organize.ts` (filter, sort,
  group —by tag a deck appears in each one— and selection, with tests),
  `store.ts`, `preferences.ts` (view, order and groups are remembered; filters
  are not), grid and list (columns by width), tags
  sidebar, shared deck menu (dropdown and right click; with several
  chosen it acts on all) and the properties dialog. The `.tapdeck` carries
  tags and notes.
- **Sample decks** (Pablo, 2026-12-06): `features/library/sample-*` (`SAMPLE_DECKS`, ten Commander lists taken from EDHREC's
  average decks and checked against Scryfall; `addSampleDeck` creates the deck without opening it). «Sample decks…» in the
  library toolbar and in the empty state. The lists are plain text in `sample-lists.ts`.
- “Edit card” applies to the card, to its copies (same image: everything) or to
  all (only the colour): `features/card-editor/propagate.ts`.
- The `README.md` (in English) is the app's presentation (Pablo, 2026-10-14):
  what it does, with screenshots in `docs/screenshots/` taken from the app on Xvfb with
  a sample deck; development matters go at the end. `README.es.md` is its copy
  in Spanish (Pablo, 2026-10-15): any change goes to both, with the same
  sections and screenshots. The English ones come from the app in English and go in
  `docs/screenshots/en/` with the same names; the Spanish ones, in
  `docs/screenshots/`.
- Factory language of the app: English (Pablo, 2026-10-15); the other 14 are
  chosen in Settings (`components/language-picker.tsx`, with flag) and are
  remembered (`language-provider`, `tapete.lang`). English ships in the main bundle; each other
  dictionary is a separate chunk loaded on choosing it (`i18n/load.ts`); `main.tsx` waits
  for it before the first paint.
- **Noto emoji** (Pablo, 2026-10-21): in the interface, the Noto Color Emoji SVGs
  the app uses (the language flags) in `src/assets/emoji/`
  (copied by `scripts/emoji-noto.mjs`, fixed commit and SHA-256 in
  `sources.json`; Spain's, as PNG) and painted with `<Emoji>` /
  `<Flag>` (`components/emoji.tsx`). On cards, `Noto-COLRv1.ttf`
  embedded (`render.rs`, `EMOJI_FONT`) and painted with its gradients and
  layers (`design/emoji.rs`); only cards with emoji change fingerprint
  (`|emoji-noto`).
- Releases: done by Pablo (or Claude Code in his VS Code), not this session.
  The release text: `--notes "…"`, `--notes-file <path>` or
  `--no-notes`; without any, it opens `$EDITOR` (`scripts/release-notes.mjs`).
  🛑 **macOS never holds a release back** (Pablo, 2026-12-23): GitHub is short of arm64 Macs on weekday afternoons and
  cancels a job after 15 min without one. It is built apart (`release-macos.yml`, on `macos-26-intel`, never
  `macos-latest`, which is arm64) and `release.mjs` publishes as soon as Linux, Windows and Android are ready; whoever
  finishes last puts macOS into `latest.json` (`scripts/release-macos.mjs`), and `release-macos-retry.yml` starts again
  only what had no machine (never something cancelled by hand or a real failure).
- **Name: Tapete** (4.0.0; plan `plans/20261109 - tapete/`; the technical names, since 4.3, see the
  tables at the top). The logo is the
  website's (`src-tauri/icons/logo.svg`, `game-icons:card-play`, CC BY 3.0, requires attribution): it is
  redone with `cargo run -p tapete-core --example icon`, `pnpm tauri icon
  src-tauri/icons/logo-1024.png` and `python3 scripts/app-icon.py`; on screen, `<Logo>`
  (`components/logo.tsx`). The `User-Agent` of every request is `tls::USER_AGENT`. With the change of
  name, the `.deb`/`.rpm` declare that they replace `proxy-builder` and the Windows installer
  silently uninstalls the old one (`src-tauri/windows/hooks.nsh`).
- 🛑 **The Tapete seal** (Pablo, 2026-11-09; plan Phase B): “Tapete · Not for sale” in the card's
  language, on everything that is printed or exported, and **it cannot be turned off**. **Its look can be chosen** (Pablo, 2026-12-09):
  `seal::SealStyle` in `PrintSettings::seal` (export panel, «Tapete seal»; saved with the deck and the presets): size 80–150 %
  (`MIN_SIZE`/`MAX_SIZE`, clamped by `factor`), weight normal or thin (Montserrat 600/400; the CJK subsets have a single one),
  the pill always, and the position: automatic (the search below) or fixed on an edge (`SealPosition::spot`), horizontal at the
  top or bottom, vertical on the sides with the foot of the letters outwards, never towards the center. Every edge is the same
  computation in the seal's own frame (`seal::Rect::{to_card, transform}`): `draw` blends it turned and `pdf::seal` draws it with
  that transform. The factory look is not written in `RenderSpec` (`seal_style`), so earlier render keys stay valid; the
  thumbnail gets it with `PreviewParams.seal_style`. Everything in `tapete-core::seal`: the texts
  (`assets/seal/texts.json`: that of the card and the margin line of each sheet), the fonts (Montserrat at weight 600; for
  ja/ko/zhs/zht, 7 KB subsets of Noto CJK that `scripts/seal-fonts.py` produces with fontTools, from the
  fonts pinned in `cjk-fonts.json`), the glyphs already placed (`text_line`, without kerning: a single computation for screen and paper),
  `rect` (in fractions of the card) and `place`, which looks at the card: centred in the bottom strip, **below** the
  artist and the copyright; it tries `SPOTS` (lower and down to 80 % if the footer of a custom frame goes lower) and the first one
  with a plain background goes alone, white or black by contrast; if none, a semi-transparent dark pill. A **designed** card (`Origin::Design`, `place_as`) first tries the first footer line (`UPPER_FOOTER`, next to the number and the rarity) and each spot also against the right, with a stricter background test (`MAX_STROKES`); a custom image, as always. Where it goes: in the
  PDF as **vector text on top** (`pdf::seal`; the JPEG still passes through as is), with the placement decided on
  preparing each image (`seal::placements`, in `commands/export.rs`) and the margin line in the app's language
  (`export_pdf` receives `lang`); **painted** on the thumbnail of the sheets (only if `slot-view` asks for it with
  `PreviewParams.seal` = `Slot.seal`, which is decided by `seal::card_language`), on saving a card as an image
  (`commands/card_image.rs`) and in the design PNGs (`design/png.rs`). **Never** at the table, in the editor or in the other
  thumbnails. Without a seal, `RenderSpec` does not change key (the earlier caches are valid).
- Factory values (Pablo, 2026-10-13): 2 mm of white spacing,
  bleed 0, cut guides off and “Fill corners” off (what is
  transparent comes out in the paper colour; `corners::fill` only if turned on).
- 🛑 Framing (Pablo, 2026-10-13): the image is **stretched** to the exact slot
  (`imaging::frame`), even if it deforms a little; it is only cropped if the
  ratio is further off than 15 % (`MAX_STRETCH`).
- 🛑 Modals are 100 % opaque with any material or skin (rule at the
  end of `src/index.css`).

- **Android** (Pablo, 2026-11-02; plan `plans/20261025 - version-movil/`): `src-tauri/gen/android/`
  is in git (minSdk 26, `com.estigio.proxybuilder`, `intent-filter` for `proxybuilder://` and for
  `.tapdeck`; the release only `aarch64`), `tauri.android.conf.json` (JSON patch: `app.windows`
  is replaced whole), `capabilities/{default,desktop,mobile}.json` (desktop things go with
  `platforms`), `src/{tls,lifecycle,android,file_access,open_file}.rs`, `commands/file_access.rs` and
  `plugins/android-extra/`. On Android the updater downloads the APK to `app_cache_dir/actualizacion/`,
  checks the minisign signature and opens it with the system installer (`android-{ARCH}` in
  `latest.json`); that is written by `scripts/release.mjs` (`android-aarch64` entry), not by the
  `android` job of `release.yml`, which only uploads the `.apk` and its `.sig` (with `--app-version`).
  `actualizar-local` (Cargo feature to test with a local `latest.json`) is **never** turned on
  in CI or in a release. 🛑 **The APK signing key** (local `keystore.properties`, secrets
  `ANDROID_KEY_ALIAS`/`ANDROID_KEY_PASSWORD`/`ANDROID_KEY_BASE64`; the commands, in
  `plans/20261025 - version-movil/lista-de-pablo.md`) is as irreplaceable as the updater's one:
  an APK signed with another does not install over it and uninstalling deletes the library.
  🛑 **A new Android dependency is tested with the release APK, not with the `android dev` one**
  (Pablo, 2026-11-10): the release goes through R8 in full mode (AGP 9), where a `-keep class X` no longer
  keeps the constructor, and what a library creates by reflection disappears. 4.0.0 closed on
  opening because of WorkManager's `WorkDatabase_Impl()`. Rules in `plugins/android-extra/android/consumer-rules.pro`
  (the plugin's things) and `gen/android/app/proguard-rules.pro` (ML Kit). To test: `pnpm tauri android build --apk
  --target x86_64`, `zipalign` + `apksigner` with `~/.android/debug.keystore`, install on the emulator and look at
  `adb logcat` (`FATAL`, `NoSuchMethodException`, `ComponentDiscovery`).
- **Friends and messages** (Pablo, 2026-11-09; plan `plans/20261109 - tapete/`, Phase D): the Tapete server
  (`/home/estigio/Projects/Nextjs/tapete`, Next.js + SurrealDB; its contract in `docs/api.md`) only stores
  public keys, friendships and **encrypted** messages: it never sees the text. Nothing of Friends is called without accepting first
  (`friends.active`, `features/friends/consent.tsx`). Rust in `src-tauri/src/friends/`: `signature.rs` (every
  request signed with the node's ed25519 key: `TAPETE-v1`, method, path, time, nonce and SHA-256 of the body),
  `encryption.rs` (X25519 taken from the same seed with HKDF, `info` `tapete/cifrado/v1`; `crypto_box`, format
  `[1][nonce 24][box]`; safety number), `client.rs` (`PRODUCTION`; in debug, `TAPETE_SERVER`, also at compile time: the Android app does not see the variables),
  `sync_now.rs` (at once with each notice from `/events`; otherwise, every 60 s, 10 s with a chat open without
  `/events`, stopped in the background, with growing wait), `live.rs` (🛑 the live notices over SSE,
  `GET /events`: `hola`/`cambio` only wake the `sync`, they never carry data; `escribiendo` → `friends://typing`;
  it is closed in the background with `cut_off.notify_waiters()`, never `notify_one`: a stored notice would cut the
  next connection; a 404 without JSON = old server, it is given up and the `sync` remains),
  `notifications.rs` (system notification only without focus and never with the message text; Rust writes no prose: the
  texts arrive from the screen with `friends_texts`), `background.rs` (with the app closed, on Android: WorkManager every ~15 min
  wakes the plugin's `FriendNotificationsWorker.kt`, which opens the key with the `Vault` and calls `NativeBridge.checkNotifications` over JNI; 🛑 it only looks:
  `sync` without cursor, `ack` or database, and it never writes the identity files; texts and notified ones in
  `app_data_dir/friends/`; the notification permission is asked in `friends_enable`). 🛑 The vectors of `friends/vectors/*.json` are an exact
  copy of the server's: if they change, on both sides. Conversations in `store/friends.rs` (migration
  0010, `friend_messages`, `friend_keys`: an encryption key that changes is flagged and removes what was verified;
  0011, `friend_aliases`: the name and note I give a friend, only here, `friends_personal`, `friendName`).
  “Your name” in Friends is the same as in deck transfer (`transfer_name_set`, which wakes the `sync` for the `hello`).
  **Status** (Pablo, 2026-12-18; `friends/presence.rs`, `my-status.tsx`): online, away (by itself after 10 min without
  using the app), do not disturb (no system notifications, also with the app closed) or invisible, a status message
  (not encrypted) and the type of game (solo, local, online; 1v1, 2v2, 3v3, teams, free-for-all: never how many or with
  whom), which can be turned off. 🛑 `POST /presence` goes **before** `sync` and `/events` (`announce_first`) and, when
  invisible, without it neither goes out. The server hides the invisible ones (offline, «last seen» frozen): never show
  or log anything that tells them apart.
  `friends_*` commands, screen in `features/friends/` and `stores/friends-store.ts`. A game invitation is
  a message with the direct code **without IP** (`net::code::relay_only`); inviting works like in Steam (Pablo, 2026-11-10):
  “Invite friends” in the waiting room (`table/net/invite-friends.tsx`) or “Invite to a game” in the chat, which without a
  game sets `inviteTo` and “Play online” creates it by itself with the chosen deck; “Join” in the invitation joins at once
  (`requestJoin`). On Android every friends notification goes through `FriendNotificationsWorker.notifyFriend` (`android::notify_friend`), never through
  `tauri-plugin-notification` (“ⓘ” icon and, expanded, no text). Links that are shared: the web
  ones (`deep_link_invitation` → `/join/<code>`, `deep_link_friend` → `/friend/<TAP-…>`); those that open the app,
  `tapete://unirse/…` and `tapete://amigo/…` (`deep_link.rs`, event `link://incoming`). Changing the identity
  (`net_identity_import`) is another person for the server: `friends::sync_now::key_replaced`.
- **Passing decks between devices** (Pablo, 2026-11-02): `src-tauri/src/transfer/` (ALPN
  `tapete/deck/1` on **the same node** as the table; `TPD1-` code as opposed to the game's
  `TP1-`; “nearby devices” by mDNS with `iroh-mdns-address-lookup` (🛑 the `Search` is rebuilt every `RENEW`, 5 s,
  keeping the list: an old search does not always see whoever opens “Receive” afterwards on a real Wi-Fi; and
  `search_request` keeps a slow search from being stored after a stop); QR in Rust; offer ≤ 64 KiB; the
  `.tapdeck` by stream, without a fixed cap: free disk space rules, `transfer::fits_when_receiving`), `features/transfer/` and `lib/scanner.ts` (the only entry to the scanning
  plugin). The code also works at a distance through the relays (end-to-end encryption, without
  an account). 🛑 One `accept` loop per node: whoever accepts connections on it calls
  `transfer::yield_node(ep.id())` and hands `ALPN_DECK` to `Table::handle_deck`. “It is the same deck” =
  lineage (`deck_lineage`, migration 0009, apart from the deck and without touching `updated_at`; it travels in
  `Library` of the `.tapdeck`); `tapete_core::share::without_proxies` removes the proxies keeping
  the card ids; “Replace” keeps id, name, tags, favourite, notes, language and
  history of the deck here. `ts-rs` types with a generic name carry `#[ts(rename)]`
  (`ts-rs` writes by name and they overwrite each other).
  **Light packages** (Pablo, 2026-11-04): `package::Mode` (`Optimized`, the factory one when sharing; `Original`; `WithoutProxies`). Optimized turns
  into JPEG the uploaded PNGs without transparency (`tapete_core::imaging::compact`, quality 92 and 85 for the “before” ones, same dimensions) and `replace_fingerprints` corrects the whole manifest;
  the store of whoever shares does not change and it is a normal package (only JPEG instead of PNG). The size in the offer is an estimate (`jpeg_weight`) and the “Replace” warning comes from `OfferedDeck.optimized`.
  A device's name is `net.nickname` or, if empty, the system's (`transfer::device_name`; changed in “Receive”, the mDNS announcement publishes it without restarting).
  **Optimizing on one's own device** (Pablo, 2026-11-04): `optimize.rs`, “Free up space” (`features/library/free-space-dialog.tsx`). 🛑 It cannot be undone: first all the JPEGs (cancelling changes nothing), then each deck with `decks::save_images`
  (it does not touch `updated_at` or the lineage time) and at the end `delete_unused` (only what nobody uses: another deck, a collection, the table). Not with a game or a job in progress (`Busy`) or from Design, and the open deck goes with `lendDeck`.
  🛑 Everything that writes in Rust a deck that may be open in the editor (replace,
  complete images) first goes through `lendDeck` (`deck-store.ts`): it saves what is pending, stops
  the autosave and reloads when done; otherwise, the autosave overwrites what Rust wrote.
  Replace is undone with the earlier copy if something fails (`package.rs`, `LocalCopy`). Without the secret
  only whoever brings the pass of the mDNS announcement (`Hello.pass`, new on each “Receive”) gets in, and the person accepts the 8-digit code; 🛑 never decide by the other's IP (the relay and IPv6 make it fail, and carriers' CGNAT passes a stranger off as “local”). 🛑 A `.tapdeck` is never held whole in memory: it is read and written image by image (`package.rs`). The code works at a distance through the relay; `remote_capable` says whether it carries it already. The QR carries the IPs; the one that is copied and shared (`messageCode`), only the relay. The
  `accept` loop of `transfer/` lives only while “Receive” is open. `file_share`
  only accepts a `content://` URI or a file inside `app_cache_dir`. The `MulticastLock` is
  requested through `MulticastUse` (`android.rs` keeps the count). Network failures that are not HTTP, with
  `error::non_http_network_error`. If in the release only the `android` job fails, `release.mjs` warns and
  carries on without the `android-aarch64` entry.

## Way of working

- 🛑 **Everything works in every situation, unless there is a justified reason** (Pablo, 2026-12-31): alone, local or online,
  host or guest, desktop or phone, a new game or one resumed, after undoing or reconnecting. A control that is shown works; when it
  does not, it is made to work, never hidden to cover the hole. A real exception (hidden information, what is somebody else's, what
  the system cannot do) is written down with its reason, in the code and here or in the wiki, and the screen does not offer it.

Programming and tests are done on the cloud machine (with WebKitGTK
installed to compile the app crate), it is synced to
`/home/estigio/Projects/Tauri/tapete-app` and Pablo starts the app on his
machine. The plans (`plans/`) are not versioned.

- 🛑 **Changes arrive as uncommitted edits** (Pablo, 2026-10-14): he
  wants to see them in his working tree and make the commits himself. In the cloud no
  commit is made: a patch is produced (`git diff --binary` since the last thing that
  was sent to him), copied to his `tmp/` and applied there with `git apply` (without
  commit). His machine has neither cargo nor pnpm: everything is compiled and tested
  here before sending it.
- 🛑 **Do not push to GitHub from the cloud** (Pablo, 2026-10-14): each push launches
  CI and he gets emails if it fails. He decides when to commit, push and
  release a version. Before sending a patch, the same as CI
  (`pnpm bindings`, `pnpm check`, `pnpm check:rust-fmt`, `pnpm check:clippy`
  with the clippy of the latest stable, and `pnpm test:rust`), with
  `biome check --write` and `cargo fmt` run first (lint-staged would do it on
  committing).
- Testing the window in the cloud: `Xvfb :99` and the app with
  `WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1`. Without
  that, on a screen without a GPU the entry animations of dialogs do not
  advance and they stay invisible (but open and blocking the clicks). On
  Pablo's machine it is not needed.

## Wiki (documentation)

The project's full documentation lives in the GitHub wiki
(`https://github.com/PoolFlamingo/tapete/wiki`), **in English (the reference
language) and in Spanish**. It is a
separate repo (`PoolFlamingo/tapete.wiki`) with its local clone in
`/home/estigio/Projects/Tauri/tapete.wiki/`, next to this one and to the
packs one (`tapete-app-packs`). The GitHub repos were renamed (Pablo, 2026-11-09):
`PoolFlamingo/tapete`, `tapete.wiki` and `tapete-packs`; GitHub redirects the old names (the
installed copies update and download packs through them: checked with `curl`). 🛑 **Never create a
repo `PoolFlamingo/proxy-builder` or `proxy-builder-packs`**: GitHub would remove the redirect and the
old copies would be left without updates or packs. It is not the same as `README.md`/`README.es.md` (the presentation) or as
`docs/frame-packs.md`: the wiki is the reference to understand, extend and
rebuild the app.

- 🛑 **Every change that adds, modifies or removes something is documented in the wiki in
  the same session, before considering it finished** (Pablo, 2026-10-20): a
  user-facing feature, a Rust command, a setting, a format
  (`.tapdeck`, packs, database migration), an architecture rule,
  a change in CI or in the release, a new data folder… The affected pages are
  updated; if the change fits in none, a new page.
- Which page covers which area: the map is in `Documentation.md` and `File-Index.md` of the
  wiki (each area of `src/features/*`, `src-tauri/src/*` and
  `tapete-core::*` has its page). Changes to the “Quick map” of this file
  are reflected there too.
- New page: it is linked from `Documentation.md`, `Documentación.md` and `_Sidebar.md`, and from
  the related pages (each one ends with `## See also`; in the Spanish one,
  `## Véase también`).
- 🛑 **Languages** (Pablo, 2026-10-20): GitHub has no language selector in
  wikis, so each page exists once per language: the English one
  (`User-Guide.md`, the reference) and the Spanish one with **its translated title
  as page name, without prefixes** (`Guía-de-usuario.md`; GitHub takes the
  page title from the file name, which is why `ES-` is not used). Right
  under the `# Title` goes the bar `**English** · [Español](Guía-de-usuario)` (in
  the Spanish one, `[English](User-Guide) · **Español**`), and `_Sidebar.md` puts on
  each line both links (`- [User-Guide](User-Guide) · [Guía de
  usuario](Guía-de-usuario)`); the Spanish index is `Documentación.md` (the English front page, `Documentation.md`). The name of
  the Spanish one comes from the translated `# Title`, with hyphens and without the characters
  `\ / : * ? " < > | # % & { } +`. **A change is written first in English and
  carried over to all versions in the same job**; a version is never left
  out of date, nor is one language pushed without the others. In translations
  code, paths, symbols, errors and already quoted interface texts are not
  translated; in the Spanish one the interface texts are the Spanish ones (`src/i18n/es`);
  links to `Page#anchor` go to the page without anchor (translated
  titles change the anchor); the screenshots of the Spanish one come from
  `docs/screenshots/` and those of the English one from `docs/screenshots/en/`;
  `Inferred:` becomes `Deducido:`; the text of each link is the title of the
  target page in that language. A new language = a version of each page with its
  translated title, its front page (`Documentación` in Spanish), the language bar in all of them
  and its link on each line of `_Sidebar.md`. If a page is renamed, the links of all
  pages and the sidebar are corrected.
- Format: flat files `Name-With-Hyphens.md`, links `[Text](Page-Name)`
  (without `.md`), diagrams in Mermaid, real paths and symbols between
  backticks. It describes the code **as it is now** and, above all, **the
  why** (decisions, invariants, edge cases), without dates or people's
  names. What is not known for certain is marked as `Inferred:`.
- Never in the wiki: keys, key paths, absolute paths of the machine, emails
  or anything from `plans/` (it is not versioned).
- Before pushing: `git pull` in the wiki clone, check that there are no broken
  links between pages or repo paths that no longer exist, `git commit` and
  `git push`. **The wiki is pushed** (Pablo, 2026-10-20): it does not launch CI or send
  emails, unlike this repo, where the rule of not pushing still holds.
  What does still hold: the code reaches Pablo as an uncommitted edit and the
  wiki is pushed on finishing the task; the final message says which pages were
  touched.
- If the wiki does not exist on GitHub yet (it cannot be cloned), it is written anyway
  in the local clone and Pablo is told to create the first page from the
  web; then everything is uploaded.
- On closing each phase (along with reindexing `codebase-memory-mcp`), go over the whole wiki
  against the code in case something fell out of date.

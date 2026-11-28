# Frame packs

A frame pack says how a designed card is painted: where everything goes, in which colours, and which
layers are drawn over the art. The house one (`builtin`) is inside the app, in
`src-tauri/crates/proxy-core/assets/frames/builtin/`, and is written in this same format. A pack made
by anyone works the same.

It is imported from **Design → Fonts, frames and symbols → Frame packs**, as a folder or a `.zip`.
The app copies it to `app_data_dir/frames/<id>/` and checks it on loading: if something is wrong, it
says what (a missing file, a missing slot, a badly written colour…). Imported packs never go into the
repository.

This is **version 4** of the format. Packs of versions 1 to 3, written with Spanish names, keep
working as they are: see [Versions 1 to 3](#versions-1-to-3).

## Files

```
my-pack/
├── pack.json
├── borderless/title.svg
├── borderless/rules.svg
└── …
```

Layers are SVG (with variables, see below) or PNG (image frames, one per colour, see
[PNG layers](#png-layers)). A pack can mix both.

## Measures

Everything is measured in **millimetres** on the 63 × 88 card. The engine scales to the card size and
the output pixels (preview, PDF at 300, 600 or 900 PPI and PNGs come out of the same render). A style
or a layout can bring another size in `size` (`[width, height]`): the battle is `[88, 63]` and the
plane `[127, 88.9]`.

## `pack.json`

```json
{
  "id": "my-pack",
  "name": "My pack",
  "version": 4,
  "palettes": { "W": { … }, "U": { … }, … },
  "fonts": { "title": { … }, … },
  "styles": { "borderless": { … }, "extended": { … }, … },
  "layouts": { "saga": { … }, "battle": { … }, … }
}
```

- **`id`**: letters, digits, `-` and `_`. It cannot be `builtin`. Importing another pack with the same
  `id` replaces it.
- **`version`**: 4. A pack of a later version than the app knows is rejected instead of being painted
  wrongly.

### Palettes

One per colour, named `W`, `U`, `B`, `R`, `G`, `gold`, `artifact`, `land` and `colorless` (all
required). Each one:

| Field | What for |
|-------|----------|
| `light`, `mid`, `dark` | Highlight, body and shadow of the frame (gradient). |
| `tint` | The translucent rules box (borderless). |
| `textBox`, `ink` | The light rules box (classic, extended) and its text. |

Colours are `#rgb`, `#rrggbb` or `#rrggbbaa`. The engine picks the palette by itself: one colour, its
own; two, a gradient between them; three or more, `gold`; no colour, `artifact`, `land` or
`colorless`. The user can force another.

### Fonts

One per role: `title`, `type`, `rules`, `pt` (power/toughness and badge numbers), `footer` and
`ribbon`.

```json
"title": { "family": "Spectral", "weight": 700, "capHeight": 0.66 }
```

`capHeight` is the height of a capital divided by the font size: text is measured by the height of its
capitals, which is what one sees. The family has to be loaded (the house ones are Spectral and
Montserrat; others are imported under **Fonts**). A collection can ask for another font for the title
and the rules. That font (and its weights) was chosen for the collection's pack: a card with its own
frame from **another** pack whose font for that role is not the house one (Balatro) paints with the
pack's.

A font does not need to cover every language: what it lacks of Latin («ș», «ł»…) or Cyrillic comes out
in Spectral or Montserrat, which have it all, instead of boxes. Japanese, Korean and Chinese come out
in Noto Sans JP, KR, SC or TC, which the app downloads the first time one of those design languages is
chosen.

### Styles

The styles the app knows are `borderless`, `extended`, `classic` and `fullArt` (landscape). Each one:

```json
"borderless": {
  "art": { "x": 0, "y": 0, "w": 63, "h": 83 },
  "textBox": { "bottom": 83, "minHeight": 12, "maxHeight": 27.4, "typeBar": 6,
               "padTop": 0.95, "padBottom": 0.75 },
  "defaultBox": "tint",
  "layers": [ { "svg": "borderless/title.svg" },
              { "svg": "borderless/crown.svg", "when": { "crown": true } } ],
  "slots": { "title": { … }, "type": { … }, "rules": { … }, "footer": { … } },
  "layouts": { "token": { … }, "tall": { … } },
  "radius": 3
}
```

- **`art`**: the art window. The image covers it, with the user's framing (zoom, offset, rotation).
- **`textBox`** (optional): the growing rules box. Its bottom edge stays at `bottom` and its height
  goes from `minHeight` to `maxHeight`; the type bar goes above. If the text does not fit even at the
  maximum, the font shrinks 0.1 pt at a time down to 6 pt and, if it still does not fit, the app
  warns. Without `textBox`, the `rules` slot is fixed and the text is centred vertically. The box is as
  tall as the text asks (with little or no text it stays low and the art reaches further down); the
  user can pin it at `maxHeight` with the fine tuning «Height by text» (`rulesBoxDynamic: false`).
- **`defaultBox`**: `tint` (translucent, in the card's colour) or `light`.
- **`layers`**: what is painted over the art, in order. With `when`, only when it holds (see
  [Conditions](#conditions-when)).
- **`slots`**: where each text goes. Required: `title`, `type`, `rules` and `footer`. Also `cost`,
  `pt`, `ribbon`, `emblem`, `symbol` (landscape), `hand` and `life` (Vanguard), and `label`.
- **`radius`**: corner radius on screen (printing is square: the cut rounds it).
- **`legendaryCrown`** (optional): `true` so that legendaries get a crown without asking. Otherwise
  only on borderless.
- **`artFade`** (optional, mm): fades those millimetres at the bottom of the art window to black, so
  the art does not end abruptly (the house extended one uses 12, with 7 of `artFadeExtension`: how far
  the art goes on below its window, fading away). It is a gradient over the art and under the layers,
  soft at both ends, that reaches full black 1.5 mm before the end of the window (the frame usually
  covers that edge). The fine tuning of the card or the collection changes it.
- The `ribbon` layer goes before the frame's when the frame covers the title bar, so it ends up under
  it.
- **`artWindow`** (optional): `{ x, y, w, h, radius, bottomOnly }` in mm. Whatever is outside is
  painted black, with the corners at `radius` (or at the fine tuning's). It goes over the art and under
  the layers. `bottomOnly` rounds only the bottom ones. If the curve is drawn in an image layer (the
  Original frames), `repaint` lists the areas (`[x, y, width, height]` in mm) where, with a radius in
  the fine tuning, the art or the black is painted again over that layer; `repaintAfter` says after how
  many layers (so as not to cover those above). The areas are repainted whole, also next to the type
  bar when the growing box brings it down to them: so everything that moves with `yType` (type bar,
  box) goes in layers after `repaintAfter`, and its ends stay on top.

The fine tuning of a collection or a card moves the `title`, `cost`, `type`, `emblem`, `pt` and
`footer` slots and the `rules` text vertically; it also makes the rules box more opaque and changes the
radii.

If a pack lacks a style, that style comes from the house pack (with the pack's palettes). Same with
tokens: a style without a `token` layout uses the house one.

### PNG layers

Instead of `svg`, a layer can have `png`: an image stretched to the whole card or to `area` (mm).
`{color}` in the path becomes the letter of the frame colour:

```json
{ "png": "m15/m15Frame{color}.png" },
{ "png": "m15/m15PT{color}.png", "area": { "x": 47.7, "y": 77.9, "w": 11.8, "h": 6.5 },
  "colors": { "land": "A" }, "when": { "pt": true } }
```

The default letters are Card Conjurer's: `W U B R G`, `M` (gold), `A` (artifact), `L` (land) and `C`
(colorless). `colors` at the root of the pack or in a layer changes some of them. There must be a PNG
for every palette (the pack does not load if one is missing). Two-colour cards and custom colour ones
use the gold one.

PNGs are decoded when used and kept for a while already at size, so repainting with the same frame
(while dragging the art) costs nothing.

### The «Original» frames

The `original` pack (`crates/proxy-core/assets/frames/original/`) is Card Conjurer's M15 frames, with
their crowns and P/T boxes by colour, and the three styles with the same marble and parchment:

- **Classic**: the regular frame (`m15/regular/m15Frame{color}.png`).
- **Extended**: the extended one (`m15/new/extended/{color}.png`, art up to the edges) with the marble
  type bar of the classic one on top (its own is translucent black), clipped with the mask
  `m15MaskType.png`, and the floating crown (there are no side borders under the title).
- **Borderless**: Card Conjurer's generic borderless frame, flat and translucent, with the classic
  title and type bars (masks `m15MaskTitle.png` and `m15MaskType.png`), the parchment of its rules box
  (a fragment with `from`, in its same place: the gap between the box edges is the same in both frames)
  and its P/T box. The text is dark. The parchment only shows with the automatic or light box
  (`"when": {"textBox": ["auto", "light"]}`): with the dark or tinted one the frame's translucent box
  stays, with the tint on top, and the art still shows. The box edge is always the frame's.
- **Token** (own style `token`, `base: "borderless"`): the borderless one for tokens. The engine paints
  the bottom corners of the window (`artWindow` with `radius` 3, without `repaint`), not the image, so
  instead of the PNG's corner strips and bottom band it only has the bottom edge of the box. Without
  rules or flavor (`layoutRules` with `"rules": false`) it uses the `noRules` layout: no box, the type
  bar at the bottom (at 72.7 mm, like the landscape one) and the P/T box in its place, like a basic
  land but with the title on top.

The stock styles of `original` have `textBox` with `fixedByDefault`: the box measures `maxHeight` and
only fits the text, like the house borderless one, if the user turns on «Height by text». Since the box
comes painted in the PNG at a fixed height, the pack rebuilds it in three pieces with `from` and
`area`: the top one (with the type bar) and the bottom one are copied as they are, and the middle one is
stretched between them with expressions on `yType` (`"y": "yType+6.9"`, `"h": "73.1 - yType"`). The
side corners of borderless go in separate strips so they do not stretch. The `rulesBoxTint` layer and
`box-boost.svg` (which uses `{{yRules}}` and `{{rulesHeight}}`) follow the same height. To do the same
with another image frame, cut the box into those three pieces and check `artWindow.repaintAfter` (how
many layers are painted before repainting the art) so that the art does not cover the box.

The repository only has its `pack.json`, its own SVGs and `images.json` (the list of PNGs with the
SHA-256 of each and the fixed commit they come from). The app downloads them the first time they are
chosen (`design/original.rs`), checks every hash and leaves them in `app_data_dir/frames/original/`.
They are not distributed with the app. The definition on disk is always rewritten to the app's own. If
a new version asks for images that are not there yet, the pack loads without the styles that use them
(those fall back to the house ones) and the app downloads them by itself at startup.

### Slots

```json
"title": { "x": 4.55, "y": 4.3, "w": 52.55, "h": 4.75,
           "role": "title", "capHeight": 2.15, "color": "#ffffff",
           "shadow": true, "align": "start" }
```

| Field | What it is |
|-------|------------|
| `x`, `y`, `w`, `h` | The rectangle, in mm. They accept expressions (see below). |
| `role` | The font role. |
| `capHeight` | Height of a capital in mm. |
| `color` | `#rrggbb[aa]` or a variable (`{{boxInk}}`). |
| `align` | `start`, `center` or `end`. |
| `shadow` | A soft shadow behind the text. |
| `smallCaps` | Small caps (token titles). |
| `tabs`, `lineSpacing` | Footer only: tab stops in mm and line spacing. |

The title and the type line **are squeezed** horizontally down to the collection's limit (55 % to 75 %,
65 % by default) before the font shrinks.

### Variables

SVG layers have `{{variables}}` that the engine fills in before painting:

| Variable | What it is |
|----------|------------|
| `{{defs}}` | The gradients: `url(#frame)`, `#shine`, `#panel`, `#panelPt`, `#cream`, `#side`, `#veins`, `#bevel`, `#bar`. It goes inside `<defs>`. |
| `{{light}}`, `{{mid}}`, `{{dark}}`, `{{tint}}`, `{{textBox}}` | The palette colours (or the blend of both). |
| `{{boxFill}}`, `{{boxOpacity}}`, `{{boxInk}}` | The rules box and the colour of its text. |
| `{{boxBoost}}` | From 0 to 1, how much more opaque the box was asked to be (for frames with the box in the image: a black rectangle below with that opacity). |
| `{{creamInk}}`, `{{ptInk}}` | Text on cream and on the P/T box. |
| `{{yRules}}`, `{{rulesHeight}}`, `{{yType}}`, `{{yType04}}` | The geometry of the growing box. |
| `{{artExtension}}` | How many mm the art goes on below its window (fade extension of the fine tuning; 0 by default). The black under the art has to start that much lower, or it covers it. |
| `{{boxRaise}}` | How many mm taller the rules box was asked to be in the fine tuning (negative, shorter; 0 by default). |
| `{{= 56.25 - boxRaise}}` | A calculation (additions and subtractions) with the numeric variables. This is how a fixed frame moves its type bar and the top edge of its box. |

Slots can use `yRules`, `rulesHeight`, `yType` and `boxRaise` in expressions of additions and
subtractions: `"y": "yType+0.4"`, `"h": "52.5 - boxRaise"`. In the fixed house frames (extended and
classic), art, type line, emblem and rules move with `boxRaise`; in the growing box (borderless), what
is asked is added to its height. A pack that does not use `boxRaise` does not change with that setting.

The fine tuning «Height by text» (`rulesBoxDynamic`, on the card or the collection) applies to all
frames: untouched (`None`) each frame does its thing (it fits the text on the house borderless and is
fixed on the house fixed SVG frames and on `original`, through `fixedByDefault`); with `true` fixed
frames with `boxRaise` also shorten their box when the text is short (up to 10 mm, worked out by
itself), and with `false` the box always stays at `maxHeight`, with the text centred vertically. On
Balatro nothing changes.

### Layouts of a style

Inside a style, `layouts` changes parts of it for certain cards. What is not named stays as in the
style.

- **`token`**: tokens, emblems and double-faced tokens (title centred in small caps…).
- **`tall`** (optional): a taller rules box for bodies with sections (planeswalker, class, case,
  leveler, station). It can change `art`, `textBox`, `layers` and `slots`.

### Layouts of the pack

`layouts` at the root brings **complete** designs (with their `art`, `layers`, `slots` and, if needed,
`size`) valid for any style:

| Layout | What for | Size |
|--------|----------|------|
| `saga` | Chapters on the left, art on the right. | 63 × 88 |
| `class` | Art on the left, levels on the right (without it, classes use `tall`). | 63 × 88 |
| `dungeon` | Title and the room map down to the footer, no art and no type line (like the printed ones). The engine paints the map inside the `rules` slot: rooms side by side, walls in the `dark`/`mid` colours of the palette and doors with their arrow; the layer supplies the rest of the slot (its background is the floor). | 63 × 88 |
| `aftermathTop`, `aftermathBottom` | The two halves of an Aftermath (the bottom one is pasted turned right, as printed: the top of its canvas ends up on the right edge of the card). Each has its own `art` window, with the art of its face of the design; an `aftermathBottom` with the art at 0 leaves the bottom half without art. | 63 × 51, 33 × 63 |
| `fuse` | The shared strip of Fuse. | 88 × 6 |
| `flip` | The top half of a flip card (the other is the same one turned 180°). | 63 × 88 |
| `battle` | The front face of a battle, landscape. | 88 × 63 |
| `plane` | Planechase plane, landscape. | 127 × 88.9 |
| `scheme`, `vanguard` | Archenemy scheme and Vanguard. | 88.9 × 127 |
| `footer` | Only the footer, for composed cards. | 63 × 88 |

If a pack does not bring a layout the card needs, the normal style is used and the app warns. Split,
Fuse and Room cards need no layout of their own: they are two normal cards turned.

## Own styles

Besides the four stock ones, `styles` can bring styles with other ids (`tarot`, `planet`…). The app
offers them in the style selector of the card and of the collection while the pack is chosen.

```json
"tarot": {
  "name": { "es": "Tarot", "en": "Tarot" },
  "base": "classic",
  "variants": { "noScanlines": { "es": "Sin barrido", "en": "No scanlines" } },
  "layoutRules": [ { "when": { "cardType": ["land"], "basic": false }, "layout": "nonbasic" } ],
  "background": [ { "png": "tarot/background.png" } ],
  …the same as a stock style…
}
```

- **`name`**: what the selector says, per language.
- **`base`**: which stock style it inherits what the engine decides by style from (corners, landscape
  symbol…) and which one the card falls back to without the pack. Otherwise, `classic`.
- **`variants`**: options the user picks («Variant» selector). They turn on the layers with
  `when.variant` and, if the style has a layout with the same id, use it.
- **`layoutRules`**: layouts chosen by the card; the first rule that holds wins.
- **`textBox.comfortHeight`** (any style with a growing box): how far the box grows before the font
  shrinks (down to 75 %). This way long text does not eat the art. A rules size set by hand in the fine
  tuning takes precedence.
- **`background`**: layers painted **under** the art (the paper of a card whose art does not fill it).
  A layout can also bring `background`.

A card with an own style whose pack is gone comes out in its `base`, with a warning.

The other way round, a card with a stock style the pack does not bring (a pack with only own styles,
like Balatro) is painted with one of the pack's, never with the house frame: **`defaultStyle`** (at the
root of `pack.json`) if it is based on that stock style; otherwise the first by id of those based on
it; and if none, `defaultStyle`.

```json
"defaultStyle": "joker"
```

Style and variant ids are stored in decks and collections: **do not rename them** in a new version of
your pack, or the cards that use them fall back to their stock style.

### Conditions (`when`)

| Field | Holds if… |
|-------|-----------|
| `crown` | the card has a crown (legendary on borderless, or forced). |
| `pt` | it has power/toughness. |
| `ribbon` | the original name goes in the ribbon. |
| `emblem` | there is an emblem. |
| `cardType` | the card is of any of these types (in English, lowercase: `land`, `creature`, `token`…). |
| `basic`, `legendary` | it is (or not) a basic land, legendary. |
| `colors` | it has between `[min, max]` colours. |
| `symbols` | its cost has between `[min, max]` symbols. |
| `variant` | the user chose that variant. |
| `textBox` | the rules box chosen in the design is one of these: `auto`, `dark`, `light`, `tint`. |
| `rules` | the face has (or not) text in the box: rules or, if shown, flavor, in the language painted. With `layoutRules`, a card without text gets no box (the Original token). |

`layoutRules` also applies to tokens whose style has no `token` layout: they are painted with the style
as it is, and its rules are checked first.

### Layer fields

| Field | What it is |
|-------|------------|
| `svg` or `png` | The file (one of the two). |
| `area` | Where a PNG goes, in mm; without it, the whole card. |
| `when` | The condition. |
| `colors` | Colour letters of its own for `{color}`. |
| `scaling` | `smooth` (default) or `pixel`: enlarging repeats each pixel, without blurring. `scaling` at the root sets it for all. |
| `blend` | `normal`, `darken` or `multiply`. |
| `opacity` | From 0 to 1. |
| `slices` | `[top, bottom]` in mm: those pieces are painted without distortion and only the middle stretches (a growing box with corners). |
| `from` | An area in mm (`x`, `y`, `w`, `h`; same variables as `area`) measured as if the image covered the whole card: only that fragment is painted. Without `area` it goes in the same place; with it, stretched to it. |
| `mask` | A card-sized PNG of the pack: the layer only shows where the mask is opaque. With `from`, the same fragment of the mask is used. It takes no `{color}`. |
| `rulesBoxTint` | `true` with an `area`, without `png` or `svg`: the tint of the rules box is painted there when the design asks for a dark, light or tinted box (image frames bring the box painted). With it, the rules text takes a colour that reads over it. It goes in its place in the layer list. |

`from` and `mask` go neither with `slices` nor in SVG layers.

```json
{ "png": "m15/regular/m15Frame{color}.png", "mask": "m15/regular/m15MaskType.png" },
{ "png": "m15/regular/m15Frame{color}.png",
  "from": { "x": 4.72, "y": 55.2, "w": 53.66, "h": 26.2 } }
```

In image frames, a **gradient** chosen by hand paints each colour layer fading into the second from
left to right (between 35 % and 65 % of the width), and a **custom colour** tints the neutral colour
layer (`colorless`) keeping its lights and shadows. Only layers with `{color}` in the path. Two-colour
cards in automatic stay gold, like real ones.

The `area` of a PNG layer accepts the same expressions as slots (`"y": "yType+1.6"`,
`"h": "80-yType"`): this way the type bar and the rules box move with the growing box. With a fixed box
those variables do not exist and the layer is not painted. The `art` slot accepts them too, so the art
can reach the type bar.

In the path of a PNG, `{color1}` and `{color2}` are the card's first and second colour in WUBRG order
(without colour, the colorless letter; with one, both the same): the colour squares next to the title.

### More slot fields

| Field | What it is |
|-------|------------|
| `uppercase` | All text in uppercase. |
| `verticalAlign` | In a fixed box, where the text goes vertically: `start`, `center` (default) or `end`. |
| `content` | Only in the `label` slot: `rarity` (default), `supertype` or `landSubtype`. |

`align: "center"` in the `cost` slot centres the symbols.

### Texts per language

The `name` and `variants` of styles, the `text` of `labels` and `footerTemplate` are maps **language
code → text**. The codes are the app's (Scryfall's): `es`, `en`, `fr`, `de`, `it`, `pt` (Brazilian
Portuguese), `ro`, `pl`, `nl`, `ru`, `uk`, `ja`, `ko`, `zhs` (Simplified Chinese) and `zht`
(Traditional). Bring whichever you like:

- **`name`** and **`variants`** are read in the **interface** language; without it, English; without
  English, the id.
- **`labels`** and **`footerTemplate`** are painted in the card's **design** language; without it,
  English.
- A key that is no language of the app is ignored.
- `{lang}` in the footer template is the code printed cards of that language carry (`FR`, `DE`, `JP`,
  `KR`, `CS`, `CT`…; Spanish still comes out as `ES`).

### Root of the pack

```json
"symbols": { "W": "symbols/W.png", "T": "symbols/T.png" },
"labels": { "rare": { "text": { "es": "Rara", "en": "Rare" },
                      "background": "labels/rare.png", "color": "#ffffff" } },
"badges": { "background": "#3a3a3a", "border": "#000000", "text": "#ffffff",
            "loyaltyPng": "badges/loyalty.png",
            "level": { "background": "#ece4d0", "border": "#4a4032", "text": "#1d1a14" } },
"textColors": { "highlight": "#4aa0ff", "ability": "#ff9b2e" },
"substitutions": { "—": "-", "•": "·" },
"costSpacing": 0.1,
"footerTemplate": { "es": "{set} • {lang} {num} {rarity}\t{original} {brush} {artist}" }
```

Also `colors` (the `{color}` letters), `origin` (where the images come from, shown in the app),
`scaling` and `defaultStyle`.

- **`symbols`**: own symbols (code without braces → SVG or PNG of the pack) that override Scryfall's in
  the cost and the rules. Those it does not bring stay Scryfall's.
- **`labels`**: the pill of the `label` slot, by value (`common`, `uncommon`, `rare`, `mythic`,
  `legendary`, `mountain`…). `background` is a PNG of the pack or a colour.
- **`badges`**: colours of the section badges and, optionally, an image for the loyalty one. `level`
  (optional) gives other colours to the level arrows of levelers and the station thresholds only (on
  printed cards they are light even if loyalty and chapters are dark); what it does not say, as the
  others.
- **`textColors`**: in the rules, the colour of what is marked `[[like this]]` and of ability words.
  Without it, the marks are removed and everything is the normal colour.
- **`substitutions`**: characters its font lacks and what to write instead, only with this pack.
- **`costSpacing`**: gap between cost symbols, in proportion to their side (0.05 by default).
- **`footerTemplate`**: the pack's factory footer per language (without the language, the English one),
  with the keys of collections. Only when the collection sets none of its own. If the `footer` slot has
  no `tabs`, columns (separated by a tab) follow each other and, if the line does not fit, it is
  squeezed; with `tabs`, each column is squeezed up to the next stop. What comes after `{>}` on a line
  sticks to the right of the slot (and the rest reaches up to it): if both do not fit, they are
  squeezed together by the same factor (with `tabs`, the right part and the last column) and, if they
  do not fit even at half, the right part is left out. If the template has no `{universe}`, `{year}` or
  `{credit}`, they come out by themselves after `{>}` on the last line («Monster Hunter · © 2026
  Capcom»).

## Versions 1 to 3

Version 1 was the first format; 2 added own styles, variants, symbols, labels, text colours,
background layers, `pixel` scaling and blends; 3 added the fragment and the mask of PNG layers and the
condition on the rules box. Their names were Spanish. **They are still read, and paint exactly as
before**; nothing has to be converted. `version` says which names a pack uses: a version 4 pack must
use the English identifiers.

How it works (`proxy-core/src/design/pack.rs` and `pack_legacy.rs`):

- Field names and values are accepted under both names (serde aliases).
- The identifiers of a pack of version 1 to 3 (slots, font roles, layout names, label contents) are
  renamed as it is loaded. A version 4 name used in such a pack meant nothing there, and still does
  not.
- Its files are not touched. Templates are filled under both variable names, and the SVGs of an older
  pack get the gradients with their old ids.
- Style and variant ids are the pack's own and are not renamed, except the ones Tapete's own packs
  changed, below.

### Field names and values

| Versions 1–3 | Version 4 |
|--------------|-----------|
| `nombre`, `origen` | `name`, `origin` |
| `paletas`: `claro`, `medio`, `oscuro`, `tinte`, `caja`, `tinta` | `palettes`: `light`, `mid`, `dark`, `tint`, `textBox`, `ink` |
| `letras`: `familia`, `peso`, `mayuscula` | `fonts`: `family`, `weight`, `capHeight` |
| `estilos` | `styles` |
| `colores`, `escalado`, `simbolos`, `etiquetas`, `insignias` | `colors`, `scaling`, `symbols`, `labels`, `badges` |
| `coloresTexto` (`resalte`, `habilidad`) | `textColors` (`highlight`, `ability`) |
| `sustituir`, `plantillaPie`, `separacionCoste`, `estiloPorDefecto` | `substitutions`, `footerTemplate`, `costSpacing`, `defaultStyle` |
| `etiquetas.*`: `texto`, `fondo` | `labels.*`: `text`, `background` |
| `insignias`: `fondo`, `borde`, `texto`, `pngLealtad`, `nivel` | `badges`: `background`, `border`, `text`, `loyaltyPng`, `level` |
| style: `tamano`, `arte`, `caja`, `cajaPorDefecto`, `capas`, `fondo`, `huecos`, `radio` | `size`, `art`, `textBox`, `defaultBox`, `layers`, `background`, `slots`, `radius` |
| style: `coronaLegendaria`, `difuminadoArte`, `extensionDifuminado`, `ventanaArte` | `legendaryCrown`, `artFade`, `artFadeExtension`, `artWindow` |
| style: `variantes`, `layoutSi` (`si`) | `variants`, `layoutRules` (`when`) |
| `artWindow`: `radio`, `soloAbajo`, `repintar`, `repintarTras` | `radius`, `bottomOnly`, `repaint`, `repaintAfter` |
| `caja`: `fondo`, `altoMin`, `altoMax`, `barraTipo`, `padArriba`, `padAbajo`, `altoComodo`, `fijaDeSerie` | `textBox`: `bottom`, `minHeight`, `maxHeight`, `typeBar`, `padTop`, `padBottom`, `comfortHeight`, `fixedByDefault` |
| layer: `en`, `tramos`, `desde`, `mascara`, `cajaReglas`, `colores`, `si`, `escalado`, `mezcla`, `opacidad` | `area`, `slices`, `from`, `mask`, `rulesBoxTint`, `colors`, `when`, `scaling`, `blend`, `opacity` |
| `si`: `corona`, `fr`, `cinta`, `emblema`, `tipo`, `basica`, `legendaria`, `colores`, `simbolos`, `variante`, `caja`, `reglas` | `when`: `crown`, `pt`, `ribbon`, `emblem`, `cardType`, `basic`, `legendary`, `colors`, `symbols`, `variant`, `textBox`, `rules` |
| slot: `rol`, `mayuscula`, `alinear`, `sombra`, `interlinea`, `versalitas`, `mayusculas`, `alinearV`, `contenido` | `role`, `capHeight`, `align`, `shadow`, `lineSpacing`, `smallCaps`, `uppercase`, `verticalAlign`, `content` |
| `inicio`, `centro`, `fin` | `start`, `center`, `end` |
| `suave`; `oscurecer`, `multiplicar`; `tinte`, `clara` | `smooth`; `darken`, `multiply`; `tint`, `light` |

### Identifiers

| What | Versions 1–3 → version 4 |
|------|--------------------------|
| Slots and font roles | `titulo` → `title`, `coste` → `cost`, `tipo` → `type`, `emblema` → `emblem`, `reglas` → `rules`, `fr` → `pt`, `pie` → `footer`, `cinta` → `ribbon`, `etiqueta` → `label`, `simbolo` → `symbol`, `mano` → `hand`, `vida` → `life` |
| Layouts | `ficha` → `token`, `alto` → `tall`, `clase` → `class`, `mazmorra` → `dungeon`, `secuelaArriba` → `aftermathTop`, `secuelaAbajo` → `aftermathBottom`, `fusionar` → `fuse`, `pie` → `footer`, `batalla` → `battle`, `plano` → `plane`, `plan` → `scheme` (`saga`, `flip` and `vanguard` did not change) |
| `content` | `rareza` → `rarity`, `supertipo` → `supertype`, `subtipoTierra` → `landSubtype` |
| Variables | `claro` → `light`, `medio` → `mid`, `oscuro` → `dark`, `tinte` → `tint`, `caja` → `textBox`, `fondoCaja` → `boxFill`, `tintaCaja` → `boxInk`, `tintaCrema` → `creamInk`, `tintaFr` → `ptInk`, `opacidadCaja` → `boxOpacity`, `refuerzoCaja` → `boxBoost`, `subeCaja` → `boxRaise`, `extensionArte` → `artExtension`, `yReglas` → `yRules`, `altoReglas` → `rulesHeight`, `yTipo` → `yType`, `yTipo04` → `yType04` |
| Gradients | `marco` → `frame`, `brillo` → `shine`, `panelfr` → `panelPt`, `crema` → `cream`, `lateral` → `side`, `vetas` → `veins`, `bisel` → `bevel`, `barra` → `bar` (`panel` did not change) |

### Renamed style ids of Tapete's packs

| Pack | Versions 1–3 → version 4 |
|------|--------------------------|
| `balatro` | `tierra` → `land`, `planeta` → `planet`, `espectral` → `spectral`, `vale` → `voucher` |
| `original` | `ficha` → `token` |

Decks and collections keep whichever id they stored. Both ids work with both the old and the new pack,
in those two packs only: a third party's style called `tierra` is just that.

## Packs to download

Packs that do not come with the app (Balatro) live in the repository
`PoolFlamingo/proxy-builder-packs` (its old name, which GitHub redirects). The app has their list in
`src-tauri/assets/downloadable-packs.json`: a fixed commit and the SHA-256 of every file, like the
Original frames. They are downloaded from **Fonts, frames and symbols** or when picking the pack in the
frame selector (`design/downloadable_packs.rs`). The extra images (backs, tokens and ready-made lands)
stay in `app_data_dir/packs-extras/<id>/` and are added to the deck as custom cards. Downloading a new
version only fetches what changed and removes what the manifest no longer has. In development,
`PB_PACKS_LOCAL=<folder>` reads the packs from a local copy instead of downloading them.

A pack already on disk always loads, whatever the manifest says. If the pinned commit cannot be
reached (no network, or not published), the update fails at the first file without writing anything and
the old files stay in use; it is tried again at the next start.

**Publishing order**: the commit of the packs repository is pushed **before** the app release that pins
it, and that history is never rewritten, because released apps keep downloading from their own commit.

## What the engine adds by itself

- The art, the cost (Scryfall symbols), the emblem, the crown and the P/T box.
- The P/T of each tier (leveler, station, prototype) goes in a small box that is the style's own PNG
  P/T layer (the one with `when: {"pt": true}`) shrunk, with the colour and font of its `pt` slot; only
  if the style does not bring it as an image the house one is drawn. On levelers, the base P/T goes in
  the «Level up» band, as printed, and the card has no bottom box.
- The section badges (loyalty shields, chapters, levels, prototype) and the bands, in the card's
  colours.
- The face indicator of transforming cards (sun and moon) and MDFCs (triangles), with the other face's
  tab.
- The fixed words in the design language: that of leveler levels («NIVEL», «STUFE», «等级»…) and the
  Fuse reminder.
- The emoji of any text, with Noto Color Emoji (COLRv1, with its gradients).

## Checking a pack

`cargo test -p proxy-core --test dorados --test layouts` paints the sample cards with the house pack,
and `--test frame_packs` checks that older packs and renamed ids keep painting the same. To try your
own, import it in the app and look at the preview of each style: the warnings below it say what is
missing.

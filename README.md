# Tapete

[Español](README.es.md) · **English**

### A place for every player.

*Because the best part of Magic is playing together.*

**Prepare, test and play your Magic decks. Free, no account, on your computer and your phone.**

[**Download Tapete**](https://tapete.zodhub.app) · [Releases](https://github.com/PoolFlamingo/tapete/releases) · [Wiki](https://github.com/PoolFlamingo/tapete/wiki)

Tapete is a free app for *Magic: The Gathering* players. Paste your list
(Moxfield, Archidekt, Arena or MTGO) and you have the deck with its cards, stats
and price. Test it solo against a ghost opponent that counters your spells,
removes your creatures and wipes the board, or play with friends anywhere with a
code or a link, up to ten players, with no accounts and no webcam. Every game is
saved and can be replayed. And if you want to try the deck on a real table before
buying it, export a print-ready PDF.

Runs on Linux, Windows, macOS and Android, in 15 languages, with no ads. Your
decks stay on your device.

> Tapete was called *Proxy Builder* until version 3.6. Your decks, games and
> identity carry over unchanged.

![Tapete with a deck loaded](docs/screenshots/en/main-view.jpg)

<!-- Presentation video: replace this line with the link or the player. -->

---

## Play your deck

The **Play** tab lays your deck out on a virtual table to test it and play it,
alone or with friends, with the same images you would print (designed proxies
included):

- **Solo games** with the opening hand and the mulligan rule you choose
  (London, London with the first one free, friendly or free), turns, life,
  poison, commander damage and player counters.
- **Everything with the mouse or the keyboard:** drag cards between the hand,
  the battlefield and the zones; each card's menu taps, flips, adds counters,
  changes power and toughness, attaches, targets or sends it anywhere; and every
  action has a shortcut (the list is one click away).
- **The library tools you need:** draw, mill, scry, surveil, look at the top or
  bottom, search (with filters by type and colour), reveal until (cascade,
  discover…), tokens (from the deck, quick ones like Treasure or Food, any from
  Scryfall or a blank one), dice and coins.
- **The large view** of the card under the mouse, with a status panel that
  explains every counter and bonus.
- **Undo as much as you like**, and a game log written in your language.
- **Decks with more cards than you play** (design variants, alternatives to
  try other synergies): save **game lists** with the commander (the design
  variant you want) and 99 more, checked for size, duplicates and colour
  identity. The deck itself doesn't change.
- **Your playmat**: an image of yours or a card's art, per deck, with a dark
  veil and blur so the cards stand out.
- **It never loses a game:** it is saved as you play, and «Play» offers to
  continue it after closing the app.

![A game in progress](docs/screenshots/en/table.jpg)

### Sparring, dice and coins

- **Sparring:** in a solo game you can turn on a ghost opponent that answers
  your plays now and then, the way a real table would: it counters a spell,
  removes a creature that just came in, sweeps the board after an attack. You
  choose how hard it plays, and you decide whether each answer happens.
- **More ghosts:** add up to nine, each with its own life, to feel a multiplayer
  table in a solo game. They don't bring more answers; the Sparring stays the same.
- **Dice and coins** in real 3D with physics (or a lighter 3D or a flat 2D
  version, in Settings), with your colours, finish or your own image. The
  result is decided before the animation, so it is always fair.

### With other players

- **Up to 10 players** on one computer («Local game»: each takes their turn
  on the same screen) or **online**. The table can show one board, one large
  and the rest as thumbnails, two side by side, or a grid.
- **Online without accounts:** create a game and send the code or the link
  (`https://tapete.zodhub.app/join/…`, which opens the app or offers to
  download it); your friends join with their own deck, or just to watch. The
  connection goes straight between computers, and only uses a relay when there
  is no direct path. The link never carries your IP address.
- **Friends and messages (optional):** add friends with a code, a link or a QR,
  chat with them and invite them to your game with one tap. Messages are
  end-to-end encrypted: the Tapete server only passes them on and cannot read
  them. None of this is sent until you accept it in «Friends», and you can leave and
  have everything deleted from the server at any time.
- **Formats:** Commander (commander damage and tax), 60 cards, Limited or free
  play; teams with shared life or not, Two-Headed Giant, Archenemy and
  Planechase; best of 1, 3 or 5. There is no sideboard at the table: what you play is the
  list, and if the game allows it each player can switch deck or list between games
  (everyone is told).
- **Hands are private:** you always see how many cards the others hold, as
  card backs (the deck's own back, also for double-faced cards). Teammates see
  each other's hand unless you turn it off.
- **Chat, quick notices** («Wait», «I respond», «OK»…) and priority signals,
  with a speech bubble on each player's board, and table sounds.

![Four boards in a grid](docs/screenshots/en/table-grid.jpg)

![The chat and the quick notices](docs/screenshots/en/table-chat.jpg)

### After the game

- A **summary** with who won and how, each player's place, rounds and
  duration.
- A **replay** of the whole game: move to any moment, play it at the speed you
  want, and see it as any player.
- The **history** of all your games, with the deck and the game list each seat
  used, filters by result and format, and each deck's own record in its
  properties.

---

## From list to deck in a minute

1. **Paste the list** however you have it: `4 Lightning Bolt`, `1 Sol Ring (CMM) 410`…
   The Moxfield, Arena or MTGO formats work, and so does a list copied as text from
   Archidekt (with its `SIDEBOARD` or `#SIDEBOARD` header). You can also import an
   Archidekt deck by its URL, with or without the sideboard.
2. **Press «Load list».** The app looks up each card, picks the
   printing, downloads the images and, if you want, automatically adds the tokens
   the deck creates.
3. **Check the sheets.** What you see is what gets printed: the preview and the
   PDF come from the same calculation, down to the millimetre.
4. **Export the PDF.** Print at 100 %, cut and play.

![The deck's sheets, exactly as they will come out on paper](docs/screenshots/en/sheets.jpg)

---

## Your deck library

All your decks in one place, with their cover. They **save automatically** while
you work. You can duplicate them, rename them and **export them as `.tapdeck`** with
all their images inside to pass them to another computer or a friend. «Liberar
espacio» (Free up space) deletes the images that no deck uses any more.

- **Your own tags**, with a name and a colour: Commander, To print, Friday
  night… Put them on one deck or on several at once, and filter by one or by
  several (decks with any of them, or with all of them).
- **Favourites** at the top, **notes** for each deck and the **cover** you pick
  from its cards.
- **Search** by deck name, by the cards it has, by its notes or by its tags.
  **Filters** by colour identity (includes, exactly or at most), by class
  (Commander, constructed, limited), by the formats it's legal in, by the
  language of its cards, and by whether it has designed cards or custom images.
  If a deck is really in another language but its cards are linked to English
  printings, set its **language by hand** from its menu; for a custom image you
  can also say which language it is in.
- **Sort** by modified, opened or created date, name, cards, price, average cost
  or colours, and **group** by tag, colours, class or language. Grouped by tag, a
  deck with several tags shows up under each one.
- Two views: the **grid**, in three sizes, and the **list**, with the technical
  details of each deck: colours, class and bracket, cards and tokens, average
  cost, estimated price, language, custom images and dates.
- Select several decks (Ctrl + click, Shift + click, Ctrl + A) to tag them, mark
  them as favourites or delete them together.

![The library](docs/screenshots/en/library.jpg)

![The library as a list, grouped by tag](docs/screenshots/en/library-list.jpg)

---

## Deck statistics

A full panel with data and prices from Scryfall:

- **Summary**: cards, recommended lands, average cost, estimated price and the
  probability of a good opening hand.
- **Mana curve** by type, colours, colour identity and the tokens the deck uses.
- **Functions**: ramp, card draw, removal, sweepers, counterspells, tutors,
  tokens… deduced from each card's rules text, with a button to select them in the
  deck.
- **Probabilities**: draw calculator (hypergeometric), lands in the opening hand
  and the probability of reaching each land drop, going first or second.
- **Prices** in euros (Cardmarket) or dollars (TCGplayer) for the chosen printing,
  by type and from most to least expensive.
- **Commander bracket**: which one the deck is in and why, its two-card combos
  (from [Commander Spellbook](https://commanderspellbook.com)), which cards to take
  out to play in a lower one, its power out of 10 and on which turn it would win.
- **Legality** by format. The format is detected automatically or chosen by hand.

![Statistics summary](docs/screenshots/en/stats-summary.jpg)

![Probability calculator](docs/screenshots/en/stats-odds.jpg)

![Each card's functions](docs/screenshots/en/stats-roles.jpg)

![Deck prices](docs/screenshots/en/stats-prices.jpg)

---

## Look up any card

The **Search** tab finds any Magic card with no deck involved: by name in any
language, with Scryfall syntax or with filters (colours and colour identity, type,
rarity, format, mana value, set, language), sorted as you like. Open a card to read
its text, rulings, legality, price in euros and dollars and its other printings,
and add it to the open deck if you want.

---

## To your taste

The interface in **15 languages**: English, Spanish, French, German, Italian,
Brazilian Portuguese, Romanian, Polish, Dutch, Russian, Ukrainian, Japanese,
Korean and Simplified and Traditional Chinese, picked from a list with each
one's flag. The translations were written with care but without native
review: corrections are welcome as GitHub issues. Light or dark theme, more
than forty colour themes, three surface styles (flat, embossed and glass),
materials, effects and interface size.
«More themes…» installs any theme from the
[tweakcn](https://tweakcn.com/community) community by its link, with its fonts.

Closing the window leaves Tapete in the system tray, with the icon in the theme's
colour and a menu that opens it on any of its tabs; it can be turned off in
Settings.

![Settings](docs/screenshots/en/settings.jpg)

---

## All of Scryfall, by hand

**Change the printing.** Every card has all its editions one click away, in any
language, with the option to show only the high-resolution ones. You can change
a single copy or all of them at once.

![Choosing a card's printing](docs/screenshots/en/variants.jpg)

**Search and add cards** by name (with autocomplete) or with Scryfall syntax:
`t:dragon c:r r:m` finds the red mythic dragons. Double-click and it goes into
the deck.

![Searching with Scryfall syntax](docs/screenshots/en/add-card.jpg)

**Browse entire sets**, with all their cards, and load the ones you choose (or
the whole set) to replace the list or add them to the end.

![The set browser](docs/screenshots/en/browse-sets.jpg)

And also:

- **Card language.** Choose which language you want the printings in; if a card
  doesn't exist in that language, it stays in English and tells you. «Reaplicar
  idioma» (Reapply language) changes all the cards that aren't pinned at once.
- **Automatic tokens.** The tokens, emblems and copies your cards create are
  added to the end automatically. «Detect tokens» looks for the
  ones an existing deck is missing, also for linked custom cards.
- **Beyond Scryfall.** Tokens Scryfall doesn't have (such as Kelp or some Oozes)
  come from the Cockatrice token catalogue, in the list, in «Add card» and when linking. Cards written by their name in another language that
  Scryfall doesn't have printed that way are found too; in *Settings* you can
  download an index of names in every language to do it without asking online.
- **Sharp images in your language.** When Scryfall only has a blurry scan of a card,
  the sharp image of the same printing comes from Gatherer, the catalogue of
  Wizards. The decks you already had improve with one button.
- **Experimental decks**, for cards that aren't out yet: say which card an image
  is (cost, type, text, power and toughness), paste a spoiler's text or let the
  app read the photo, or make a card from scratch. It counts in the statistics,
  gets its own proxy and, if the game allows it, is played. When it comes out,
  link it to the real one.
- **Honest warnings**: card not found, low-resolution image, card Scryfall
  doesn't have scanned yet… Each slot marks it.

---

## Card editor

The **Design** tab and the «Design proxy» option in each card's
menu let you create your own version of a card, with a new frame and translated
text:

- **Text in any of the 15 languages** taken from the real card's printing in
  that language (name, type line and rules), chosen per deck; English is always
  one click away. Romanian, Polish, Dutch and Ukrainian have no printed cards:
  their rules stay in English and the type line is translated. Japanese, Korean
  and Chinese fonts are downloaded the first time you pick one of those
  languages. For cards with no printing in the chosen language there is a
  suggested translation based on official phrases.
- **Art** from Scryfall, uploaded, pasted or cropped from another card, with zoom,
  framing and rotation.
- **Frames and styles** from a frame pack, with colour, legendary crown and rules
  box automatic or manual. Besides the house pack there are the **original image
  frames** (the Card Conjurer M15s, normal and borderless), which are downloaded
  the first time they are chosen.
  The rules box can adapt its height to the text (tokens with little text look
  less cluttered) or stay fixed, on any frame.
- **Free fonts** to download from the app: classical, medieval or fantasy style
  for the title (Cinzel, Almendra, Uncial Antiqua, Grenze Gotisch…) and very
  legible ones for the rules text, plus a pixel font (Pixelify Sans). In
  addition, the collection decides how much the title and the type line are
  condensed, always and at most.
- **Downloadable frame packs.** The first one is **Balatro**: pixel-art frames
  in seven styles (Joker, Planeswalker, Spectral, Tarot, Planet, Voucher and
  Land), with their mana chips, rarity labels and coloured keywords, plus
  ready-made backs, tokens and lands to add to the deck.
- **Collections** with their set symbol and numbering, so the whole deck looks like
  it's from the same edition.
- Almost all of Magic's layouts: planeswalkers, sagas, classes, cases, levels,
  adventures, split cards, flip, double-faced, battles, meld, dungeons and large
  cards.
- **Design the whole deck** at once (a draft per card, to be reviewed afterwards)
  and **export PNG images** at 300, 600 or 900 DPI, into `es/` and `en/` folders.

Designed cards are printed to the PDF from their design, at the export resolution.

![The card editor](docs/screenshots/en/card-editor.jpg)

![The same card in English](docs/screenshots/en/editor-in-english.jpg)

---

## Retouch each card

Rotation, zoom, framing and **eleven image adjustments**: brightness, exposure,
contrast, saturation, warmth, intensity, sharpness, clarity, noise reduction,
vignette and fade. The view updates instantly and what you see is the same render
that will go into the PDF.

![Editing a card](docs/screenshots/en/edit-card.jpg)

When you're done, decide where the change goes:

- **Apply**: only to this card.
- **Apply also to its copies**: to all the ones that use the same image, with
  rotation, framing and adjustments. Perfect for the four copies of a card or for
  all the basic lands with the same art.
- **Apply to all cards**: the colour adjustments to the whole deck (rotation and
  framing stay on the card).

![The four Islands retouched at once](docs/screenshots/en/retouched-copies.jpg)

---

## Your own images

- **Upload custom cards** (alters, cards you made, scans) or **drag them** onto
  the preview: over a card they replace it, outside they are added.
- **Back to your taste**: one for the whole deck or a different one per card.

### Linking your proxies to their real card

A custom image is just an image: the app doesn't know which card it is. When you
link it to its Scryfall card, the image doesn't change, but the card starts
counting in the statistics, the prices and the legality, and the card info shows
its real name and edition.

Here, a freshly uploaded deck of Spanish proxies. Each card is named like its
file and nothing more:

![Unlinked custom proxies](docs/screenshots/en/link-before.jpg)

To recognise them, the app reads each image with **OCR**: the title, the type
line and the bottom text, where many proxies carry the original name. It searches
what it reads in the Scryfall catalogue, in any language, and proposes the card
with a confidence level: exact, probable or no proposal. The original name is
found wherever it is (next to the artist, in a corner, in the rules box), and the
set, number and language printed at the bottom are read too, so the image's
language is noted. The reading is done on your computer.

You can link in three ways:

**One card.** Right click → «Link to a card…». The
search starts with the file name and «Detect with OCR» reads
the card. Here it gets the exact edition right.

![Linking one card with OCR](docs/screenshots/en/link-one.jpg)

**The selected ones.** Select several with Ctrl or Shift and, with the right
click, «Link selected…». The dialog lets you choose between the selection and the whole deck,
and between reading only the missing ones or all of them again.

![Linking the selected cards from the menu](docs/screenshots/en/link-selection-menu.jpg)

![Only the selected ones](docs/screenshots/en/link-selection.jpg)

![Proposals for the selected ones](docs/screenshots/en/link-selection-result.jpg)

**The whole deck.** The «Link to a card» button in the
left panel reads all the deck's custom images in one go, with a progress bar and
time remaining, and you can stop halfway to review what was read. Each proposal
can be changed in its dropdown or unticked before pressing «Link».
In this deck it also recognises a proxy with invented art (Rimuru) by its
original name at the bottom: Jodah, Archmage Eternal.

![Linking the whole deck at once](docs/screenshots/en/link-whole-deck.jpg)

The result: the same images, now with their real card behind them.

![Linked proxies](docs/screenshots/en/link-after.jpg)

---

## Sheets, as on a workbench

![Each card's menu](docs/screenshots/en/card-menu.jpg)

- **Drag** cards to reorder them, or use «Move before / after / to position…». Select several with Ctrl or Shift and act
  on all of them.
- **Pin** a card to its slot so nothing moves it.
- **Mark** a card as a **design variant** (another version of a card that's
  already in, to pick one later), **optional** or **sideboard**. Marked cards are
  printed but don't count for the deck size, the copy limit or the statistics, so
  a Commander deck with variants still adds up to 100. Cards in the list's
  Sideboard section come already marked.
- **Auto sort** groups the copies, removes the gaps and respects the pinned cards.
- **Card info** shows the name and edition of each slot; **Ver reversos** (Show
  backs) shows the other side of the sheet.
- **Undo and redo** with Ctrl+Z and Ctrl+Shift+Z (the last hundred changes).
- **Zoom** with Ctrl + wheel, and the sheets that are out of view don't use up
  memory: decks of hundreds of cards move smoothly.

![Name and edition of each card](docs/screenshots/en/card-info.jpg)

---

## A PDF made for home printing

![A sheet from the exported PDF, with cut guides](docs/screenshots/en/pdf-result.jpg)

- **Quality** at 300, 600 or 900 DPI, in JPEG (with adjustable quality) or PNG.
- **Paper**: A3, A4, A5, Letter, Legal, Tabloid and photo paper (4×6″, 5×7″,
  8×10″, 8×12″), portrait or landscape.
- **Standard Magic card size** (63 × 88 mm) or poker size (63.5 × 88.9 mm), with
  minimal margin and spacing between cards.
- **Bleed** so there is no white edge when cutting, repeating the border or
  mirrored, also on the backs.
- **Cut guides** with the colour, thickness and length you want.
- **Darken edges**: light borders from old scans (by contrast, solid black or
  threshold), without touching white-border cards or full-art cards.
- **Double-sided**: one side or duplex (backs always come out upright,
  mirrored left to right, never rotated).
  - The duplex **calibration sheet** and **«Align rows»** correct
    your printer's offset row by row, measuring with a ruler.
- **Split the PDF** every N sheets.
  - If the file is going to be huge, the app warns you first and suggests lowering
    the quality.
- **Presets**: save all your print settings under a name («Brother HL-L2350») and
  use them in any deck.
- Exporting shows a progress bar and can be cancelled at any moment.
- The **⋮** next to «Export PDF» copies the deck list for Moxfield, Arena, MTGO
  or as plain text, downloads it for MTGO, or saves the deck with its images
  (`.tapdeck`).

![Exporting](docs/screenshots/en/exporting.jpg)

### The Tapete stamp

Everything Tapete prints or exports carries the stamp «Tapete · Not for sale», in
the card's language, centred below the artist and copyright credits (on a plain
background, in white or black for contrast; on a busy one, over a dark translucent
pill). In the PDF it is vector text on top of the image, and each sheet has one
line in its margin. It also appears in the sheet preview, when you save a card as
an image and in the exported PNGs of your designs. It can't be turned off, and it
is never drawn on the game table or in the editor.

In the export panel («Tapete seal») you choose how it looks: its size (80–150 %), a
normal or thin weight, the dark pill always, and where it goes: automatic (as
above) or fixed on an edge, at the top or bottom, or vertical along either side. It
never moves towards the middle of the card. The choice is saved with the deck and
its presets.

### Double-faced cards and large cards

Double-faced cards are printed with their real back, duplex or, if your printer
is single-sided, as **interleaved pairs**: both faces in consecutive slots, ready
to go in the same sleeve. Large cards (planes, schemes, Vanguard) go on their own
sheets at the end, at their size.

![Interleaved double-faced pairs and cut guides](docs/screenshots/en/dfc-pairs-and-guides.jpg)

---

## Under the hood

- **Native application** built with Tauri and Rust: everything heavy (searches,
  downloads, images, PDF, statistics) runs in Rust and uses all the cores.
- **Local and private.** Your decks and images stay on your computer. It
  connects to Scryfall for cards, images and prices (what has already been
  downloaded is cached), and to the other players only when you play online.
- **Exact to the millimetre.** The preview and the PDF use the same geometry, so
  what you see on screen is what comes out of the printer.

---

## Download

The installers for each version are on the *Releases* page of the repository.
They are not signed: Windows (SmartScreen) may show the blue «Windows protected your
PC» screen (More info → Run anyway) and macOS (Gatekeeper) will ask you to open the app with
right click → Open the first time. On Windows, a fresh install updates itself to
the latest version the first time it is opened.

If Windows 11 says that it has blocked Tapete and gives you **no button to open it**, that is
**Smart App Control**, not SmartScreen. It stops unsigned programs that Microsoft does not know yet,
also when they are already installed; it does not mean a virus was found. Windows has no exception
for a single program: the only way to open Tapete there is to turn it off in *Windows Security → App &
browser control → Smart App Control*. That removes this protection for every program, so weigh it up; Windows'
antivirus keeps working. With Windows up to date it can be turned on again, but then it will block Tapete again.
If you would rather leave it on, Tapete is also available for Android and Linux.

From then on the app updates itself: when it opens (and every few hours) it
checks for a new version, downloads it quietly and offers to restart. It can be
turned off, or checked by hand, in Settings → Updates. Each update is signed and
the app verifies it before installing; on Linux, the `.deb` and `.rpm` ask for
your password to install it. Versions before 2.4.0 don't have this yet: install
2.4.0 by hand once.

The data lives in the app's data folder (`com.estigio.proxybuilder`): the library
(`library.db`), the deck images (`blobs/`) and the log (`logs/tapete.log`).
The thumbnail cache can be cleared from the app without losing anything.

### Android

The same app, with its layout adapted to the finger: one screen at a time on a
phone (tabs at the bottom, sheets and full-screen dialogs), the usual panels on
a tablet. Touch gestures replace the right click and the mouse-over: long press
for the menus, a tap to read a card, two fingers to zoom. The card editor is
reduced on a phone (texts, illustration, frame and colours) and complete on a
tablet. The game table plays one board at a time, in landscape.

| Deck | Card editor | Library | Settings |
|---|---|---|---|
| ![The sheets on a phone](docs/screenshots/en/mobile/sheets.jpg) | ![The editor on a phone](docs/screenshots/en/mobile/design.jpg) | ![The library on a phone](docs/screenshots/en/mobile/library.jpg) | ![Settings on a phone](docs/screenshots/en/mobile/settings.jpg) |

![The game table on a phone, in landscape](docs/screenshots/en/mobile/table.jpg)

Phones and tablets with Android 8 or later and a 64-bit ARM processor (nearly
every device of the last years). There is no Play Store version: you install the
APK from the *Releases* page.

1. Download `Tapete_<version>_android-arm64.apk` from the latest release,
   straight from the device's browser or from a computer (then copy it over).
2. Android only installs apps from «unknown sources» if you allow it. The first
   time, it asks to allow it for the app you opened the file with (the browser or
   the file manager): allow it **only for that app** (Settings → Apps → Special
   access → Install unknown apps), and turn it off again afterwards if you like.
3. Open the downloaded file and tap *Install*.

The app then updates itself from inside: it checks like the desktop one (Settings
→ Updates), downloads the new APK, verifies its signature and opens Android's
installer, which asks you to confirm. The first time, Android also asks to allow
Tapete itself to install apps (it opens that setting for you). If anything
fails there, *Download from GitHub* opens the Releases page. Every APK is signed
with the same key, so updates install over the previous version and keep your
library; an APK signed with another key (for example a test build) can't be
installed over it, and uninstalling first would delete the library, so export
your decks (`.tapdeck`) before trying one.

---

## Support Tapete

Tapete is free and has no ads, and it will stay that way. If you find it useful, there are
[several ways to help it keep going](https://tapete.zodhub.app/support): saying what goes wrong,
correcting a translation, showing it to your group or making a donation.

Donations are only for keeping the server running and improving the app. They don't unlock anything:
everyone gets the same app.

To know how many people use it, the app tells its server when it opens, with a random code that is neither your
name nor your computer's: the system, the version, the kind of installer, the language and whether you use Friends;
the server adds the country. You can turn it off in Settings > About, and then it is deleted from the server.

---

## For developers

Tauri 2 + Rust + React/TypeScript.

### Requirements

- Node 22 and pnpm 12 or later.
- Stable Rust (1.92 or later).
- On Linux, the Tauri libraries:
  `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`

### Run

```bash
pnpm install
pnpm tauri dev
```

The first Rust build takes several minutes.

### Check

```bash
pnpm check            # TypeScript, tests, Biome, texts and Knip
pnpm check:clippy     # Rust warnings (blocking)
pnpm test:rust        # Rust tests
```

### Installers

`pnpm tauri build` produces the installers for the platform it runs on. The
workflow `.github/workflows/release.yml` produces the ones for Linux, Windows and
macOS (Intel and Apple Silicon) in a release draft. To ship a version:
`pnpm release patch` (or `minor`, `major`, `X.Y.Z`; with `--dry` it only checks).
It bumps the version in four places, commits and pushes it, waits for the CI,
starts the workflow by hand (Actions tab → release) and, when it finishes, asks
whether to publish the draft. Publishing creates the tag. It needs `gh` with an
active session.

The installers are signed for the in-app updater (not for SmartScreen or
Gatekeeper) with the key in the `TAURI_SIGNING_PRIVATE_KEY` repository secret;
its public half is in `tauri.conf.json`. The draft gets a `latest.json` with an
entry per installer, and the installed apps see it once the draft is published.
If the private key is lost, the installed versions won't accept any new update.

The release also includes the Android APK (arm64 only, the `android` job of the
same workflow, named `Tapete_<version>_android-arm64.apk`). It is signed
twice: with the Android key (repository secrets `ANDROID_KEY_ALIAS`,
`ANDROID_KEY_PASSWORD` and `ANDROID_KEY_BASE64`, the `.jks` in base64; locally,
`src-tauri/gen/android/keystore.properties`, which is git-ignored) and, for the
in-app updater, with the same `TAURI_SIGNING_PRIVATE_KEY` (its `.sig` goes next
to it). The job doesn't touch `latest.json`, because the desktop jobs rewrite it
in parallel: `pnpm release` adds the `android-aarch64` entry (APK URL and the
contents of the `.sig`) at the end. If the Android key is lost, nobody can update
the installed app without uninstalling it, which deletes their library.

---

## License

Tapete's source code is free software under the
[GNU General Public License v3.0 or later](LICENSE): you can use, study, share and
modify it, and if you distribute a modified version you must publish its source
under the same licence.

The licence covers Tapete's own code and assets. Third-party resources keep their
own licences (see Credits), and Magic: The Gathering names, card text, images and
frames belong to Wizards of the Coast and are not covered by it.

## Credits

The card data and images come from [Scryfall](https://scryfall.com).
The editor's original frames come from
[Card Conjurer](https://github.com/Investigamer/cardconjurer): the app downloads
them when they are used and does not distribute them.
The Balatro pack's original templates and sample cards are by **u/Poke_Hybrids**
([original post](https://www.reddit.com/r/mtg/comments/1fglapq/balatrothemed_mtg_proxy_deck/)):
PoolFlamingo integrated them into Tapete but is not their original creator, and
express permission to redistribute them within Tapete is pending confirmation.
The pack's font is m6x11plus by Daniel Linssen. Balatro is a game by LocalThunk. Token data not in Scryfall comes from
[Cockatrice](https://github.com/Cockatrice/Magic-Token), names in other
languages from [MTGJSON](https://mtgjson.com) and
[magicthegathering.io](https://magicthegathering.io), the extra colour
themes from [tweakcn](https://tweakcn.com), the emoji and flags from
[Noto Color Emoji](https://github.com/googlefonts/noto-emoji) (OFL 1.1 and
Apache 2.0; flags in the public domain) and the Japanese, Korean and Chinese
fonts from Noto Sans CJK on [Google Fonts](https://fonts.google.com) (OFL 1.1), and the card and
dice sounds of the game table from [Casino Audio](https://kenney.nl/assets/casino-audio) by
[Kenney](https://kenney.nl) (CC0).
The logo and app icon (the «card-play» icon) and the game icons of the interface come from
[game-icons.net](https://game-icons.net) (CC BY 3.0).
Tapete is a free, unofficial fan project. It is not affiliated with, endorsed or sponsored by Wizards of the
Coast. Magic: The Gathering is a trademark of Wizards of the Coast LLC. Card data and images come from
Scryfall.

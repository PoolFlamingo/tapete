# Code signing policy

> **Status:** not in force yet. Tapete has applied to the SignPath Foundation. Until the application is accepted, the
> Windows installers are not signed.

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

## What is signed

Only the Windows files built from this repository by its GitHub Actions workflow (`.github/workflows/release.yml`): the
Tapete program, its uninstaller and its installers. They are published on the
[Releases](https://github.com/PoolFlamingo/tapete/releases) page.

## Roles

- Committers and reviewers: [PoolFlamingo](https://github.com/PoolFlamingo)
- Approvers: [PoolFlamingo](https://github.com/PoolFlamingo)

Changes proposed by anybody else are reviewed before they are merged. Every release is approved by hand before it is signed.

## Privacy

Tapete has no accounts, ads or analytics. Decks and images stay on the device. This is what it connects to:

| When | With | What for |
|---|---|---|
| By itself | GitHub | Looking for new versions. It can be turned off in Settings → Updates |
| By itself, while it is used | Scryfall | Card data, images, prices and lists of cards |
| By itself, for Commander decks | The Tapete server; Commander Spellbook if it does not answer | Combos: only card identifiers are sent. It can be turned off |
| Only after agreeing | The Tapete server | Friends and end-to-end encrypted messages |
| Only when playing online or sending a deck | The other players, directly or through a relay (Tapete's or n0's) | The game or the deck, encrypted between the devices |
| Only when that function is used | Archidekt, Cockatrice's token catalogue, MTGJSON, magicthegathering.io, Iconify, tweakcn, Google Fonts, GitHub, the ocrs models | Importing a deck, tokens, names in other languages, icons, themes, fonts, frames, reading cards from an image |

As with any connection, those services see the IP address. What the Tapete server keeps is in its
[privacy policy](https://tapete.zodhub.app/privacy). The policies of the main third parties:
[Scryfall](https://scryfall.com/docs/privacy) ·
[GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

## Uninstalling

Windows Settings → Apps → Tapete → Uninstall. It has a box to delete the decks and settings too.

## Reporting a problem

If a signed file looks wrong, open an [issue](https://github.com/PoolFlamingo/tapete/issues) or write to
support@signpath.io.

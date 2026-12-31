import { markForTranslation } from "@/components/language-provider";
import type { View } from "@/stores/ui-store";
import type { BaseStep } from "./logic";

/**
 * A tutorial step: the zone that is highlighted (the element with that `data-tutorial`) and what is
 * told about it. Without `anchor`, or if the zone is not on screen (Design without a chosen card, or
 * a zone that on mobile is on another tab), the card comes out in the center. With `tactil` (see
 * `BaseStep`) the step says the same without right click, keys or mouse hover when touching with a
 * finger.
 */
export type Step = BaseStep;

export const STEPS: Record<View, Step[]> = {
	deck: [
		{
			title: markForTranslation("The deck screen"),
			text: markForTranslation(
				"Here you prepare a deck: paste its list, adjust the cards and, when you want it on paper, get a print-ready PDF. This tour shows what each area does; you can replay it any time with the help button at the top.",
			),
		},
		{
			anchor: "deck-name",
			title: markForTranslation("The deck's name"),
			text: markForTranslation(
				"Click to change it. The deck saves itself while you work: on the right you'll see when it's saved.",
			),
		},
		{
			anchor: "list-box",
			title: markForTranslation("The card list"),
			text: markForTranslation(
				"Paste the list here, from Moxfield, Arena, MTGO or as plain text (“4 Lightning Bolt”, with its set and number if you like). “Load list” looks the cards up on Scryfall and replaces the deck; “Add” puts them at the end. At the top, “Sets” lets you pick cards from a whole set and “Example” puts in a list to try.",
			),
		},
		{
			anchor: "list-options",
			title: markForTranslation("Import and options"),
			text: markForTranslation(
				"Add tokens automatically or detect them later, import a deck from an Archidekt URL, upload your own card images or a back, and choose the card language, which printing is used and the preview quality.",
			),
		},
		{
			anchor: "preview-bar",
			title: markForTranslation("The preview toolbar"),
			text: markForTranslation(
				"Add cards or pages, sort the deck automatically, hide double-faced cards, see the backs or each card's info, open the stats (curve, mana, draw odds, prices and legality) and change the zoom (Ctrl + wheel works too).",
			),
			touch: {
				text: markForTranslation(
					"Add cards or pages, sort the deck automatically, hide double-faced cards, see the backs or each card's info, open the stats (curve, mana, draw odds, prices and legality) and change the zoom.",
				),
			},
		},
		{
			anchor: "preview-sheets",
			title: markForTranslation("The sheets"),
			text: markForTranslation(
				"This is how the paper will come out. Drag cards to reorder them or drop images from your computer on them. Right-click a card to change its variant, edit it, link it, design it, mark it as optional or sideboard, pin it… Ctrl or Shift selects several; Ctrl+Z undoes.",
			),
			touch: {
				text: markForTranslation(
					"This is how the paper will come out. Drag cards to reorder them. Press and hold a card to see everything you can do with it: change its variant, edit it, link it, design it, mark it as optional or sideboard, pin it…",
				),
			},
		},
		{
			anchor: "export-button",
			title: markForTranslation("Export"),
			text: markForTranslation(
				"“Export PDF” creates the file to print. The three dots copy the list for Moxfield, Arena or MTGO, save it as .txt or save the deck with its images (.tapdeck) to take it to another computer.",
			),
		},
		{
			anchor: "export-settings",
			title: markForTranslation("How the paper comes out"),
			text: markForTranslation(
				"Paper and orientation, card size (63 × 88, 63.5 × 88.9 or 65 × 90 mm, which fills a sleeve exactly), spacing and bleed, cut guides, double-sided printing, darkened edges, row alignment for duplex and print presets. Everything is saved with the deck and undone with Ctrl+Z.",
			),
			touch: {
				text: markForTranslation(
					"Paper and orientation, card size (63 × 88, 63.5 × 88.9 or 65 × 90 mm, which fills a sleeve exactly), spacing and bleed, cut guides, double-sided printing, darkened edges, row alignment for duplex and print presets. Everything is saved with the deck.",
				),
			},
		},
		{
			anchor: "settings",
			title: markForTranslation("Settings"),
			text: markForTranslation(
				"The app's language, the theme and look, card names in other languages and updates.",
			),
		},
		{
			anchor: "help",
			title: markForTranslation("To go over it again"),
			text: markForTranslation(
				"This button opens the tutorial of the screen you're on again. Design and Library have their own.",
			),
		},
	],
	design: [
		{
			title: markForTranslation("Design: the card editor"),
			text: markForTranslation(
				"Here you make your own proxies: the app draws each card with its frame, its texts and your art, in the language you choose, and the PDF prints it at its size.",
			),
		},
		{
			anchor: "design-list",
			title: markForTranslation("The deck's cards"),
			text: markForTranslation(
				"Pick the card you want to design; each one says whether it has no design, is a draft or is ready. Search by name at the top, and Alt+← and Alt+→ take you to the previous or the next one.",
			),
			touch: {
				text: markForTranslation(
					"Pick the card you want to design; each one says whether it has no design, is a draft or is ready. Search by name at the top.",
				),
			},
		},
		{
			anchor: "design-bar",
			title: markForTranslation("Deck tools"),
			text: markForTranslation(
				"“Renumber” numbers the cards in deck order, “Design the deck” does them all at once, “Export images” saves them as PNG, “Collections” defines a shared style (frame, footer, settings) and “Fonts, frames and symbols” adds fonts, frame packs and symbols.",
			),
			touch: {
				text: markForTranslation(
					"All of this is in the “⋯” menu of the top bar: “Renumber” numbers the cards in deck order, “Design the deck” makes them all at once, “Export images” saves them as PNG, “Collections” defines a shared style (frame, footer, settings) and “Fonts, frames and symbols” adds fonts, frame packs and symbols.",
				),
			},
		},
		{
			anchor: "design-view",
			title: markForTranslation("The preview"),
			text: markForTranslation(
				"The card as it will be printed. Choose the design language, switch between parts or faces (split cards, Aftermath cards and double-faced cards have two, each with its own art) and turn on the safe area. Drag the art to move it and use the wheel to zoom it.",
			),
			touch: {
				text: markForTranslation(
					"The card as it will be printed. Choose the design language, switch between parts or faces (split cards, Aftermath cards and double-faced cards have two, each with its own art) and turn on the safe area. Drag the art to move it.",
				),
			},
		},
		{
			anchor: "design-issues",
			title: markForTranslation("Warnings"),
			text: markForTranslation(
				"What's worth checking: texts that don't fit, missing symbols, cards with no official text in that language… Click to see them; some are fixed with one button.",
			),
		},
		{
			anchor: "design-form",
			title: markForTranslation("What you can change"),
			text: markForTranslation(
				"Card: style and collection. Texts: name, type, rules and flavor in each language. Art: upload, paste, get from Scryfall or crop each part's art and frame it. Frame: pack, color and rules box. Footer: number, set and artist. Fine tuning: height and size of each text, radii and more.",
			),
		},
		{
			anchor: "design-footer",
			title: markForTranslation("Save"),
			text: markForTranslation(
				"Mark the card as ready to print, create a variant with another design, save, or save and go to the next one. Changes don't reach the deck until you save.",
			),
		},
	],
	search: [
		{
			title: markForTranslation("Search cards"),
			text: markForTranslation(
				"Look up any Magic card without touching your deck: its text, legality, price and printings.",
			),
		},
		{
			anchor: "search-field",
			title: markForTranslation("What to search for"),
			text: markForTranslation(
				"Type a name, in any language, or use Scryfall syntax (t:dragon c:r).",
			),
		},
		{
			anchor: "identify-photo",
			title: markForTranslation("Identify from a photo"),
			text: markForTranslation(
				"Have the card in front of you? Drop or choose a photo of it and the card and its printing are recognised.",
			),
			touch: {
				text: markForTranslation(
					"Have the card in front of you? Point the camera at it and it's recognised automatically, printing included; you can scan several in a row.",
				),
			},
		},
		{
			anchor: "search-filters",
			title: markForTranslation("Filters"),
			text: markForTranslation(
				"Narrow down by colours, type, rarity, format, cost, set or language. The results update by themselves.",
			),
		},
		{
			anchor: "search-results",
			title: markForTranslation("The results"),
			text: markForTranslation(
				"Open a card to see its details and other printings, and add it to the open deck if you like.",
			),
		},
	],
	library: [
		{
			title: markForTranslation("Welcome to Tapete"),
			text: markForTranslation(
				"A place for every player: play your decks alone or with friends at a table, keep them all in your library and print them whenever you want. This tour shows what each area does; you can replay it any time with the help button at the top.",
			),
		},
		{
			anchor: "tabs",
			title: markForTranslation("Five screens"),
			text: markForTranslation(
				"Play: the table, to play a deck alone or with other people. Library: all your saved decks. Deck: the list, the sheets and the export. Design: the card editor, to make your own proxies. Search: look up any card.",
			),
		},
		{
			title: markForTranslation("The library"),
			text: markForTranslation(
				"All your decks, which save themselves while you work. Click one to open it.",
			),
		},
		{
			anchor: "library-bar",
			title: markForTranslation("Search and sort"),
			text: markForTranslation(
				"Search by name, card or note (Ctrl+F); filter by colors, format, language, favourites or designed cards; sort, group and switch between grid and list.",
			),
			touch: {
				text: markForTranslation(
					"Search by name, card or note; filter by colors, format, language, favourites or designed cards; sort, group and switch between grid and list.",
				),
			},
		},
		{
			anchor: "library-actions",
			title: markForTranslation("New, import and space"),
			text: markForTranslation(
				"Create an empty deck, import a .tapdeck (a deck with its images) or free the space of images no deck uses any more.",
			),
		},
		{
			anchor: "library-sidebar",
			title: markForTranslation("Tags and favourites"),
			text: markForTranslation(
				"Organize your decks with your own tags (format, language, status…) and favourites. Ctrl + click picks several tags at once.",
			),
			touch: {
				text: markForTranslation(
					"Organize your decks with your own tags (format, language, status…) and favourites.",
				),
			},
		},
		{
			anchor: "library-decks",
			title: markForTranslation("Your decks"),
			text: markForTranslation(
				"Each deck shows its colors, cards, price and languages. Right-click or use the three dots to open, rename, duplicate, tag, set the language, see properties (notes and cover), export a .tapdeck or delete. Ctrl or Shift selects several to act on all of them.",
			),
			touch: {
				text: markForTranslation(
					"Each deck shows its colours, cards, price and languages. Press and hold one to select it and tap others to add them; in its three dots: open, rename, duplicate, tags, language, properties (notes and cover), export .tapdeck or delete.",
				),
			},
		},
	],
	table: [
		{
			title: markForTranslation("The game table"),
			text: markForTranslation(
				"Play with your decks like at a real table: no programmed rules, just the cards, life, counters and dice. You decide what happens.",
			),
		},
		{
			anchor: "table-entry",
			title: markForTranslation("Choose deck and format"),
			text: markForTranslation(
				"Choose a deck from the library, the format, life and the helpers (draw and untap at the start of the turn). Each deck can have its own playmat. If you left a game unfinished, resume it here.",
			),
		},
		{
			anchor: "table-solo",
			title: markForTranslation("Solo"),
			text: markForTranslation(
				"Prepares the images (the first time takes a while with designed cards) and deals the opening hand. In «Opponents» you choose the ghosts you play against: they can be only life counters or fight, with creatures that block you and attack you.",
			),
		},
		{
			anchor: "table-net",
			title: markForTranslation("Play online"),
			text: markForTranslation(
				"Create a game and give the code to your friends, or paste theirs to play or watch. Everyone's custom cards and playmats arrive on their own.",
			),
		},
		{
			anchor: "table-bar",
			title: markForTranslation("The table bar"),
			text: markForTranslation(
				"The turn and its clock, pause, undo and redo, dice and coins, tokens, the log and the chat. The rest (graveyards, notes, the playmat, settings, shortcuts, full screen…) is in the three dots, and so are restarting, ending and leaving the game, which always ask first.",
			),
			touch: {
				text: markForTranslation(
					"The turn and its clock, pause, undo and redo, dice and coins, tokens, the log and the chat. The rest (graveyards, notes, the playmat, settings…) is in the three dots, and so are restarting, ending and leaving the game, which always ask first.",
				),
			},
		},
		{
			anchor: "table-battlefield",
			title: markForTranslation("The battlefield"),
			text: markForTranslation(
				"Drag cards wherever you want; double-click taps them. Right-click a card for everything you can do with it; on the empty battlefield, untap all, arrange or create tokens. Drag on empty space to select several.",
			),
			touch: {
				text: markForTranslation(
					"Drag cards wherever you like. Press and hold a card to see everything you can do with it; on the empty battlefield, untap everything, tidy up or create tokens.",
				),
			},
		},
		{
			anchor: "table-hand",
			title: markForTranslation("The hand"),
			text: markForTranslation(
				"Drag a card onto the battlefield to play it, or to another zone. Hover over any card to see it large.",
			),
			touch: {
				text: markForTranslation(
					"Drag a card onto the battlefield to play it, or to another zone. Tap a card to see it large.",
				),
			},
		},
		{
			anchor: "table-library",
			title: markForTranslation("The library"),
			text: markForTranslation(
				"One click draws a card. Right-click: mill, scry, surveil, search, reveal and cast, shuffle… With the mouse over it, 1 to 9 draws that many cards.",
			),
			touch: {
				text: markForTranslation(
					"A tap draws a card. Press and hold the library for mill, scry, surveil, search, reveal and cast, shuffle…",
				),
			},
		},
		{
			anchor: "table-life",
			title: markForTranslation("Your life"),
			text: markForTranslation(
				"− and + (or the wheel) change your life; consecutive clicks add up. Right-click: damage, poison, commander damage, counters and designations.",
			),
			touch: {
				text: markForTranslation(
					"− and + change the life total; quick taps add up. Press and hold the life total for damage, poison, commander damage, counters and designations.",
				),
			},
		},
		{
			anchor: "table-board",
			title: markForTranslation("Shortcuts"),
			text: markForTranslation(
				"Almost everything has its key (T taps, G to graveyard, H to hand…). Press ? to see the list. Ctrl+Z undoes, unlimited in solo.",
			),
			touch: {
				title: markForTranslation("The menus"),
				text: markForTranslation(
					"Press and hold a card, a zone or the empty battlefield to open its menu: everything that has a key on a keyboard is there. Undo and redo are in the bar at the top.",
				),
			},
		},
	],
};

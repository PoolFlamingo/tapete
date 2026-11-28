import { markForTranslation } from "@/components/language-provider";
import type { View } from "@/stores/ui-store";
import type { BaseStep } from "./logic";

/**
 * A tutorial step: the zone that is highlighted (the element with that `data-tutorial`) and what is
 * told about it. Without `ancla`, or if the zone is not on screen (Design without a chosen card, or
 * a zone that on mobile is on another tab), the card comes out in the center. With `tactil` (see
 * `BaseStep`) the step says the same without right click, keys or mouse hover when touching with a
 * finger.
 */
export type Step = BaseStep;

export const STEPS: Record<View, Step[]> = {
	deck: [
		{
			titulo: markForTranslation("Welcome to Tapete"),
			texto: markForTranslation(
				"Build a Magic deck with images from Scryfall or your own, design your own proxies and get them as a print-ready PDF. This tour shows what each area does; you can replay it any time with the help button at the top.",
			),
		},
		{
			ancla: "pestanas",
			titulo: markForTranslation("Five screens"),
			texto: markForTranslation(
				"Deck: the list, the sheets and the export. Design: the card editor, to make your own proxies. Library: all your saved decks. Search: look up any card. Play: the table, to play a deck alone or with other people.",
			),
		},
		{
			ancla: "nombre-deck",
			titulo: markForTranslation("The deck's name"),
			texto: markForTranslation(
				"Click to change it. The deck saves itself while you work: on the right you'll see when it's saved.",
			),
		},
		{
			ancla: "lista-cuadro",
			titulo: markForTranslation("The card list"),
			texto: markForTranslation(
				"Paste the list here, from Moxfield, Arena, MTGO or as plain text (“4 Lightning Bolt”, with its set and number if you like). “Load list” looks the cards up on Scryfall and replaces the deck; “Add” puts them at the end. At the top, “Sets” lets you pick cards from a whole set and “Example” puts in a list to try.",
			),
		},
		{
			ancla: "lista-opciones",
			titulo: markForTranslation("Import and options"),
			texto: markForTranslation(
				"Add tokens automatically or detect them later, import a deck from an Archidekt URL, upload your own card images or a back, and choose the card language, which printing is used and the preview quality.",
			),
		},
		{
			ancla: "vista-barra",
			titulo: markForTranslation("The preview toolbar"),
			texto: markForTranslation(
				"Add cards or pages, sort the deck automatically, hide double-faced cards, see the backs or each card's info, open the stats (curve, mana, draw odds, prices and legality) and change the zoom (Ctrl + wheel works too).",
			),
			tactil: {
				texto: markForTranslation(
					"Add cards or pages, sort the deck automatically, hide double-faced cards, see the backs or each card's info, open the stats (curve, mana, draw odds, prices and legality) and change the zoom.",
				),
			},
		},
		{
			ancla: "vista-hojas",
			titulo: markForTranslation("The sheets"),
			texto: markForTranslation(
				"This is how the paper will come out. Drag cards to reorder them or drop images from your computer on them. Right-click a card to change its variant, edit it, link it, design it, mark it as optional or sideboard, pin it… Ctrl or Shift selects several; Ctrl+Z undoes.",
			),
			tactil: {
				texto: markForTranslation(
					"This is how the paper will come out. Drag cards to reorder them. Press and hold a card to see everything you can do with it: change its variant, edit it, link it, design it, mark it as optional or sideboard, pin it…",
				),
			},
		},
		{
			ancla: "exportar-boton",
			titulo: markForTranslation("Export"),
			texto: markForTranslation(
				"“Export PDF” creates the file to print. The three dots copy the list for Moxfield, Arena or MTGO, save it as .txt or save the deck with its images (.pbdeck) to take it to another computer.",
			),
		},
		{
			ancla: "exportar-ajustes",
			titulo: markForTranslation("How the paper comes out"),
			texto: markForTranslation(
				"Paper and orientation, card size (63 × 88, 63.5 × 88.9 or 65 × 90 mm, which fills a sleeve exactly), spacing and bleed, cut guides, double-sided printing, darkened edges, row alignment for duplex and print presets. Everything is saved with the deck and undone with Ctrl+Z.",
			),
			tactil: {
				texto: markForTranslation(
					"Paper and orientation, card size (63 × 88, 63.5 × 88.9 or 65 × 90 mm, which fills a sleeve exactly), spacing and bleed, cut guides, double-sided printing, darkened edges, row alignment for duplex and print presets. Everything is saved with the deck.",
				),
			},
		},
		{
			ancla: "ajustes",
			titulo: markForTranslation("Settings"),
			texto: markForTranslation(
				"The app's language, the theme and look, card names in other languages and updates.",
			),
		},
		{
			ancla: "ayuda",
			titulo: markForTranslation("To go over it again"),
			texto: markForTranslation(
				"This button opens the tutorial of the screen you're on again. Design and Library have their own.",
			),
		},
	],
	disenar: [
		{
			titulo: markForTranslation("Design: the card editor"),
			texto: markForTranslation(
				"Here you make your own proxies: the app draws each card with its frame, its texts and your art, in the language you choose, and the PDF prints it at its size.",
			),
		},
		{
			ancla: "disenar-lista",
			titulo: markForTranslation("The deck's cards"),
			texto: markForTranslation(
				"Pick the card you want to design; each one says whether it has no design, is a draft or is ready. Search by name at the top, and Alt+← and Alt+→ take you to the previous or the next one.",
			),
			tactil: {
				texto: markForTranslation(
					"Pick the card you want to design; each one says whether it has no design, is a draft or is ready. Search by name at the top.",
				),
			},
		},
		{
			ancla: "disenar-barra",
			titulo: markForTranslation("Deck tools"),
			texto: markForTranslation(
				"“Renumber” numbers the cards in deck order, “Design the deck” does them all at once, “Export images” saves them as PNG, “Collections” defines a shared style (frame, footer, settings) and “Fonts, frames and symbols” adds fonts, frame packs and symbols.",
			),
			tactil: {
				texto: markForTranslation(
					"All of this is in the “⋯” menu of the top bar: “Renumerar” numbers the cards in deck order, “Diseñar el deck” makes them all at once, “Exportar imágenes” saves them as PNG, “Colecciones” defines a shared style (frame, footer, settings) and “Letras, marcos y símbolos” adds fonts, frame packs and symbols.",
				),
			},
		},
		{
			ancla: "disenar-vista",
			titulo: markForTranslation("The preview"),
			texto: markForTranslation(
				"The card as it will be printed. Choose the design language, switch between parts or faces (split cards, Aftermath cards and double-faced cards have two, each with its own art) and turn on the safe area. Drag the art to move it and use the wheel to zoom it.",
			),
			tactil: {
				texto: markForTranslation(
					"The card as it will be printed. Choose the design language, switch between parts or faces (split cards, Aftermath cards and double-faced cards have two, each with its own art) and turn on the safe area. Drag the art to move it.",
				),
			},
		},
		{
			ancla: "disenar-incidencias",
			titulo: markForTranslation("Warnings"),
			texto: markForTranslation(
				"What's worth checking: texts that don't fit, missing symbols, cards with no official text in that language… Click to see them; some are fixed with one button.",
			),
		},
		{
			ancla: "disenar-formulario",
			titulo: markForTranslation("What you can change"),
			texto: markForTranslation(
				"Card: style and collection. Texts: name, type, rules and flavor in each language. Art: upload, paste, get from Scryfall or crop each part's art and frame it. Frame: pack, color and rules box. Footer: number, set and artist. Fine tuning: height and size of each text, radii and more.",
			),
		},
		{
			ancla: "disenar-pie",
			titulo: markForTranslation("Save"),
			texto: markForTranslation(
				"Mark the card as ready to print, create a variant with another design, save, or save and go to the next one. Changes don't reach the deck until you save.",
			),
		},
	],
	buscar: [
		{
			titulo: markForTranslation("Search cards"),
			texto: markForTranslation(
				"Look up any Magic card without touching your deck: its text, legality, price and printings.",
			),
		},
		{
			ancla: "buscar-campo",
			titulo: markForTranslation("What to search for"),
			texto: markForTranslation(
				"Type a name, in any language, or use Scryfall syntax (t:dragon c:r).",
			),
		},
		{
			ancla: "identificar-foto",
			titulo: markForTranslation("Identify from a photo"),
			texto: markForTranslation(
				"Have the card in front of you? Drop or choose a photo of it and the card and its printing are recognised.",
			),
			tactil: {
				texto: markForTranslation(
					"Have the card in front of you? Point the camera at it and it's recognised automatically, printing included; you can scan several in a row.",
				),
			},
		},
		{
			ancla: "buscar-filtros",
			titulo: markForTranslation("Filters"),
			texto: markForTranslation(
				"Narrow down by colours, type, rarity, format, cost, set or language. The results update by themselves.",
			),
		},
		{
			ancla: "buscar-resultados",
			titulo: markForTranslation("The results"),
			texto: markForTranslation(
				"Open a card to see its details and other printings, and add it to the open deck if you like.",
			),
		},
	],
	biblioteca: [
		{
			titulo: markForTranslation("The library"),
			texto: markForTranslation(
				"All your decks, which save themselves while you work. Click one to open it.",
			),
		},
		{
			ancla: "biblioteca-barra",
			titulo: markForTranslation("Search and sort"),
			texto: markForTranslation(
				"Search by name, card or note (Ctrl+F); filter by colors, format, language, favourites or designed cards; sort, group and switch between grid and list.",
			),
			tactil: {
				texto: markForTranslation(
					"Search by name, card or note; filter by colors, format, language, favourites or designed cards; sort, group and switch between grid and list.",
				),
			},
		},
		{
			ancla: "biblioteca-acciones",
			titulo: markForTranslation("New, import and space"),
			texto: markForTranslation(
				"Create an empty deck, import a .pbdeck (a deck with its images) or free the space of images no deck uses any more.",
			),
		},
		{
			ancla: "biblioteca-lateral",
			titulo: markForTranslation("Tags and favourites"),
			texto: markForTranslation(
				"Organize your decks with your own tags (format, language, status…) and favourites. Ctrl + click picks several tags at once.",
			),
			tactil: {
				texto: markForTranslation(
					"Organize your decks with your own tags (format, language, status…) and favourites.",
				),
			},
		},
		{
			ancla: "biblioteca-decks",
			titulo: markForTranslation("Your decks"),
			texto: markForTranslation(
				"Each deck shows its colors, cards, price and languages. Right-click or use the three dots to open, rename, duplicate, tag, set the language, see properties (notes and cover), export a .pbdeck or delete. Ctrl or Shift selects several to act on all of them.",
			),
			tactil: {
				texto: markForTranslation(
					"Each deck shows its colours, cards, price and languages. Press and hold one to select it and tap others to add them; in its three dots: open, rename, duplicate, tags, language, properties (notes and cover), export .pbdeck or delete.",
				),
			},
		},
	],
	mesa: [
		{
			titulo: markForTranslation("The game table"),
			texto: markForTranslation(
				"Play with your decks like at a real table: no programmed rules, just the cards, life, counters and dice. You decide what happens.",
			),
		},
		{
			ancla: "mesa-entrada",
			titulo: markForTranslation("Choose deck and format"),
			texto: markForTranslation(
				"Choose a deck from the library, the format, life and the helpers (draw and untap at the start of the turn). Each deck can have its own playmat. If you left a game unfinished, resume it here.",
			),
		},
		{
			ancla: "mesa-solitario",
			titulo: markForTranslation("Solo"),
			texto: markForTranslation(
				"Prepares the images (the first time takes a while with designed cards) and deals the opening hand.",
			),
		},
		{
			ancla: "mesa-red",
			titulo: markForTranslation("Play online"),
			texto: markForTranslation(
				"Create a game and give the code to your friends, or paste theirs to play or watch. Everyone's custom cards and playmats arrive on their own.",
			),
		},
		{
			ancla: "mesa-barra",
			titulo: markForTranslation("The table bar"),
			texto: markForTranslation(
				"The turn and its clock, pause, undo and redo, dice and coins, tokens, the log, the playmat, shortcuts, and ending or restarting the game.",
			),
			tactil: {
				texto: markForTranslation(
					"The turn and its clock, pause, undo and redo, dice and coins, tokens, the log, the playmat, and ending or restarting the game.",
				),
			},
		},
		{
			ancla: "mesa-campo",
			titulo: markForTranslation("The battlefield"),
			texto: markForTranslation(
				"Drag cards wherever you want; double-click taps them. Right-click a card for everything you can do with it; on the empty battlefield, untap all, arrange or create tokens. Drag on empty space to select several.",
			),
			tactil: {
				texto: markForTranslation(
					"Drag cards wherever you like. Press and hold a card to see everything you can do with it; on the empty battlefield, untap everything, tidy up or create tokens.",
				),
			},
		},
		{
			ancla: "mesa-mano",
			titulo: markForTranslation("The hand"),
			texto: markForTranslation(
				"Drag a card onto the battlefield to play it, or to another zone. Hover over any card to see it large.",
			),
			tactil: {
				texto: markForTranslation(
					"Drag a card onto the battlefield to play it, or to another zone. Tap a card to see it large.",
				),
			},
		},
		{
			ancla: "mesa-biblioteca",
			titulo: markForTranslation("The library"),
			texto: markForTranslation(
				"One click draws a card. Right-click: mill, scry, surveil, search, reveal and cast, shuffle… With the mouse over it, 1 to 9 draws that many cards.",
			),
			tactil: {
				texto: markForTranslation(
					"A tap draws a card. Press and hold the library for mill, scry, surveil, search, reveal and cast, shuffle…",
				),
			},
		},
		{
			ancla: "mesa-vida",
			titulo: markForTranslation("Your life"),
			texto: markForTranslation(
				"− and + (or the wheel) change your life; consecutive clicks add up. Right-click: damage, poison, commander damage, counters and designations.",
			),
			tactil: {
				texto: markForTranslation(
					"− and + change the life total; quick taps add up. Press and hold the life total for damage, poison, commander damage, counters and designations.",
				),
			},
		},
		{
			ancla: "mesa-tablero",
			titulo: markForTranslation("Shortcuts"),
			texto: markForTranslation(
				"Almost everything has its key (T taps, G to graveyard, H to hand…). Press ? to see the list. Ctrl+Z undoes, unlimited in solo.",
			),
			tactil: {
				titulo: markForTranslation("The menus"),
				texto: markForTranslation(
					"Press and hold a card, a zone or the empty battlefield to open its menu: everything that has a key on a keyboard is there. Undo and redo are in the bar at the top.",
				),
			},
		},
	],
};

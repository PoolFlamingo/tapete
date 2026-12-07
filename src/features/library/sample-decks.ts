import { markForTranslation } from "@/components/language-provider";
import {
	LIST_BAT_NIGHT,
	LIST_CAT_KING,
	LIST_DRAGON_DRAW,
	LIST_DRAKE_SPELLS,
	LIST_GOBLIN_HORDE,
	LIST_RABBIT_GIFTS,
	LIST_RACCOON_BARD,
	LIST_SQUIRREL_ARMY,
	LIST_SQUIRREL_DRAW,
	LIST_TIEFLING_EXILE,
} from "./sample-lists";

/** A Commander deck that comes with the app so that anyone can play against the ghost right away. */
export type SampleDeck = {
	id: string;
	/** The commander, as Scryfall names it (a proper name: it is not translated). */
	commander: string;
	/** Colour identity, in WUBRG letters. */
	colors: string[];
	/** The deck's name in the library; `t()` translates it. */
	title: string;
	/** One line of how it plays; `t()` translates it. */
	blurb: string;
	/** The list as text, as pasted in “Deck”. */
	list: string;
};

export const SAMPLE_DECKS: SampleDeck[] = [
	{
		id: "bat-night",
		commander: "Aclazotz, Deepest Betrayal",
		colors: ["B"],
		title: markForTranslation("Night bat"),
		blurb: markForTranslation(
			"A flying bat with lifelink: every attack makes the table discard and fills your side with bats.",
		),
		list: LIST_BAT_NIGHT,
	},
	{
		id: "goblin-horde",
		commander: "Krenko, Mob Boss",
		colors: ["R"],
		title: markForTranslation("Goblin horde"),
		blurb: markForTranslation(
			"Every turn the goblins double: a swarm that grows faster than anyone can sweep.",
		),
		list: LIST_GOBLIN_HORDE,
	},
	{
		id: "cat-king",
		commander: "Brimaz, King of Oreskos",
		colors: ["W"],
		title: markForTranslation("Cat king"),
		blurb: markForTranslation(
			"A cat that makes a cat each time it attacks or blocks: white weenie with a crown.",
		),
		list: LIST_CAT_KING,
	},
	{
		id: "squirrel-draw",
		commander: "Toski, Bearer of Secrets",
		colors: ["G"],
		title: markForTranslation("Reckless squirrel"),
		blurb: markForTranslation(
			"It cannot be killed and must attack: every hit from your creatures draws you a card.",
		),
		list: LIST_SQUIRREL_DRAW,
	},
	{
		id: "drake-spells",
		commander: "Talrand, Sky Summoner",
		colors: ["U"],
		title: markForTranslation("Storm of drakes"),
		blurb: markForTranslation(
			"Cast instants and sorceries and a flying drake appears with each one.",
		),
		list: LIST_DRAKE_SPELLS,
	},
	{
		id: "rabbit-gifts",
		commander: "Kwain, Itinerant Meddler",
		colors: ["W", "U"],
		title: markForTranslation("The generous rabbit"),
		blurb: markForTranslation(
			"The rabbit who gives cards to the whole table: everyone draws and gains life, you use it best.",
		),
		list: LIST_RABBIT_GIFTS,
	},
	{
		id: "squirrel-army",
		commander: "Chatterfang, Squirrel General",
		colors: ["B", "G"],
		title: markForTranslation("Squirrel army"),
		blurb: markForTranslation(
			"Every token you make comes with squirrels, and the squirrels can be thrown as weapons.",
		),
		list: LIST_SQUIRREL_ARMY,
	},
	{
		id: "raccoon-bard",
		commander: "Bello, Bard of the Brambles",
		colors: ["R", "G"],
		title: markForTranslation("The raccoon bard"),
		blurb: markForTranslation(
			"Your big artifacts and enchantments wake up as 4/4s on your turn and draw cards as they hit.",
		),
		list: LIST_RACCOON_BARD,
	},
	{
		id: "dragon-draw",
		commander: "Niv-Mizzet, Parun",
		colors: ["U", "R"],
		title: markForTranslation("Thinking dragon"),
		blurb: markForTranslation(
			"Every card drawn is a bolt: spells for everyone, and a dragon that turns them into damage.",
		),
		list: LIST_DRAGON_DRAW,
	},
	{
		id: "tiefling-exile",
		commander: "Prosper, Tome-Bound",
		colors: ["B", "R"],
		title: markForTranslation("Pact of the tiefling"),
		blurb: markForTranslation(
			"Each turn it exiles a card from your library that you can play, and pays you in treasure.",
		),
		list: LIST_TIEFLING_EXILE,
	},
];

/**
 * A deck's name as shown. A new deck is born with “Untitled deck” in the interface language
 * of that moment; if the language is changed later (the app starts in English the first
 * time), it would still say “Untitled deck”. While it is not renamed, it is shown in the
 * current language. It is screen-only: what is saved does not change.
 */

/** The factory deck name in the 15 languages (a test checks it against the dictionaries). */
export const UNTITLED_NAMES: ReadonlySet<string> = new Set([
	"Deck sin título",
	"Untitled deck",
	"Deck sans titre",
	"Unbenanntes Deck",
	"Mazzo senza titolo",
	"Deck sem título",
	"Pachet fără titlu",
	"Talia bez nazwy",
	"Deck zonder titel",
	"Колода без названия",
	"Колода без назви",
	"無題のデッキ",
	"제목 없는 덱",
	"未命名套牌",
]);

/** `name`, or `untitled` (the current one) if it is the factory one in any language. */
export function visibleName(name: string, untitled: string): string {
	return UNTITLED_NAMES.has(name.trim()) ? untitled : name;
}

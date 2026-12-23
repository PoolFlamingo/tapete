/**
 * The written list with a card's name changed: its section (commander, companion…) is known by that
 * name, so a card that is renamed takes its line along. Only whole names; the quantity stays.
 */
export function renameInList(text: string, from: string, to: string): string {
	const wanted = from.trim().toLowerCase();
	if (!wanted || !to.trim()) return text;
	return text
		.split("\n")
		.map((line) => {
			const m = /^(\s*(?:\d+\s*x?\s+)?)(.*?)(\s*)$/i.exec(line);
			return m && m[2]?.toLowerCase() === wanted ? `${m[1]}${to.trim()}${m[3]}` : line;
		})
		.join("\n");
}

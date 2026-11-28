/** The colors understood when searching ("green beast", "3/3 beast roja"). */
const COLORS: Record<string, string> = {
	white: "w",
	blanca: "w",
	blanco: "w",
	blue: "u",
	azul: "u",
	black: "b",
	negra: "b",
	negro: "b",
	red: "r",
	roja: "r",
	rojo: "r",
	green: "g",
	verde: "g",
	colorless: "c",
	incolora: "c",
	incoloro: "c",
};

/**
 * The Scryfall query for what is typed when searching for a token. A token's
 * name carries neither its color nor its power ("Beast", not "Green Beast"), so
 * those words are turned into filters: "green beast" → `beast c:g`, "3/3 beast"
 * → `beast pow=3 tou=3`. If what is typed is already Scryfall syntax
 * (`t:goblin`, quotes, operators), it is left as is.
 */
export function tokenQuery(text: string): string {
	const clean = text.trim().replace(/\s+/g, " ");
	if (/[:"()<>=!]|\b(or|and)\b/i.test(clean)) return clean;
	const name: string[] = [];
	let colors = "";
	const filters: string[] = [];
	for (const word of clean.split(" ")) {
		const color = COLORS[word.toLowerCase()];
		const pt = /^(\d+|\*)\/(\d+|\*)$/.exec(word);
		if (color) colors += color;
		else if (pt) {
			if (pt[1] !== "*") filters.push(`pow=${pt[1]}`);
			if (pt[2] !== "*") filters.push(`tou=${pt[2]}`);
		} else name.push(word);
	}
	// Only color or only power: without a name there is nothing to search by name.
	return [...name, ...(colors ? [`c:${colors}`] : []), ...filters].join(" ");
}

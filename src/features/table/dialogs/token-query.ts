/** Los colores que se entienden al buscar («green beast», «3/3 beast roja»). */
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
 * La consulta de Scryfall para lo que se escribe al buscar una ficha. El
 * nombre de una ficha no lleva su color ni su fuerza («Beast», no «Green
 * Beast»), así que esas palabras se convierten en filtros: «green beast» →
 * `beast c:g`, «3/3 beast» → `beast pow=3 tou=3`. Si lo escrito ya es sintaxis
 * de Scryfall (`t:goblin`, comillas, operadores), se deja tal cual.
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
	// Solo color o solo fuerza: sin nombre no hay qué buscar por nombre.
	return [...name, ...(colors ? [`c:${colors}`] : []), ...filters].join(" ");
}

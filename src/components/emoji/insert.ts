/**
 * **Meter un texto donde está el cursor** de un campo: sustituye lo
 * seleccionado (o nada, si el cursor está suelto) y dice dónde queda el
 * cursor después. Si no cabe en `maximo` (contado como `maxLength`, en
 * unidades UTF-16), no cambia nada: un emoji cortado por la mitad sería basura.
 */
export function insertAtCursor(
	text: string,
	start: number | null,
	end: number | null,
	replacement: string,
	maximum = Number.POSITIVE_INFINITY,
): { texto: string; cursor: number } | null {
	// Sin selección conocida (el campo nunca tuvo el foco), al final.
	const a = Math.min(Math.max(start ?? text.length, 0), text.length);
	const b = Math.min(Math.max(end ?? a, a), text.length);
	const result = text.slice(0, a) + replacement + text.slice(b);
	if (result.length > maximum) return null;
	return { texto: result, cursor: a + replacement.length };
}

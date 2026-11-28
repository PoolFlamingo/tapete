/**
 * **Inserting text where a field's cursor is**: it replaces the selection (or nothing, if
 * the cursor is collapsed) and says where the cursor ends up. If it does not fit in
 * `maximo` (counted like `maxLength`, in UTF-16 units), nothing changes: an emoji cut in
 * half would be garbage.
 */
export function insertAtCursor(
	text: string,
	start: number | null,
	end: number | null,
	replacement: string,
	maximum = Number.POSITIVE_INFINITY,
): { texto: string; cursor: number } | null {
	// Without a known selection (the field never had focus), at the end.
	const a = Math.min(Math.max(start ?? text.length, 0), text.length);
	const b = Math.min(Math.max(end ?? a, a), text.length);
	const result = text.slice(0, a) + replacement + text.slice(b);
	if (result.length > maximum) return null;
	return { texto: result, cursor: a + replacement.length };
}

/**
 * **Cuándo se vio a un amigo**, en palabras del idioma («hace 5 minutos»), con
 * `Intl.RelativeTimeFormat`. El servidor da la fecha (ISO); `null` si no se sabe o
 * si la fecha no se entiende.
 */
export function seenAgo(iso: string | null, locale: string, now = Date.now()): string | null {
	if (!iso) return null;
	const when = Date.parse(iso);
	if (Number.isNaN(when)) return null;
	const seconds = Math.max(0, Math.round((now - when) / 1000));
	const rtf = new Intl.RelativeTimeFormat(locale, { numeric: "auto" });
	if (seconds < 60) return rtf.format(0, "second");
	const min = Math.round(seconds / 60);
	if (min < 60) return rtf.format(-min, "minute");
	const hours = Math.round(min / 60);
	if (hours < 24) return rtf.format(-hours, "hour");
	const days = Math.round(hours / 24);
	if (days < 30) return rtf.format(-days, "day");
	const months = Math.round(days / 30);
	if (months < 12) return rtf.format(-months, "month");
	return rtf.format(-Math.round(days / 365), "year");
}

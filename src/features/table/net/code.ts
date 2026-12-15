/**
 * **The pasted game code.** An invitation arrives as a bare code or as a whole link
 * (`tapete://unirse/<código>`, `proxybuilder://unirse/<código>` or the web one,
 * `https://tapete.zodhub.app/join/<código>`); the "Join with a code" field
 * accepts both. Rust still validates the code: this only removes the excess so that the
 * field does not reject it.
 */

/** The beginning of an invitation link: either of the two schemes or the web. */
const LINK_PREFIX =
	/^(?:(?:proxybuilder|tapete):\/\/unirse\/|https?:\/\/(?:www\.)?tapete\.zodhub\.app\/join\/)/i;

/** The direct game code as pasted: without spaces or the beginning of the link. */
export function cleanDirectCode(text: string): string {
	const without = text
		.replace(/\s+/g, "")
		.replace(LINK_PREFIX, "")
		.replace(/[/?#].*$/, "");
	// The prefix goes in uppercase; the rest is base64 and case-sensitive: not to be touched.
	return without.replace(/^(tp1|pb1)-/i, (prefix) => prefix.toUpperCase());
}

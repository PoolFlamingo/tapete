import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Emoji, emojiUrl, Flag, flagOf, notoName } from "@/components/emoji";
import { LANGUAGES } from "@/lib/languages";

describe("Noto emoji", () => {
	it("a flag yields its image", () => {
		expect(flagOf("es")).toBe("🇪🇸");
		expect(notoName("🇪🇸")).toBe("emoji_u1f1ea_1f1f8");
		expect(emojiUrl("🇪🇸")).toMatch(/emoji_u1f1ea_1f1f8\.(svg|png)/);
	});

	it("the flags of all 15 languages are there", () => {
		for (const i of LANGUAGES) expect(emojiUrl(flagOf(i.country)), i.code).toBeDefined();
	});

	it("the variation selector does not count", () => {
		expect(notoName("✏️")).toBe("emoji_u270f");
	});

	it("an emoji without an image stays as a character", () => {
		expect(emojiUrl("🦄")).toBeUndefined();
		expect(renderToStaticMarkup(<Emoji>🦄</Emoji>)).toBe("<span>🦄</span>");
		expect(renderToStaticMarkup(<Flag country="JP" alt="日本語" />)).toMatch(
			/<img[^>]*alt="日本語"/,
		);
	});
});

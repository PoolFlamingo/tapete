import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { Emoji, emojiUrl, Flag, flagOf, notoName } from "@/components/emoji";
import { LANGUAGES } from "@/lib/languages";

describe("emoji de Noto", () => {
	it("una bandera da su imagen", () => {
		expect(flagOf("es")).toBe("🇪🇸");
		expect(notoName("🇪🇸")).toBe("emoji_u1f1ea_1f1f8");
		expect(emojiUrl("🇪🇸")).toMatch(/emoji_u1f1ea_1f1f8\.(svg|png)/);
	});

	it("están las banderas de los 15 idiomas", () => {
		for (const i of LANGUAGES) expect(emojiUrl(flagOf(i.pais)), i.codigo).toBeDefined();
	});

	it("el selector de variante no cuenta", () => {
		expect(notoName("✏️")).toBe("emoji_u270f");
	});

	it("un emoji sin imagen se queda como carácter", () => {
		expect(emojiUrl("🦄")).toBeUndefined();
		expect(renderToStaticMarkup(<Emoji>🦄</Emoji>)).toBe("<span>🦄</span>");
		expect(renderToStaticMarkup(<Flag pais="JP" alt="日本語" />)).toMatch(/<img[^>]*alt="日本語"/);
	});
});

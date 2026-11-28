import { useEffect, useState } from "react";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DesignLang } from "@/bindings/DesignLang";
import type { LayoutSummary } from "@/bindings/LayoutSummary";
import { call } from "@/lib/ipc";

/**
 * How the chosen face is laid out (layout and text split into abilities, chapters, levels…). Rust
 * computes it; here it is only requested with some delay.
 */
export function useSummary(
	design: CardDesign | null,
	face: number,
	lang: DesignLang,
): LayoutSummary | null {
	const [summary, setSummary] = useState<LayoutSummary | null>(null);
	useEffect(() => {
		if (!design) {
			setSummary(null);
			return;
		}
		const id = setTimeout(() => {
			call("design_structure", { design, face: face, lang })
				.then(setSummary)
				.catch(() => setSummary(null));
		}, 200);
		return () => clearTimeout(id);
	}, [design, face, lang]);
	return summary;
}

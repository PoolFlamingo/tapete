import { useEffect, useState } from "react";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DesignLang } from "@/bindings/DesignLang";
import type { LayoutSummary } from "@/bindings/LayoutSummary";
import { call } from "@/lib/ipc";

/**
 * Cómo se maqueta la cara elegida (layout y texto partido en habilidades,
 * capítulos, niveles…). Lo calcula Rust; aquí solo se pide con algo de espera.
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

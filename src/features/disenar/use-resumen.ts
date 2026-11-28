import { useEffect, useState } from "react";
import type { CardDesign } from "@/bindings/CardDesign";
import type { DesignLang } from "@/bindings/DesignLang";
import type { LayoutSummary } from "@/bindings/LayoutSummary";
import { call } from "@/lib/ipc";

/**
 * Cómo se maqueta la cara elegida (layout y texto partido en habilidades,
 * capítulos, niveles…). Lo calcula Rust; aquí solo se pide con algo de espera.
 */
export function useResumen(
	design: CardDesign | null,
	cara: number,
	lang: DesignLang,
): LayoutSummary | null {
	const [resumen, setResumen] = useState<LayoutSummary | null>(null);
	useEffect(() => {
		if (!design) {
			setResumen(null);
			return;
		}
		const id = setTimeout(() => {
			call("design_structure", { design, face: cara, lang })
				.then(setResumen)
				.catch(() => setResumen(null));
		}, 200);
		return () => clearTimeout(id);
	}, [design, cara, lang]);
	return resumen;
}

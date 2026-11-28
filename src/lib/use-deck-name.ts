import { useCallback } from "react";
import { useLang } from "@/components/language-provider";
import { visibleName } from "./deck-name";

/** El nombre de un deck tal como se enseña (el de fábrica, en el idioma de ahora). */
export function useDeckName(): (name: string) => string {
	const { t } = useLang();
	const untitled = t("Deck sin título");
	return useCallback((name: string) => visibleName(name, untitled), [untitled]);
}

import { useCallback } from "react";
import { useLang } from "@/components/language-provider";
import { visibleName } from "./deck-name";

/** El nombre de un deck tal como se enseña (el de fábrica, en el idioma de ahora). */
export function useDeckName(): (name: string) => string {
	const { t } = useLang();
	const untitled = t("Untitled deck");
	return useCallback((name: string) => visibleName(name, untitled), [untitled]);
}

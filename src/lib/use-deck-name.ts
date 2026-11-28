import { useCallback } from "react";
import { useLang } from "@/components/language-provider";
import { visibleName } from "./deck-name";

/** A deck's name as shown (the factory one, in the current language). */
export function useDeckName(): (name: string) => string {
	const { t } = useLang();
	const untitled = t("Untitled deck");
	return useCallback((name: string) => visibleName(name, untitled), [untitled]);
}

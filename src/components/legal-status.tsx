import { useLang } from "@/components/language-provider";
import { cn } from "@/lib/utils";

/** A card's state in a format, as Scryfall says it (`legal`, `restricted`, `banned`, `not_legal`). */
export function LegalStatus({ state }: { state: string }) {
	const { t } = useLang();
	const [text, className] =
		state === "legal"
			? [t("Legal"), "text-green-700 dark:text-green-400"]
			: state === "restricted"
				? [t("Restricted"), "text-amber-700 dark:text-amber-400"]
				: state === "banned"
					? [t("Banned"), "text-destructive"]
					: [t("Not legal"), "text-muted-foreground"];
	return <span className={cn("shrink-0 text-[10px] font-medium", className)}>{text}</span>;
}

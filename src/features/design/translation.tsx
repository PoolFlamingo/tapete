import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { CardDesign } from "@/bindings/CardDesign";
import type { Suggestion } from "@/bindings/Suggestion";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { byLanguage, lacksTextIn, textsFor, withLanguage } from "@/lib/by-language";
import { call } from "@/lib/ipc";
import { languageInfo } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { useDeck } from "@/stores/deck-store";

/**
 * **Suggested translation** (experimental) for cards with no printing in the design language, or
 * with an untranslated type line: identical sentences from other cards, with their official text.
 * What is not found comes out in English and flagged. It is never applied on its own. Only in
 * languages with printed cards (in Romanian, Polish, Dutch and Ukrainian there is nowhere to look).
 */
export function SuggestedTranslation({
	design,
	cara: face,
	cambiar: change,
}: {
	design: CardDesign;
	cara: number;
	cambiar: (f: (d: CardDesign) => CardDesign) => void;
}) {
	const { t, mensaje: message } = useLang();
	const lang = useDeck((st) => st.deck?.settings.designLang ?? "es");
	const [s, setS] = useState<Suggestion | null>(null);
	const [searching, setSearching] = useState(false);
	const key = `${design.card.scryfallId || design.card.externa?.id}:${face}:${lang}`;
	const currentKey = useRef(key);
	// When the card or face changes, the previous suggestion is no longer valid.
	useEffect(() => {
		currentKey.current = key;
		setS(null);
	}, [key]);
	const data = design.card.faces[face];
	if (!data) return null;
	if (lang === "en" || !languageInfo(lang).impresas) return null;
	const typeValue = byLanguage(data.typeLine, lang);
	const typeMissing = typeValue === data.typeLine.en && data.typeLine.en !== "";
	if (!lacksTextIn(design.card, lang) && !typeMissing) return null;
	const name = languageInfo(lang).nativo;

	const search = async () => {
		setSearching(true);
		const requested = key;
		try {
			const r = await call("design_suggest_translation", { design, face: face, lang });
			// An answer for another card or another face is not valid.
			if (currentKey.current === requested) setS(r);
		} catch (e) {
			toast.error(message(e));
		} finally {
			setSearching(false);
		}
	};
	const applyTypeLine = (typeValue: string) =>
		change((d) => ({
			...d,
			card: {
				...d.card,
				faces: d.card.faces.map((f, i) =>
					i === face ? { ...f, typeLine: withLanguage(f.typeLine, lang, typeValue) } : f,
				),
			},
		}));
	const applyRules = (rules: string) =>
		change((d) => ({
			...d,
			faces: d.faces.map((f, i) =>
				i === face
					? {
							...f,
							texts: withLanguage(f.texts, lang, {
								...textsFor(f.texts, lang),
								rulesOverride: rules,
							}),
						}
					: f,
			),
		}));

	return (
		<div className="flex flex-col gap-2 rounded-lg border border-dashed p-2.5">
			<div className="flex items-center gap-2">
				<span className="flex-1 text-[11px] font-semibold text-muted-foreground">
					{t("Suggested translation (experimental)")}
				</span>
				<Button size="xs" variant="outline" onClick={search} disabled={searching}>
					{searching ? (
						<Icon icon="lucide:loader-2" className="animate-spin" />
					) : (
						<Icon icon="lucide:languages" />
					)}
					{t("Look up official phrases")}
				</Button>
			</div>
			{!s && (
				<p className="text-[11px] text-muted-foreground">
					{t(
						"Searches Scryfall for the same sentences on other cards that are printed in {idioma} and suggests their official text. It takes a while: one search per sentence.",
						{ idioma: name },
					)}
				</p>
			)}
			{s && (
				<>
					{s.tipo && s.tipo !== typeValue && (
						<div className="flex items-center gap-2 text-xs">
							<span className="min-w-0 flex-1">
								<span className="text-muted-foreground">{t("Type")}: </span>
								{s.tipo}
							</span>
							<Button size="xs" variant="ghost" onClick={() => s.tipo && applyTypeLine(s.tipo)}>
								{t("Use")}
							</Button>
						</div>
					)}
					{s.total > 0 && (
						<>
							<p className="text-[11px] text-muted-foreground">
								{t("{n} of {total} phrases found; the highlighted ones stay in English.", {
									n: s.traducidas,
									total: s.total,
								})}
							</p>
							<ul className="flex flex-col gap-1">
								{s.frases.map((f, i) => (
									<li
										key={i}
										className={cn(
											"rounded px-1.5 py-0.5 text-[11px]",
											f.traducida
												? "bg-emerald-500/10"
												: "bg-amber-500/15 text-amber-800 dark:text-amber-300",
										)}
									>
										{f.traducida ?? f.en}
									</li>
								))}
							</ul>
							<Button
								size="xs"
								variant="outline"
								className="self-end"
								onClick={() => applyRules(s.reglas)}
							>
								{t("Use as rules in {idioma}", { idioma: name })}
							</Button>
						</>
					)}
				</>
			)}
		</div>
	);
}

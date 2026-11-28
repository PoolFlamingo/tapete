import { SelectField, type SelectOption } from "@/components/fields";
import { useLang } from "@/components/language-provider";
import { Checkbox } from "@/components/ui/checkbox";
import { SCRYFALL_LANGUAGES } from "@/lib/languages";

/** Idiomas para filtrar búsquedas (`any` = cualquiera). */
export function useFilterLanguages(): SelectOption<string>[] {
	const { t } = useLang();
	return [
		{ valor: "any", etiqueta: t("Cualquier idioma") },
		...SCRYFALL_LANGUAGES.map((i) => ({ valor: i.codigo, etiqueta: i.nativo })),
	];
}

export function SearchFilters({
	lang,
	onLang,
	altaRes: highRes,
	onAltaRes: onHighRes,
}: {
	lang: string;
	onLang: (v: string) => void;
	altaRes: boolean;
	onAltaRes: (v: boolean) => void;
}) {
	const { t } = useLang();
	const languages = useFilterLanguages();
	return (
		<div className="flex flex-wrap items-center gap-2.5">
			<SelectField
				valor={lang}
				opciones={languages}
				onChange={onLang}
				ancho="w-40"
				ariaLabel={t("Idioma")}
			/>
			<label className="flex items-center gap-2 text-xs">
				<Checkbox checked={highRes} onCheckedChange={(v) => onHighRes(v === true)} />
				{t("Solo alta resolución")}
			</label>
		</div>
	);
}

/** `any` → `null` (lo que espera Rust). */
export function languageForRust(lang: string): string | null {
	return lang === "any" ? null : lang;
}

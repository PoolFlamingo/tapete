import { Flag } from "@/components/emoji";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { LANGUAGES, type Lang, type Language } from "@/lib/languages";
import { cn } from "@/lib/utils";

/**
 * Un desplegable de idiomas con su bandera y su nombre propio. Lo usan el
 * idioma de la interfaz (Ajustes) y el de las cartas diseñadas.
 */
export function LanguagePicker({
	valor: value,
	onCambio: onValueChange,
	idiomas: languages = LANGUAGES,
	ancho: width = "w-44",
	ariaLabel,
	soloBandera: flagOnly = false,
}: {
	valor: Lang;
	onCambio: (l: Lang) => void;
	idiomas?: readonly Language[];
	ancho?: string;
	ariaLabel?: string;
	/** Cerrado, solo la bandera (donde no cabe el nombre: junto a la carta en el móvil). */
	soloBandera?: boolean;
}) {
	const picked = languages.find((i) => i.codigo === value);
	return (
		<Select value={value} onValueChange={(v) => onValueChange(v as Lang)}>
			<SelectTrigger size="sm" className={cn("h-7 text-xs", width)} aria-label={ariaLabel}>
				{flagOnly && picked ? (
					<SelectValue>
						<Flag pais={picked.pais} alt="" />
					</SelectValue>
				) : (
					<SelectValue />
				)}
			</SelectTrigger>
			<SelectContent>
				{languages.map((i) => (
					<SelectItem key={i.codigo} value={i.codigo} className="text-xs" lang={i.locale}>
						<Flag pais={i.pais} alt="" />
						{i.nativo}
					</SelectItem>
				))}
			</SelectContent>
		</Select>
	);
}

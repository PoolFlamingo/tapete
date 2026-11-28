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
 * A language dropdown with each flag and native name. Used by the interface language
 * (Settings) and by the designed cards' language.
 */
export function LanguagePicker({
	value,
	onChange: onValueChange,
	languages = LANGUAGES,
	width = "w-44",
	ariaLabel,
	flagOnly = false,
}: {
	value: Lang;
	onChange: (l: Lang) => void;
	languages?: readonly Language[];
	width?: string;
	ariaLabel?: string;
	/** Closed, only the flag (where the name does not fit: next to the card on a phone). */
	flagOnly?: boolean;
}) {
	const picked = languages.find((i) => i.code === value);
	return (
		<Select value={value} onValueChange={(v) => onValueChange(v as Lang)}>
			<SelectTrigger size="sm" className={cn("h-7 text-xs", width)} aria-label={ariaLabel}>
				{flagOnly && picked ? (
					<SelectValue>
						<Flag country={picked.country} alt="" />
					</SelectValue>
				) : (
					<SelectValue />
				)}
			</SelectTrigger>
			<SelectContent>
				{languages.map((i) => (
					<SelectItem key={i.code} value={i.code} className="text-xs" lang={i.locale}>
						<Flag country={i.country} alt="" />
						{i.native}
					</SelectItem>
				))}
			</SelectContent>
		</Select>
	);
}

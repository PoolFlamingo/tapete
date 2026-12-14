import type { PriceBasis } from "@/bindings/PriceBasis";
import { useLang } from "@/components/language-provider";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "@/components/ui/select";
import { usePriceBasis } from "./currency";

/** Which printing each card is priced on: one choice for the statistics, the lists and the library. */
export function PriceBasisSelect() {
	const { t } = useLang();
	const basis = usePriceBasis((s) => s.basis);
	const options: { value: PriceBasis; text: string }[] = [
		{ value: "cheapest", text: t("Cheapest printing") },
		{ value: "chosen", text: t("Chosen printing") },
		{ value: "highest", text: t("Most expensive printing") },
	];
	return (
		<Select value={basis} onValueChange={(v) => usePriceBasis.getState().setBasis(v as PriceBasis)}>
			<SelectTrigger
				size="sm"
				className="h-7 w-full min-w-0 text-xs sm:w-52"
				aria-label={t("Which printing each card is priced on")}
			>
				<SelectValue />
			</SelectTrigger>
			<SelectContent>
				{options.map((o) => (
					<SelectItem key={o.value} value={o.value} className="text-xs">
						{o.text}
					</SelectItem>
				))}
			</SelectContent>
		</Select>
	);
}

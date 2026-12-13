import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { useCurrency } from "./currency";
import type { Currency } from "./texts";

/** € or $. */
export function CurrencyToggle() {
	const currency = useCurrency((s) => s.currency);
	return (
		<ToggleGroup
			type="single"
			variant="outline"
			size="sm"
			value={currency}
			onValueChange={(v) => v && useCurrency.getState().setCurrency(v as Currency)}
		>
			<ToggleGroupItem value="eur" className="h-7 px-2 text-[11px]">
				€
			</ToggleGroupItem>
			<ToggleGroupItem value="usd" className="h-7 px-2 text-[11px]">
				$
			</ToggleGroupItem>
		</ToggleGroup>
	);
}

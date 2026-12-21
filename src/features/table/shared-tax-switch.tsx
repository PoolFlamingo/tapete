import { SwitchRow } from "@/components/fields";
import { useLang } from "@/components/language-provider";
import { useUi } from "@/stores/ui-store";

/**
 * **The «Share commander tax» switch** of a Commander game's settings (local, online and solo):
 * whoever plays several commanders pays the same tax for all, and losing any raises it
 * (`Variants.sharedTax`; the engine counts it). A house rule, off by default (Pablo, 2026-12-21).
 * It is chosen before the game starts and stays fixed during it; the app remembers the last choice.
 */
export function SharedTaxSwitch({
	value,
	onChange,
}: {
	value: boolean;
	onChange: (v: boolean) => void;
}) {
	const { t } = useLang();
	return (
		<SwitchRow
			label={t("Share commander tax")}
			help={t(
				"For decks with two or more commanders: each time one of them goes back to the command zone, casting any of them costs 2 more. Off, each one pays only for the times it has been cast. It can't be changed during the game.",
			)}
			value={value}
			onChange={(v) => {
				useUi.getState().setTableSettings({ sharedTax: v });
				onChange(v);
			}}
		/>
	);
}

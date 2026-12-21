import { SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { useUi } from "@/stores/ui-store";
import { groupedNames } from "./unidentified";

/**
 * **The «Play with unidentified cards» switch** of a game's settings (local, online and solo;
 * `TableConfig.unidentified`, `table/unidentified.rs`): the cards the list names and were not
 * found go into the game with only their name, and an image without a link may be any card (a
 * commander, a permanent). Off by default (Pablo, 2026-12-21): they stay out, as always. It is
 * chosen before the game starts; the app remembers the last choice.
 */
export function UnidentifiedSwitch({
	value,
	onChange,
}: {
	value: boolean;
	onChange: (v: boolean) => void;
}) {
	const { t } = useLang();
	return (
		<SwitchRow
			label={t("Play with unidentified cards")}
			help={t(
				"For cards that are new or not released yet. The ones in the list that were not found when loading it are played too, with only their name. Your own images without a link can be commanders and stay on the battlefield when they resolve. Off, the ones that were not found stay out. It can't be changed during the game.",
			)}
			value={value}
			onChange={(v) => {
				useUi.getState().setTableSettings({ unidentified: v });
				onChange(v);
			}}
		/>
	);
}

/** Which cards of a deck were not found, and what the game does with them. Nothing if none. */
export function MissingCardsNote({
	names,
	played,
	onForget,
}: {
	/** One per copy (`DeckGameLists.missing`). */
	names: string[];
	/** `null`: a guest does not know, the host decides. */
	played: boolean | null;
	/** Stops noting them (the person no longer wants them in the deck). */
	onForget?: () => void;
}) {
	const { t } = useLang();
	if (names.length === 0) return null;
	const vars = { names: groupedNames(names) };
	return (
		<div className="flex items-start gap-1.5 rounded-md bg-muted/40 p-1.5 text-[11px] text-muted-foreground">
			<Icon icon="game-icons:card-random" className="mt-0.5 size-3.5 shrink-0" />
			<span className="min-w-0 flex-1 break-words">
				{played === null
					? t("Not found, only played if the host allows it: {names}", vars)
					: played
						? t("Not found, played with only their name: {names}", vars)
						: t("Not found, they stay out of the game: {names}", vars)}
			</span>
			{onForget && (
				<Button size="xs" variant="ghost" onClick={onForget}>
					{t("Forget them")}
				</Button>
			)}
		</div>
	);
}

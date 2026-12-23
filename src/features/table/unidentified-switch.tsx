import { SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { groupedNames } from "./unidentified";

/**
 * **The «Allow experimental cards» switch** of a game's settings (local, online and solo;
 * `TableConfig.unidentified`, `table/unidentified.rs`): the experimental cards (`ownData`, written by
 * hand) are played with their data, the ones the list names and were not found with only their name,
 * and an image without a link may be any card (a commander, a permanent). Off by default (Pablo,
 * 2026-12-21 and 2026-12-23): they stay out. It is chosen before the game starts; the app remembers
 * the last choice.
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
			label={t("Allow experimental cards")}
			help={t(
				"For cards that are not released yet. The experimental ones are played with the data you gave them, and the ones in the list that were not found, with only their name. Your own images without a link can be commanders and stay on the battlefield when they resolve. Off, the experimental ones and the ones not found stay out. It can't be changed during the game.",
			)}
			value={value}
			onChange={(v) => {
				useUi.getState().setTableSettings({ unidentified: v });
				onChange(v);
			}}
		/>
	);
}

/** Which cards of a deck are experimental and which were not found, and what the game does with
 *  them. Nothing if none. */
export function MissingCardsNote({
	experimental = [],
	names,
	played,
	onAllow,
	onForget,
}: {
	/** One per copy (`DeckGameLists.experimental`). */
	experimental?: string[];
	/** One per copy (`DeckGameLists.missing`). */
	names: string[];
	/** `null`: a guest does not know, the host decides. */
	played: boolean | null;
	/** Turns the option on for this game, from the notice itself. */
	onAllow?: () => void;
	/** Stops noting them (the person no longer wants them in the deck). */
	onForget?: () => void;
}) {
	return (
		<>
			{experimental.length > 0 && (
				<ExperimentalNote names={experimental} played={played} onAllow={onAllow} />
			)}
			{names.length > 0 && <NotFoundNote names={names} played={played} onForget={onForget} />}
		</>
	);
}

/** Remembers and says that the game allows them. */
function allow(onAllow: () => void) {
	useUi.getState().setTableSettings({ unidentified: true });
	onAllow();
}

/**
 * What is chosen in «Play» has experimental cards and the game does not allow them: it is said next
 * to the start buttons, with the way out. Without it, a list with them could not start and the
 * switch was among the options (on the phone, inside their sheet).
 */
export function AllowExperimental({ list, className }: { list: boolean; className?: string }) {
	const { t } = useLang();
	return (
		<div
			className={cn(
				"flex items-center gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300",
				className,
			)}
		>
			<Icon icon="game-icons:erlenmeyer" className="size-3.5 shrink-0" />
			<span className="min-w-0 flex-1">
				{list
					? t("This list has experimental cards: to play it, allow them.")
					: t("This deck has experimental cards: they stay out unless you allow them.")}
			</span>
			<Button size="xs" variant="outline" onClick={() => allow(() => {})}>
				{t("Allow them")}
			</Button>
		</div>
	);
}

function ExperimentalNote({
	names,
	played,
	onAllow,
}: {
	names: string[];
	played: boolean | null;
	onAllow?: () => void;
}) {
	const { t } = useLang();
	const vars = { names: groupedNames(names) };
	return (
		<div className="flex items-start gap-1.5 rounded-md bg-muted/40 p-1.5 text-[11px] text-muted-foreground">
			<Icon icon="game-icons:erlenmeyer" className="mt-0.5 size-3.5 shrink-0" />
			<span className="min-w-0 flex-1 break-words">
				{played === null
					? t("Experimental, only played if the host allows it: {names}", vars)
					: played
						? t("Experimental, played with the data you gave them: {names}", vars)
						: t("Experimental, they stay out of the game: {names}", vars)}
			</span>
			{played === false && onAllow && (
				<Button size="xs" variant="outline" onClick={() => allow(onAllow)}>
					{t("Allow them")}
				</Button>
			)}
		</div>
	);
}

function NotFoundNote({
	names,
	played,
	onForget,
}: {
	names: string[];
	played: boolean | null;
	onForget?: () => void;
}) {
	const { t } = useLang();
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

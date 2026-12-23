import { useEffect, useRef } from "react";
import type { Format } from "@/bindings/Format";
import { Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Input } from "@/components/ui/input";
import { useLibrary } from "@/features/library/store";
import { useDeckName } from "@/lib/use-deck-name";
import { MAX_NAME_LENGTH, useName } from "../name";
import { MissingCardsNote } from "../unidentified-switch";
import type { Preparation } from "./net-dialog";

/** The game list selector's value for the whole deck (Radix does not accept ""). */
const WHOLE_DECK = "*";
/** How long to wait for typing to stop before telling the others the name, in ms. */
const NAME_WAIT_MS = 300;

const NO_DECKS: never[] = [];

/** What is applied when the deck or list is changed from the room. */
export type AppliedChoice = { deckId: string; list: string | null; format: Format };

/**
 * **What each one chooses in the waiting room**: what they are called and, if
 * playing, with which deck and which game list, as in a local game. The change
 * reaches the others right away: the name when typing stops and the deck as soon
 * as it has been prepared (`apply`). What the entry already brought (name,
 * deck and list) stays as it is until something is touched here.
 *
 * The chosen deck and list live in the "Play" entry (`prepare`): the selector
 * here is the same as the one there, not a copy.
 */
export function RoomChoice({
	prepare,
	plays,
	playsMissing,
	onAllow,
	toName: onName,
	apply,
}: {
	prepare: Preparation;
	/** Only watching: does not choose a deck. */
	plays: boolean;
	/** Whether the cards that were not found are played (`null`: a guest does not know). */
	playsMissing: boolean | null;
	/** The host allows the experimental ones, from their notice. */
	onAllow: () => void;
	/** Changes the name this app is seen with in the room (`null`: not possible here). */
	toName: ((name: string) => void) | null;
	apply: (e: AppliedChoice) => void;
}) {
	const { t } = useLang();
	const deckName = useDeckName();
	const name = useName((s) => s.name);
	const put = useName((s) => s.set);
	const decks = useLibrary((s) => s.decks) ?? NO_DECKS;

	// The name: it reaches the others when typing stops.
	const reported = useRef(name.trim());
	useEffect(() => {
		const clean = name.trim();
		if (!onName || !clean || clean === reported.current) return;
		const id = window.setTimeout(() => {
			reported.current = clean;
			onName(clean);
		}, NAME_WAIT_MS);
		return () => window.clearTimeout(id);
	}, [name, onName]);

	// The deck and list: applied when the person touches them here, with the deck's
	// lists already read (otherwise, two changes in a row would go out).
	const touched = useRef(false);
	const applied = useRef("");
	const { deckId, list, withoutList: noList, ready, format } = prepare;
	useEffect(() => {
		if (!touched.current || !plays || !deckId || !ready || noList) return;
		const key = `${deckId}|${list ?? ""}`;
		if (key === applied.current) return;
		applied.current = key;
		touched.current = false;
		apply({ deckId, list: list, format: format });
	}, [deckId, list, noList, ready, format, plays, apply]);

	const l = prepare.lists;
	return (
		<div className="flex flex-col gap-1.5 rounded-lg border bg-card/40 p-2.5">
			{onName && (
				<Row label={t("Your name")}>
					<div className="relative">
						<Icon
							icon="lucide:user"
							className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							value={name}
							onChange={(e) => put(e.target.value)}
							placeholder={t("Player")}
							maxLength={MAX_NAME_LENGTH}
							className="h-7 w-44 pl-7 text-xs"
						/>
					</div>
				</Row>
			)}
			{plays && (
				<>
					<Row label={t("Deck")}>
						<SelectField<string>
							value={prepare.deckId ?? ""}
							onChange={(v) => {
								touched.current = true;
								prepare.chooseDeck(v);
							}}
							options={decks.map((d) => ({ value: d.id, label: deckName(d.name) }))}
							width="w-44"
						/>
					</Row>
					{prepare.deckId && l && (
						<Row label={t("Game list")}>
							{prepare.asksForList && l.lists.length === 0 ? (
								<span className="text-xs text-muted-foreground">{t("None yet")}</span>
							) : (
								<SelectField<string>
									value={prepare.list ?? WHOLE_DECK}
									onChange={(v) => {
										touched.current = true;
										prepare.chooseList(v === WHOLE_DECK ? null : v);
									}}
									options={[
										...(prepare.asksForList
											? []
											: [
													{
														value: WHOLE_DECK,
														label: t("Whole deck ({n})", { n: prepare.count }),
													},
												]),
										...l.lists.map((x) => ({ value: x.id, label: x.name })),
									]}
									width="w-44"
								/>
							)}
						</Row>
					)}
					<MissingCardsNote
						experimental={l?.experimental}
						names={l?.missing ?? []}
						played={playsMissing}
						onAllow={onAllow}
					/>
					{prepare.withoutList && l && (
						<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
							<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
							{t(
								"This deck has {n} cards and Commander is played with 100: make a list with the commander and 99 more.",
								{ n: prepare.count },
							)}
						</p>
					)}
				</>
			)}
		</div>
	);
}

import { DndContext, type DragEndEvent, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { DeckSummary } from "@/bindings/DeckSummary";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ConfirmDialog } from "@/components/confirm";
import { Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { useUi } from "@/stores/ui-store";
import { PLAYER_COLORS } from "./colors";
import { start } from "./connection";
import {
	GameAssists,
	GameRules,
	LifeAndMulligan,
	SortableRow,
	StartingPlayerRow,
	TeamSelector,
	TeamSettings,
	TeamsWarning,
} from "./game-settings";
import { GameListDialog } from "./lists/game-list-dialog";
import {
	applyOrder,
	buildConfig,
	DEFAULT_LOCAL_SETTINGS,
	type LocalSeat,
	type LocalSettings,
	localOptions,
	MAX_PLAYERS,
	orderAfterMove,
	randomOrder,
	settingsAfterRemove,
	settingsAfterReorder,
	teamsProblem,
} from "./local-config";
import { seatButtons } from "./seat-buttons";
import { SectionTabs } from "./section-tabs";
import { playedCount } from "./unidentified";
import { MissingCardsNote } from "./unidentified-switch";

/** The game list selector's value for the whole deck (Radix does not accept ""). */
const WHOLE_DECK = "*";

/** The deck exceeds the format's size: a list must be chosen (like `DeckRules::requires_list`). */
const requiresList = (l: DeckGameLists | undefined, s: LocalSettings) =>
	s.format === "commander" && playedCount(l, s.unidentified) > 100;

/** What the dialog opens with: the factory settings and what the app remembers of the last game. */
function startingSettings(format: Format): LocalSettings {
	const { phases, drawAtStart, combat, sharedTax, unidentified } = useUi.getState().table;
	return {
		...DEFAULT_LOCAL_SETTINGS,
		format,
		steps: phases,
		drawAtStart,
		combat,
		sharedTax,
		unidentified,
	};
}

/**
 * **Local game** (Phase G): 2 to 10 players on this same machine, each with a
 * deck from the library. Whoever is viewing is whoever plays: the table's player
 * chips switch from one board to another, with its hand in view.
 */
export function LocalGameDialog({
	isOpen,
	onClose,
	decks,
	initialDeck,
	initialFormat,
	hasSaved: hasSavedGame = false,
}: {
	isOpen: boolean;
	onClose: () => void;
	decks: DeckSummary[];
	initialDeck: string | null;
	/** The format of that deck. */
	initialFormat: Format;
	/** There is a game halfway: starting another loses it, so we ask. */
	hasSaved?: boolean;
}) {
	const { t, message: errorMessage } = useLang();
	const deckName = useDeckName();
	const [settings, setSettings] = useState<LocalSettings>(() => startingSettings(initialFormat));
	const narrow = useNarrow();
	const [seats, setSeats] = useState<LocalSeat[]>([]);
	const [starting, setStarting] = useState(false);
	// The game lists of each deck sitting at the table, and the one being edited.
	const [lists, setLists] = useState<Record<string, DeckGameLists>>({});
	const [editing, setEditing] = useState<{ seat: number; list: GameList | null } | null>(null);

	// On opening: two seats with the deck chosen at the entry, if any.
	useEffect(() => {
		if (!isOpen) return;
		const d = initialDeck ?? decks[0]?.id ?? "";
		setSeats([
			{ name: `${t("Player")} 1`, deckId: d, team: null },
			{ name: `${t("Player")} 2`, deckId: d, team: null },
		]);
	}, [isOpen, initialDeck, decks, t]);
	// The settings too: «Leave without saving» forgets the teams, not only the names.
	useEffect(() => {
		if (isOpen) setSettings(startingSettings(initialFormat));
	}, [isOpen, initialFormat]);

	// The lists of each chosen deck are read (once per deck).
	useEffect(() => {
		if (!isOpen) return;
		for (const id of new Set(seats.map((a) => a.deckId))) {
			if (!id || lists[id]) continue;
			call("table_lists", { deck: id })
				.then((l) => setLists((x) => ({ ...x, [id]: l })))
				.catch(() => {});
		}
	}, [isOpen, seats, lists]);

	// A deck exceeding the format's size starts with its first list (it can be changed).
	useEffect(() => {
		setSeats((a) => {
			let handleChange = false;
			const n = a.map((x) => {
				const l = lists[x.deckId];
				if (x.list === undefined && requiresList(l, settings) && l?.lists[0]) {
					handleChange = true;
					return { ...x, list: l.lists[0].id };
				}
				return x;
			});
			return handleChange ? n : a;
		});
	}, [lists, settings]);

	const change = (i: number, c: Partial<LocalSeat>) =>
		setSeats((a) => a.map((x, k) => (k === i ? { ...x, ...c } : x)));
	const changeSettings = (c: Partial<LocalSettings>) => setSettings((a) => ({ ...a, ...c }));
	/** Changes the seat order; the starting player and the archenemy stay with their player. */
	const reorder = (order: number[]) => {
		setSeats((a) => applyOrder(a, order));
		setSettings((a) => settingsAfterReorder(a, order));
	};
	const remove = (i: number) => {
		setSeats((a) => a.filter((_, k) => k !== i));
		setSettings((a) => settingsAfterRemove(a, i));
	};
	const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));
	const onRelease = (e: DragEndEvent) => {
		if (e.over && e.over.id !== e.active.id) {
			reorder(orderAfterMove(seats.length, Number(e.active.id), Number(e.over.id)));
		}
	};
	const problem = teamsProblem(seats, settings.mode);
	/** On the phone upright it goes next to the name: at the end it was left alone in a row. */
	const removeButton = (i: number) => (
		<Button
			size="icon"
			variant="ghost"
			className="size-7"
			disabled={seats.length <= 2}
			onClick={() => remove(i)}
			aria-label={t("Remove")}
		>
			<Icon icon="lucide:x" className="size-3.5" />
		</Button>
	);

	const noList = (a: LocalSeat) => requiresList(lists[a.deckId], settings) && !a.list;
	const complete =
		seats.length >= 2 && seats.every((a) => a.deckId && a.name.trim() && !noList(a)) && !problem;
	const format = settings.format;
	const options = localOptions(settings, seats.length);
	const teamName = (n: number) => t("Team {n}", { n });
	const seatName = (i: number) => seats[i]?.name.trim() || `${t("Player")} ${i + 1}`;
	const byTeams = settings.mode === "teams";

	const [replace, setReplace] = useState(false);
	// Why it cannot start (the button says so on hover).
	const whyNot =
		seats.length < 2
			? t("At least 2 players are needed.")
			: seats.some((a) => !a.deckId || !a.name.trim())
				? t("A player is missing a deck or a name.")
				: seats.some(noList)
					? t("A player still has to choose a list.")
					: problem
						? t("Check the teams.")
						: null;
	const beginGame = async () => {
		setStarting(true);
		try {
			const config = buildConfig(seats, settings, teamName, t("Against the archenemy"));
			if (await start(config)) onClose();
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setStarting(false);
		}
	};

	return (
		<Dialog open={isOpen} onOpenChange={(v) => !v && onClose()}>
			<AdaptiveDialog className="flex max-w-3xl flex-col">
				<DialogHeader>
					<DialogTitle>{t("Local game")}</DialogTitle>
					<DialogDescription>
						{t(
							"Several players on this computer, each with their own deck. Switch between boards with the player chips.",
						)}
					</DialogDescription>
				</DialogHeader>
				{/* The tabs and the buttons, always in view: what is in between scrolls. */}
				<SectionTabs
					inDialog
					sections={[
						{
							id: "players",
							label: t("Players"),
							content: (
								<>
									{" "}
									<div>
										<DndContext sensors={sensors} onDragEnd={onRelease}>
											<div className="flex flex-col gap-1.5 p-1">
												{seats.map((a, i) => (
													<SortableRow
														key={i}
														i={i}
														label={t("Move {player}", {
															player: a.name.trim() || `${t("Player")} ${i + 1}`,
														})}
														onMove={seatButtons(seats.length, i, reorder)}
													>
														<span
															className="size-3 shrink-0 rounded-full"
															style={{ background: PLAYER_COLORS[i % PLAYER_COLORS.length] }}
														/>
														<Input
															value={a.name}
															onChange={(e) => change(i, { name: e.target.value })}
															className={cn("h-7 text-xs", narrow ? "min-w-0 flex-1" : "w-36")}
															aria-label={t("Name")}
														/>
														{narrow && removeButton(i)}
														<SelectField<string>
															value={a.deckId}
															onChange={(v) => change(i, { deckId: v, list: undefined })}
															width={narrow ? "w-full" : "min-w-[8rem] flex-1"}
															options={decks.map((d) => ({ value: d.id, label: deckName(d.name) }))}
														/>
														{(lists[a.deckId]?.lists.length ?? 0) > 0 ||
														requiresList(lists[a.deckId], settings) ? (
															<SeatGameList
																list={lists[a.deckId]}
																count={playedCount(lists[a.deckId], settings.unidentified)}
																value={a.list}
																required={requiresList(lists[a.deckId], settings)}
																onChange={(list) => change(i, { list: list })}
																onEdit={() =>
																	setEditing({
																		seat: i,
																		list:
																			lists[a.deckId]?.lists.find((l) => l.id === a.list) ?? null,
																	})
																}
															/>
														) : null}
														{byTeams && (
															<TeamSelector
																team={a.team}
																onChange={(team) => change(i, { team: team })}
															/>
														)}
														{!narrow && removeButton(i)}
													</SortableRow>
												))}
											</div>
										</DndContext>
									</div>
									<p className="text-xs text-muted-foreground">
										{t(
											"Play goes by seat, from top to bottom: drag the players to change the order.",
										)}
									</p>
									<div className="flex gap-2">
										<Button
											size="sm"
											variant="outline"
											disabled={seats.length >= MAX_PLAYERS}
											onClick={() =>
												setSeats((x) => [
													...x,
													{
														name: `${t("Player")} ${x.length + 1}`,
														deckId: x[x.length - 1]?.deckId ?? decks[0]?.id ?? "",
														team: null,
													},
												])
											}
										>
											<Icon icon="lucide:plus" className="size-3.5" />
											{t("Add player")}
										</Button>
										<Button
											size="sm"
											variant="outline"
											onClick={() => reorder(randomOrder(seats.length))}
										>
											<Icon icon="lucide:shuffle" className="size-3.5" />
											{t("Shuffle the seats")}
										</Button>
									</div>
									{seats.some(noList) && (
										<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
											<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
											{t(
												"{players}: their deck has more than 100 cards and Commander is played with 100. Make a list with the commander and 99 more.",
												{
													players: seats
														.map((a, i) => (noList(a) ? seatName(i) : null))
														.filter(Boolean)
														.join(", "),
												},
											)}
										</p>
									)}
									<MissingCardsNote
										experimental={[...new Set(seats.map((a) => a.deckId))].flatMap(
											(id) => lists[id]?.experimental ?? [],
										)}
										names={[...new Set(seats.map((a) => a.deckId))].flatMap(
											(id) => lists[id]?.missing ?? [],
										)}
										played={settings.unidentified}
										onAllow={() => changeSettings({ unidentified: true })}
									/>
									<TeamSettings
										settings={settings}
										onChange={changeSettings}
										seats={seats.length}
										seatName={seatName}
									/>
									<TeamsWarning seats={seats} mode={settings.mode} />
									<StartingPlayerRow
										settings={settings}
										onChange={changeSettings}
										seats={seats.length}
										seatName={seatName}
									/>
								</>
							),
						},
						{
							id: "game",
							label: t("Game##settings"),
							content: (
								<>
									{" "}
									<Row label={t("Format")}>
										<SelectField<Format>
											value={format}
											// What was set for another format does not hold for this one.
											onChange={(f) =>
												changeSettings({ format: f, startingLife: null, mulligan: null })
											}
											options={[
												{ value: "commander", label: "Commander" },
												{ value: "constructed", label: t("60 cards") },
												{ value: "limited", label: t("Limited") },
												{ value: "free", label: t("Free") },
											]}
										/>
									</Row>
									<LifeAndMulligan
										life={options.startingLife}
										onLife={(v) => changeSettings({ startingLife: v })}
										mulligan={options.mulligan}
										onMulligan={(m) => changeSettings({ mulligan: m })}
									/>
									<GameRules settings={settings} onChange={changeSettings} format={format} />
								</>
							),
						},
						{
							id: "assists",
							label: t("Assists"),
							content: <GameAssists settings={settings} onChange={changeSettings} />,
						},
					]}
				/>
				{editing && seats[editing.seat] && (
					<GameListDialog
						isOpen
						onClose={() => setEditing(null)}
						deckId={seats[editing.seat]?.deckId ?? ""}
						format={format}
						list={editing.list}
						onSaved={(l) => {
							const deck = seats[editing.seat]?.deckId ?? "";
							setLists((x) => {
								const current = x[deck];
								return current
									? {
											...x,
											[deck]: {
												...current,
												lists: [...current.lists.filter((y) => y.id !== l.id), l].sort((a, b) =>
													a.name.localeCompare(b.name),
												),
											},
										}
									: x;
							});
							change(editing.seat, { list: l.id });
						}}
						onRemoved={(id) => {
							const deck = seats[editing.seat]?.deckId ?? "";
							setLists((x) => {
								const current = x[deck];
								return current
									? {
											...x,
											[deck]: { ...current, lists: current.lists.filter((y) => y.id !== id) },
										}
									: x;
							});
							setSeats((a) => a.map((y) => (y.list === id ? { ...y, list: undefined } : y)));
						}}
					/>
				)}
				<DialogFooter>
					{/* With a finger there is no tooltip: why "Start" is disabled is read here. */}
					{!complete && whyNot && (
						<p className="hidden text-xs text-muted-foreground [[data-touch]_&]:block">{whyNot}</p>
					)}
					<Button variant="outline" onClick={onClose}>
						{t("Cancel")}
					</Button>
					<WithTooltip content={complete ? null : whyNot}>
						{/* The `span`: a disabled button does not notify on hover. */}
						<span className="[[data-form-factor=phone]_&]:flex [[data-form-factor=phone]_&>button]:flex-1">
							<Button
								className="[[data-form-factor=phone]_&]:flex-1"
								disabled={!complete || starting}
								onClick={() => (hasSavedGame ? setReplace(true) : void beginGame())}
							>
								{starting ? (
									<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
								) : (
									<Icon icon="lucide:play" className="size-4" />
								)}
								{t("Start")}
							</Button>
						</span>
					</WithTooltip>
				</DialogFooter>
			</AdaptiveDialog>
			<ConfirmDialog
				isOpen={replace}
				onClose={() => setReplace(false)}
				title={t("Start another game?")}
				description={t("The unfinished game will be lost.")}
				action={t("Start another")}
				destructive
				onConfirm={() => void beginGame()}
			/>
		</Dialog>
	);
}

/** The phone upright, where each player takes several rows. */
function useNarrow() {
	const { size, horizontal } = useFormFactor();
	return size === "phone" && !horizontal;
}

/**
 * A seat's game list: that of this deck's list or the whole deck (if it does not
 * exceed the format's size), and a button to create or edit the chosen one. Each
 * player has their own.
 */
function SeatGameList({
	list,
	count,
	value,
	required,
	onChange,
	onEdit,
}: {
	list: DeckGameLists | undefined;
	/** The cards the whole deck plays. */
	count: number;
	value: string | undefined;
	required: boolean;
	onChange: (id: string | undefined) => void;
	onEdit: () => void;
}) {
	const { t } = useLang();
	const narrow = useNarrow();
	return (
		<>
			<SelectField<string>
				value={value ?? WHOLE_DECK}
				onChange={(v) => onChange(v === WHOLE_DECK ? undefined : v)}
				width={narrow ? "min-w-0 flex-1" : "w-36"}
				ariaLabel={t("Game list")}
				options={[
					...(required
						? []
						: [
								{
									value: WHOLE_DECK,
									label: t("Whole deck ({n})", { n: count }),
								},
							]),
					...(list?.lists ?? []).map((l) => ({ value: l.id, label: l.name })),
				]}
			/>
			<WithTooltip content={value ? t("Edit the list…") : t("New list…")}>
				<Button
					size="icon"
					variant="outline"
					className="size-7"
					onClick={onEdit}
					aria-label={value ? t("Edit the list…") : t("New list…")}
				>
					{value ? (
						<Icon icon="lucide:pencil" className="size-3.5" />
					) : (
						<Icon icon="lucide:plus" className="size-3.5" />
					)}
				</Button>
			</WithTooltip>
		</>
	);
}

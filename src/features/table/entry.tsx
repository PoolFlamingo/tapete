import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import type { Intensity } from "@/bindings/Intensity";
import type { Options } from "@/bindings/Options";
import type { TableState } from "@/bindings/TableState";
import { ConfirmDialog } from "@/components/confirm";
import { Row, SelectField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuRow } from "@/components/menu-sheet";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { MissingPacksNotice } from "@/features/design/missing-packs-notice";
import { type Actions, DeckActionsContext } from "@/features/library/deck-menu";
import { DecksArea, useOrganized } from "@/features/library/decks-area";
import { type DeckSelection, DeckSelectionContext } from "@/features/library/grid-view";
import { OrganizerContext, PLAY_ORGANIZER, usePlayPrefs } from "@/features/library/preferences";
import { PropertiesDialog } from "@/features/library/properties-dialog";
import { Sidebar } from "@/features/library/sidebar";
import { useLibrary } from "@/features/library/store";
import { useTagsUi } from "@/features/library/tags-ui";
import { Toolbar } from "@/features/library/toolbar";
import { useFormFactor } from "@/lib/form-factor";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { cn } from "@/lib/utils";
import { openDeck } from "@/stores/deck-store";
import { useFriends as useFriendsStore } from "@/stores/friends-store";
import { useNet } from "@/stores/net-store";
import { type EntryMode, useUi } from "@/stores/ui-store";
import { PLAYER_COLORS } from "./colors";
import { CombatSwitch } from "./combat-switch";
import { leave, resumeGame, start } from "./connection";
import { ModeTabs } from "./entry-mode";
import { deckFormat, factoryOptions } from "./factory-options";
import { LifeAndMulligan } from "./game-settings";
import { GeneralHistoryDialog } from "./general-history";
import { GhostsSwitch } from "./ghosts/ghosts-switch";
import { TableJobProgress, useTableBusy } from "./job-progress";
import { GameListDialog } from "./lists/game-list-dialog";
import { LocalGameDialog } from "./local-game";
import { MobileStartPanel, WHOLE_DECK } from "./mobile-entry";
import { MAX_NAME_LENGTH, useName } from "./name";
import { NetDialog } from "./net/net-dialog";
import { RejoinNet } from "./net/rejoin-net";
import { PhasesSwitch } from "./phases-switch";
import { PlaymatDialog } from "./playmat-dialog";
import { type Section, SectionTabs } from "./section-tabs";
import { SharedTaxSwitch } from "./shared-tax-switch";
import { INTENSITIES } from "./sparring/texts";
import { useMobileTable } from "./table-format";
import { hasExperimental, playedCount } from "./unidentified";
import { AllowExperimental, MissingCardsNote, UnidentifiedSwitch } from "./unidentified-switch";

/** The factory options of a single game, with the last choice of «Draw at the start of the turn». */
function entryOptions(f: Format): Options {
	const o = factoryOptions(f, 1);
	return { ...o, assists: { ...o.assists, drawAtStart: useUi.getState().table.drawAtStart } };
}

/**
 * **The table's entry** ("Play" tab): choose a deck from the library, the format
 * and the options, and start in solitaire; or continue the game left halfway.
 */

export function TableEntry() {
	return (
		<OrganizerContext.Provider value={PLAY_ORGANIZER}>
			<Entry />
		</OrganizerContext.Provider>
	);
}

const NO_DECKS: never[] = [];

function Entry() {
	const { t, message: errorMessage } = useLang();
	const deckName = useDeckName();
	// On mobile, another layout with the same pieces (`mobile-entry.tsx`).
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	const decks = useLibrary((s) => s.decks) ?? NO_DECKS;
	const prefs = usePlayPrefs();
	const organized = useOrganized();
	const tagsUi = useTagsUi();
	const search = useRef<HTMLInputElement>(null);
	const [properties, setProperties] = useState<string | null>(null);
	const [state, setState] = useState<TableState | null>(null);
	const [chosen, setChosen] = useState<string | null>(null);
	const sparring = useUi((s) => s.table.sparring);
	const opponents = useUi((s) => s.table.ghostOpponents);
	const ghostsFight = useUi((s) => s.table.ghostsFight);
	const ghostPressure = useUi((s) => s.table.ghostPressure);
	const ghostsHurt = useUi((s) => s.table.ghostsHurt);
	const mode = useUi((s) => s.table.entryMode);
	const setMode = (m: EntryMode) => useUi.getState().setTableSettings({ entryMode: m });
	const phases = useUi((s) => s.table.phases);
	const combat = useUi((s) => s.table.combat);
	const sharedTax = useUi((s) => s.table.sharedTax);
	const unidentified = useUi((s) => s.table.unidentified);
	const [format, setFormat] = useState<Format>("commander");
	const [options, setOptions] = useState<Options>(() => entryOptions("commander"));
	const name = useName((s) => s.name);
	const setName = useName((s) => s.set);
	const [playmat, setPlaymat] = useState(false);
	const [discard, setDiscard] = useState(false);
	const [replace, setReplace] = useState(false);
	// The chosen deck's game lists and the one in use.
	const [lists, setLists] = useState<DeckGameLists | null>(null);
	const [listId, setListId] = useState<string | null>(null);
	// Which deck the current lists belong to: the waiting room waits to have them.
	const [listsFor, setListsFor] = useState<string | null>(null);
	const [editing, setEditing] = useState<{ list: GameList | null } | null>(null);
	const [netOpen, setNetOpen] = useState(false);
	const [local, setLocal] = useState(false);
	const [history, setHistory] = useState(false);
	const [moreOptions, setMoreOptions] = useState(false);
	// An invitation from a friend (plan D5) or "Invite to a game" from Friends: "Play online".
	const invite = useFriendsStore((s) => s.join);
	const inviteTo = useFriendsStore((s) => s.inviteTo);
	useEffect(() => {
		if (invite || inviteTo) setNetOpen(true);
	}, [invite, inviteTo]);
	const inRoom = useNet((s) => s.role !== null);
	const busy = useTableBusy();
	// With an online game open, its button is what matters.
	useEffect(() => {
		if (inRoom) useUi.getState().setTableSettings({ entryMode: "online" });
	}, [inRoom]);

	useEffect(() => {
		useLibrary
			.getState()
			.load()
			.catch((e) => toast.error(errorMessage(e)));
		call("table_state")
			.then(setState)
			.catch(() => setState(null));
	}, [errorMessage]);

	// With no deck chosen, the most recently opened one.
	useEffect(() => {
		if (decks.length === 0) return;
		const recent = [...decks].sort((a, b) => (b.openedAt ?? 0) - (a.openedAt ?? 0))[0];
		if (recent) setChosen((e) => (e && decks.some((d) => d.id === e) ? e : recent.id));
	}, [decks]);

	useEffect(() => {
		setLists(null);
		setListId(null);
		setListsFor(null);
		if (!chosen) return;
		call("table_lists", { deck: chosen })
			.then((l) => {
				setLists(l);
				setListId(l.lists[0]?.id ?? null);
			})
			.catch(() => setLists(null))
			.finally(() => setListsFor(chosen));
	}, [chosen]);
	/** The deck exceeds the format's size: a list must be chosen (like `DeckRules::requires_list`). */
	const deckCount = playedCount(lists, unidentified);
	const requiresList = format === "commander" && deckCount > 100;
	/** Stops noting the cards that were not found when loading the deck's list. */
	const forgetMissing = () => {
		if (!chosen) return;
		call("deck_missing_note", { deck: chosen, lines: [], replace: true })
			.then(() => setLists((l) => (l ? { ...l, missing: [] } : l)))
			.catch((e) => toast.error(errorMessage(e)));
	};
	const noList = requiresList && !listId;
	/** What is chosen has experimental cards and the option is off (its own notice, by the buttons). */
	const notAllowed = !unidentified && hasExperimental(lists, listId);

	const currentFormat = useRef(format);
	currentFormat.current = format;
	// The factory format, the one deduced from the deck.
	useEffect(() => {
		if (!chosen) return;
		Promise.all([
			call("deck_details", { ids: [chosen] }),
			call("table_lists", { deck: chosen }).catch(() => null),
		])
			.then(([[d], l]) => {
				if (!d) return;
				const manual =
					useLibrary.getState().decks?.find((x) => x.id === chosen)?.kindOverride ?? null;
				const f = deckFormat(d.kind, l?.lists ?? null, manual);
				// Another deck of the same format does not undo what was touched (life, mulligan…).
				if (f === currentFormat.current) return;
				setFormat(f);
				setOptions(entryOptions(f));
			})
			.catch(() => {});
	}, [chosen]);

	/** Start; with a game halfway, ask first (it would be lost). */
	const askSolo = () => {
		if (!chosen) return;
		if (state?.savedGame) setReplace(true);
		else void isSolo();
	};
	const isSolo = async () => {
		if (!chosen) return;
		await start({
			players: [
				{
					deckId: chosen,
					name: name.trim() || t("Player"),
					color: PLAYER_COLORS[0],
					list: listId ?? undefined,
				},
			],
			format: format,
			variants: {
				teams: { type: "none" },
				archenemy: null,
				planechase: false,
				privateHandsInTeam: false,
				steps: phases,
				// The ghosts that fight use its account (the engine turns it on too).
				combat: combat || ghostsFight,
				ghosts: ghostsFight ? { pressure: ghostPressure, hurtEachOther: ghostsHurt } : undefined,
				sharedTax: format === "commander" && sharedTax,
			},
			unidentified: unidentified || undefined,
			options: options,
			intensity: sparring,
			extraGhosts: opponents > 1 ? opponents - 1 : undefined,
			teams: [],
		});
	};

	const changeFormat = (f: Format) => {
		setFormat(f);
		setOptions(entryOptions(f));
	};
	const help = (k: keyof Options["assists"], v: boolean) => {
		// Drawing at the start is remembered for the next game (the other assists are not).
		if (k === "drawAtStart") useUi.getState().setTableSettings({ drawAtStart: v });
		setOptions({ ...options, assists: { ...options.assists, [k]: v } });
	};

	// Ctrl+F searches, as in the library.
	useEffect(() => {
		const keyName = (e: KeyboardEvent) => {
			if (!(e.ctrlKey || e.metaKey) || e.key.toLowerCase() !== "f") return;
			if ((e.target as HTMLElement | null)?.closest('[role="dialog"],[role="alertdialog"]')) return;
			e.preventDefault();
			search.current?.focus();
			search.current?.select();
		};
		window.addEventListener("keydown", keyName);
		return () => window.removeEventListener("keydown", keyName);
	}, []);

	// Clicking a deck chooses it; double click does the same as the button. No checkboxes
	// or destructive actions: here you come to play.
	const sel: DeckSelection = {
		selection: [],
		checkboxes: false,
		isOpen: chosen,
		press: setChosen,
		toggle: () => {},
		toggleMark: () => {},
		open: setChosen,
		onDoubleClick: (id) => {
			if (id !== chosen) setChosen(id);
			else if (!mainButton.disabled) mainButton.run();
		},
	};
	const actions: Actions = {
		open: (id) => {
			openDeck(id)
				.then(() => useUi.getState().setView("deck"))
				.catch((e) => toast.error(errorMessage(e)));
		},
		properties: setProperties,
		newTag: (ids) => tagsUi.edit({ kind: "new", to: ids }),
		selection: [],
	};

	const savedGame = state?.savedGame;
	/** What networking and rooms need from the entry: the chosen deck and its options. */
	const prepare = {
		deckId: chosen,
		deckName: decks.find((d) => d.id === chosen)?.name ?? null,
		list: listId,
		withoutList: noList,
		asksForList: requiresList,
		lists: lists,
		count: deckCount,
		ready: chosen === null || listsFor === chosen,
		chooseDeck: setChosen,
		chooseList: setListId,
		format: format,
		options: options,
		name: name.trim() || t("Player"),
	};
	const formats: { value: Format; label: string }[] = [
		{ value: "commander", label: "Commander" },
		{ value: "constructed", label: t("60 cards") },
		{ value: "limited", label: t("Limited") },
		{ value: "free", label: t("Free") },
	];
	const solo = mode === "solo";
	// Only what the chosen mode uses (Pablo, 2026-12-31). In a local game everything is chosen in its
	// dialog, and online the waiting room asks for the rest.
	const sections: Section[] = [
		{
			id: "game",
			label: t("Game##settings"),
			content: (
				<>
					<LifeAndMulligan
						life={options.startingLife}
						onLife={(v) => setOptions({ ...options, startingLife: v ?? 20 })}
						mulligan={options.mulligan}
						onMulligan={(m) => setOptions({ ...options, mulligan: m })}
					/>
					<SwitchRow
						label={t("The first player doesn't draw")}
						value={options.firstPlayerSkipsDraw}
						onChange={(v) => setOptions({ ...options, firstPlayerSkipsDraw: v })}
					/>
					{solo && (
						<>
							{format === "commander" && <SharedTaxSwitch value={sharedTax} onChange={() => {}} />}
							<UnidentifiedSwitch value={unidentified} onChange={() => {}} />
							<MissingCardsNote
								experimental={notAllowed ? undefined : lists?.experimental}
								names={lists?.missing ?? []}
								played={unidentified}
								onForget={forgetMissing}
							/>
						</>
					)}
					<Button size="sm" variant="outline" disabled={!chosen} onClick={() => setPlaymat(true)}>
						<Icon icon="lucide:image" className="size-3.5" />
						{t("This deck's playmat…")}
					</Button>
				</>
			),
		},
		...(solo
			? [
					{
						id: "opponents",
						label: t("Opponents"),
						content: (
							<>
								<Row
									label={t("Ghost opponents")}
									help={t(
										"Imagined rivals for solo games: each keeps its own life, poison and commander damage.",
									)}
								>
									<SelectField<string>
										value={String(opponents)}
										onChange={(v) =>
											useUi.getState().setTableSettings({ ghostOpponents: Number(v) })
										}
										options={Array.from({ length: 9 }, (_, i) => ({
											value: String(i + 1),
											label: String(i + 1),
										}))}
									/>
								</Row>
								<GhostsSwitch />
								<Row
									label={t("Sparring (ghost opponent)")}
									help={t(
										"In solo games, a ghost rival that reacts to what you do (it counters your spells, removes your creatures…) so you have something to play against.",
									)}
								>
									<SelectField<Intensity>
										value={sparring}
										onChange={(v) => useUi.getState().setTableSettings({ sparring: v })}
										options={INTENSITIES.map((i) => ({
											value: i.value,
											label: t(i.name),
										}))}
									/>
								</Row>
							</>
						),
					},
				]
			: []),
		{
			id: "assists",
			label: t("Assists"),
			content: (
				<>
					{solo && (
						<>
							<SwitchRow
								label={t("Draw at the start of the turn")}
								value={options.assists.drawAtStart}
								onChange={(v) => help("drawAtStart", v)}
							/>
						</>
					)}
					<SwitchRow
						label={t("Untap at the start of the turn")}
						value={options.assists.untapAtStart}
						onChange={(v) => help("untapAtStart", v)}
					/>
					<SwitchRow
						label={t("Add commander tax")}
						value={options.assists.automaticTax}
						onChange={(v) => help("automaticTax", v)}
					/>
					<SwitchRow
						label={t("Counters on entering (loyalty, sagas)")}
						value={options.assists.countersOnEnter}
						onChange={(v) => help("countersOnEnter", v)}
					/>
					{solo && (
						<>
							<PhasesSwitch value={phases} onChange={() => {}} />
							<CombatSwitch value={combat} onChange={() => {}} forced={ghostsFight} />
						</>
					)}
				</>
			),
		},
	];
	const extraOptions = (
		<>
			<SectionTabs sections={sections} steady={mobile} />
			{mode === "online" && (
				<p className="text-[11px] text-muted-foreground">
					{t(
						"These options are for the game you create, and the rest is chosen in the waiting room. If you join someone else's, theirs apply.",
					)}
				</p>
			)}
		</>
	);
	/** What a mode is, where there is nothing to choose before its dialog. */
	const localHelp = t(
		"Several players on this computer, each with their own deck. Switch between boards with the player chips.",
	);
	const mainButton = {
		solo: {
			text: t("Start"),
			icon: "lucide:play",
			disabled: !chosen || busy || noList,
			run: askSolo,
		},
		local: {
			text: t("Set up the players…"),
			icon: "game-icons:meeple-group",
			disabled: busy || decks.length === 0,
			run: () => setLocal(true),
		},
		online: {
			text: inRoom ? t("Back to the online game") : t("Create or join…"),
			icon: "lucide:plug",
			disabled: false,
			run: () => setNetOpen(true),
		},
	}[mode];
	const buttons = (
		<div className="flex shrink-0 flex-col gap-2 [[data-form-factor=phone]_&]:gap-1.5">
			<TableJobProgress textClassName="text-muted-foreground" />
			{chosen && solo && notAllowed && <AllowExperimental list={listId !== null} />}
			{/* A deck with frames that are not here (Original, Balatro): a notice, and they are downloaded. */}
			<MissingPacksNotice deckId={chosen} />
			{/* With a finger there is no tooltip: why it is disabled is read here. */}
			{solo && !chosen && (
				<p className="hidden text-[11px] text-muted-foreground [[data-touch]_&]:block">
					{t("Choose a deck.")}
				</p>
			)}
			{/* Side by side if both fit whole; otherwise, one above the other. */}
			<div className="flex flex-wrap gap-1.5">
				{mode === "online" && (
					<Button
						size="lg"
						variant="outline"
						onClick={() => useFriendsStore.getState().open()}
						data-tutorial="table-friends"
						className="min-w-0 max-w-full flex-auto"
					>
						<Icon icon="lucide:users" className="size-4" />
						<span className="truncate">{t("With friends…")}</span>
					</Button>
				)}
				<WithTooltip
					content={
						!solo
							? null
							: !chosen
								? t("Choose a deck.")
								: noList
									? t("This deck has more cards than are played: choose a list.")
									: null
					}
				>
					{/* The `span`: a disabled button does not notify on hover. */}
					<span className="flex min-w-0 max-w-full flex-auto flex-col">
						<Button
							size="lg"
							disabled={mainButton.disabled}
							onClick={mainButton.run}
							className="min-w-0"
						>
							{busy ? (
								<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
							) : (
								<Icon icon={mainButton.icon} className="size-4" />
							)}
							<span className="truncate">{mainButton.text}</span>
						</Button>
					</span>
				</WithTooltip>
			</div>
		</div>
	);
	const dialogs = (
		<>
			{chosen && editing && (
				<GameListDialog
					isOpen
					onClose={() => setEditing(null)}
					deckId={chosen}
					format={format}
					list={editing.list}
					onSaved={(l) => {
						setLists((x) =>
							x
								? {
										...x,
										lists: [...x.lists.filter((y) => y.id !== l.id), l].sort((a, b) =>
											a.name.localeCompare(b.name),
										),
									}
								: x,
						);
						setListId(l.id);
					}}
					onRemoved={(id) => {
						setLists((x) => (x ? { ...x, lists: x.lists.filter((y) => y.id !== id) } : x));
						setListId((current) => (current === id ? null : current));
					}}
				/>
			)}
			<LocalGameDialog
				isOpen={local}
				onClose={() => setLocal(false)}
				decks={decks}
				initialDeck={chosen}
				initialFormat={format}
				hasSaved={!!savedGame}
			/>
			<GeneralHistoryDialog isOpen={history} onClose={() => setHistory(false)} />
			<PropertiesDialog
				id={properties}
				onClose={() => setProperties(null)}
				onNewTag={(recipient) => tagsUi.edit({ kind: "new", to: recipient })}
			/>
			{tagsUi.dialogs}
			<NetDialog isOpen={netOpen} onClose={() => setNetOpen(false)} prepare={prepare} />
			<PlaymatDialog isOpen={playmat} onClose={() => setPlaymat(false)} deckId={chosen} />
			<ConfirmDialog
				isOpen={replace}
				onClose={() => setReplace(false)}
				title={t("Start another game?")}
				description={t("The unfinished game will be lost.")}
				action={t("Start another")}
				destructive
				onConfirm={() => void isSolo()}
			/>
			<ConfirmDialog
				isOpen={discard}
				onClose={() => setDiscard(false)}
				title={t("Discard the game?")}
				description={t("The unfinished game will be lost.")}
				action={t("Discard")}
				destructive
				onConfirm={() => {
					void leave().then(() => setState({ open: false, deckIds: [], savedGame: null }));
				}}
			/>
		</>
	);
	if (mobile) {
		// Mobile: the decks take the screen and the start panel
		// (`mobile-entry.tsx`) is fixed at the bottom upright and on the right sideways.
		return (
			<DeckActionsContext.Provider value={actions}>
				<DeckSelectionContext.Provider value={sel}>
					<div
						className={cn("flex h-full min-h-0 min-w-0", horizontal ? "flex-row" : "flex-col")}
						data-tutorial="table-entry"
					>
						<section className="flex min-h-0 min-w-0 flex-1 flex-col">
							<Toolbar
								ref={search}
								title={t("Choose a deck")}
								inOneRow
								actions={null}
								menu={
									<MenuRow
										icon="lucide:history"
										text={t("History")}
										onClick={() => setHistory(true)}
									/>
								}
							/>
							<div className="flex min-h-0 min-w-0 flex-1">
								{/* The mobile sidebar is a sheet (opened by "Tags"). */}
								<Sidebar
									onNewTag={() => tagsUi.edit({ kind: "new", to: [] })}
									onEditTag={(tag) => tagsUi.edit({ kind: "edit", tag })}
									onRemoveTag={tagsUi.remove}
								/>
								<DecksArea org={organized} />
							</div>
						</section>
						<MobileStartPanel
							side={horizontal}
							modes={<ModeTabs mode={mode} onChange={setMode} />}
							instead={mode === "local" ? localHelp : null}
							extra={<RejoinNet />}
							saved={
								savedGame
									? {
											text: t("{deck} · turn {turn}", {
												deck: savedGame.decks.map(deckName).join(", "),
												turn: savedGame.turn,
											}),
											follow: () => void resumeGame(),
											discard: () => setDiscard(true),
											busy: busy,
										}
									: null
							}
							name={name}
							onName={setName}
							format={format}
							formats={formats}
							onFormat={changeFormat}
							lists={chosen ? lists : null}
							count={deckCount}
							listId={listId}
							onList={setListId}
							asksForList={requiresList}
							withoutList={noList}
							onNewList={() => setEditing({ list: null })}
							onEditList={() =>
								setEditing({
									list: lists?.lists.find((l) => l.id === listId) ?? null,
								})
							}
							options={extraOptions}
							openOnes={moreOptions}
							onOpenOnes={setMoreOptions}
							buttons={buttons}
						/>
						{dialogs}
					</div>
				</DeckSelectionContext.Provider>
			</DeckActionsContext.Provider>
		);
	}
	return (
		<DeckActionsContext.Provider value={actions}>
			<DeckSelectionContext.Provider value={sel}>
				<div className={"flex h-full min-h-0 gap-2.5 p-2.5"} data-tutorial="table-entry">
					<section
						className={cn(
							"flex min-h-0 flex-1 flex-col overflow-hidden rounded-lg border bg-card/40",
						)}
					>
						<Toolbar
							ref={search}
							title={t("Choose a deck")}
							actions={
								<Button size="sm" variant="outline" onClick={() => setHistory(true)}>
									<Icon icon="lucide:history" />
									{t("History")}
								</Button>
							}
						/>
						<div className="flex min-h-0 flex-1">
							{prefs.sidebar && (
								<Sidebar
									onNewTag={() => tagsUi.edit({ kind: "new", to: [] })}
									onEditTag={(tag) => tagsUi.edit({ kind: "edit", tag })}
									onRemoveTag={tagsUi.remove}
								/>
							)}
							<DecksArea org={organized} />
						</div>
					</section>

					<aside className={cn("flex min-h-0 shrink-0 flex-col gap-2.5", "w-80")}>
						<RejoinNet />
						{savedGame && (
							<section className="flex flex-col gap-2.5 rounded-lg border border-primary/40 bg-primary/5 p-2.5">
								<h3 className="text-xs font-semibold">{t("Unfinished game")}</h3>
								<p className="text-xs text-muted-foreground">
									{t("{deck} · turn {turn}", {
										deck: savedGame.decks.map(deckName).join(", "),
										turn: savedGame.turn,
									})}
								</p>
								<div className="flex gap-2.5">
									<Button
										size="sm"
										className="flex-1"
										disabled={busy}
										onClick={() => void resumeGame()}
									>
										<Icon icon="lucide:play" className="size-3.5" />
										{t("Resume the game")}
									</Button>
									<Button size="sm" variant="outline" onClick={() => setDiscard(true)}>
										<Icon icon="lucide:trash-2" className="size-3.5" />
										{t("Discard")}
									</Button>
								</div>
							</section>
						)}
						<ModeTabs mode={mode} onChange={setMode} />
						{/* The options scroll; the start buttons, always in view. */}
						<ScrollArea className="min-h-0 flex-1">
							<div className="p-1">
								{mode === "local" ? (
									<p className="rounded-lg border bg-card/40 p-2.5 text-xs text-muted-foreground">
										{localHelp}
									</p>
								) : (
									<section className="flex flex-col gap-2.5 rounded-lg border bg-card/40 p-2.5">
										<Row label={t("Your name")}>
											<div className="relative">
												<Icon
													icon="lucide:user"
													className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
												/>
												<Input
													value={name}
													onChange={(e) => setName(e.target.value)}
													placeholder={t("Player")}
													maxLength={MAX_NAME_LENGTH}
													className="h-7 w-36 pl-7 text-xs"
												/>
											</div>
										</Row>
										<Row label={t("Format")}>
											<SelectField<Format>
												value={format}
												onChange={changeFormat}
												options={formats}
											/>
										</Row>
										{chosen && lists && (
											<div className="flex flex-col gap-1.5" data-tutorial="table-list">
												<Row label={t("Game list")}>
													{requiresList && lists.lists.length === 0 ? (
														<span className="text-xs text-muted-foreground">{t("None yet")}</span>
													) : (
														<SelectField<string>
															value={listId ?? WHOLE_DECK}
															onChange={(v) => setListId(v === WHOLE_DECK ? null : v)}
															options={[
																...(requiresList
																	? []
																	: [
																			{
																				value: WHOLE_DECK,
																				label: t("Whole deck ({n})", { n: deckCount }),
																			},
																		]),
																...lists.lists.map((l) => ({ value: l.id, label: l.name })),
															]}
														/>
													)}
												</Row>
												<div className="flex justify-end gap-1.5">
													<Button
														size="sm"
														variant="outline"
														onClick={() => setEditing({ list: null })}
													>
														<Icon icon="lucide:plus" className="size-3.5" />
														{t("New list…")}
													</Button>
													<Button
														size="sm"
														variant="outline"
														disabled={!listId}
														onClick={() =>
															setEditing({
																list: lists.lists.find((l) => l.id === listId) ?? null,
															})
														}
													>
														<Icon icon="lucide:pencil" className="size-3.5" />
														{t("Edit…")}
													</Button>
												</div>
												{noList && (
													<p className="flex items-start gap-1.5 rounded-md bg-amber-500/10 p-1.5 text-[11px] text-amber-600 dark:text-amber-300">
														<Icon icon="lucide:list-checks" className="mt-0.5 size-3.5 shrink-0" />
														{t(
															"This deck has {n} cards and Commander is played with 100: make a list with the commander and 99 more.",
															{ n: deckCount },
														)}
													</p>
												)}
											</div>
										)}
										{extraOptions}
									</section>
								)}
							</div>
						</ScrollArea>
						{buttons}
					</aside>
					{dialogs}
				</div>
			</DeckSelectionContext.Provider>
		</DeckActionsContext.Provider>
	);
}

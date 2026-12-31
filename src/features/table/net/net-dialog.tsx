import { DndContext, type DragEndEvent, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import { useCallback, useEffect, useRef, useState } from "react";
import type { DeckGameLists } from "@/bindings/DeckGameLists";
import type { Format } from "@/bindings/Format";
import type { Options } from "@/bindings/Options";
import type { RoomRole } from "@/bindings/RoomRole";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { SelectField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { TapHelp } from "@/components/tap-help";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { call } from "@/lib/ipc";
import { useDeckName } from "@/lib/use-deck-name";
import { friendName, useFriends } from "@/stores/friends-store";
import { useNet } from "@/stores/net-store";
import { useUi } from "@/stores/ui-store";
import { PLAYER_COLORS } from "../colors";
import {
	GameAssists,
	GameRules,
	SortableRow,
	StartingPlayerRow,
	TeamSelector,
	TeamSettings,
	TeamsWarning,
} from "../game-settings";
import { useTableBusy } from "../job-progress";
import {
	applyOrder,
	buildConfig,
	DEFAULT_LOCAL_SETTINGS,
	type LocalSeat,
	type LocalSettings,
	orderAfterMove,
	randomOrder,
	settingsAfterRemove,
	settingsAfterReorder,
	teamsProblem,
} from "../local-config";
import { HOST_ID, sameOrder, seatedIds, syncSeats } from "../room-config";
import { seatButtons } from "../seat-buttons";
import { SectionTabs } from "../section-tabs";
import { copyText, shareText, useCanShare } from "../share";
import { cleanDirectCode } from "./code";
import { InviteFriends } from "./invite-friends";
import {
	changeGuestDeck,
	changeHostDeck,
	changeNickname,
	createGame,
	joinGame,
	leaveNet,
	refreshNet,
	startNetGame,
} from "./net-connection";
import { type AppliedChoice, RoomChoice } from "./room-choice";

/** What the table's entry brings: the chosen deck and its options. */
export type Preparation = {
	deckId: string | null;
	deckName: string | null;
	list: string | null;
	/** The deck requires a list and none is chosen. */
	withoutList: boolean;
	/** The deck exceeds the format's size: playing with the whole deck is not allowed. */
	asksForList: boolean;
	/** The chosen deck's game lists (`null` while being read). */
	lists: DeckGameLists | null;
	/** The cards the whole deck plays. */
	count: number;
	/** The chosen deck's lists have been read (or there is no deck). */
	ready: boolean;
	/** Changes the deck and list from the waiting room (they are those of the "Play" entry). */
	chooseDeck: (id: string) => void;
	chooseList: (id: string | null) => void;
	format: Format;
	options: Options;
	name: string;
};

/**
 * **Playing online with a code** (without a server): create a game and pass the
 * code, or paste someone else's to play or watch. With the game created, the
 * waiting room: who is there, with which deck, and "Start" for the host. Rooms
 * with a server arrive in Phase F.
 */
export function NetDialog({
	isOpen,
	onClose,
	prepare,
}: {
	isOpen: boolean;
	onClose: () => void;
	prepare: Preparation;
}) {
	const { t } = useLang();
	const netRole = useNet((s) => s.role);
	useEffect(() => {
		if (isOpen) void refreshNet();
	}, [isOpen]);

	return (
		<Dialog open={isOpen} onOpenChange={(v) => !v && onClose()}>
			<AdaptiveDialog className="max-w-xl">
				<DialogHeader>
					<DialogTitle className="flex items-center gap-1.5">
						<Icon icon="lucide:plug" className="size-4 text-primary" />
						{t("Play online")}
					</DialogTitle>
					<DialogDescription>
						{t("No server: whoever creates the game is the host and gives a code to the others.")}
					</DialogDescription>
				</DialogHeader>
				{netRole === null ? <JoinForm prepare={prepare} /> : <WaitingRoom prepare={prepare} />}
			</AdaptiveDialog>
		</Dialog>
	);
}

function JoinForm({ prepare }: { prepare: Preparation }) {
	const { t } = useLang();
	const deckName = useDeckName();
	const codeHelp = t(
		"The code is a direct connection between your devices: no account and no server in between. You share it and they paste it to join.",
	);
	// With an invitation from a friend, its code already filled in; since the person already pressed
	// "Join" on the invitation, it joins by itself as soon as there is a deck (otherwise, the code stays).
	const [fromInvite] = useState(() => useFriends.getState().join !== null);
	const [code, setCode] = useState(() => {
		const c = useFriends.getState().join ?? "";
		useFriends.getState().requestJoin(null);
		return c;
	});
	// "Invite to a game" from Friends without a game: it is created as soon as there is a deck and, once in
	// the room, `InviteFriends` sends them the invitation.
	const inviteTo = useFriends((s) => s.inviteTo);
	const invitedFriend = useFriends((s) => s.state?.friends.find((a) => a.key === s.inviteTo));
	const autoJoined = useRef(false);
	const [role, setRole] = useState<RoomRole>("player");
	const working = useTableBusy();
	const [busy, setBusy] = useState(false);
	const noDeck = !prepare.deckId || prepare.withoutList;

	const create = async () => {
		setBusy(true);
		await createGame(prepare.name, prepare.deckName);
		setBusy(false);
	};
	const clean = cleanDirectCode(code);
	const isCodeValid = /^(TP1|PB1)-/.test(clean) && clean.length > 8;
	const canJoin = isCodeValid && !(role === "player" && noDeck) && !busy && !working;
	const join = async () => {
		if (!canJoin) return;
		autoJoined.current = true;
		setBusy(true);
		await joinGame({
			code: clean,
			nickname: prepare.name,
			role: role,
			deckId: role === "player" ? prepare.deckId : null,
			list: role === "player" ? prepare.list : null,
			format: prepare.format,
		});
		setBusy(false);
	};

	// Only once: join by the invitation or create to invite, as soon as the deck is ready.
	const ready = prepare.ready && !busy && !working;
	useEffect(() => {
		if (autoJoined.current || !ready || noDeck) return;
		if (fromInvite && isCodeValid) {
			autoJoined.current = true;
			void join();
		} else if (inviteTo && !fromInvite) {
			autoJoined.current = true;
			void create();
		}
	});

	return (
		<DialogBody>
			{(fromInvite || inviteTo) && noDeck && (
				<p className="mb-2.5 rounded-lg border border-amber-500/60 p-2 text-xs">
					{fromInvite
						? t("Choose a deck in the list to join the game.")
						: t("Choose a deck in the list to create the game and invite {nickname}.", {
								nickname: invitedFriend ? friendName(invitedFriend) : "",
							})}
				</p>
			)}
			<div className="grid grid-cols-1 gap-2.5 min-[640px]:grid-cols-2">
				<section className="flex flex-col gap-2.5 rounded-lg border bg-card/40 p-2.5">
					<h3 className="flex items-center gap-1.5 text-xs font-semibold">
						<Icon icon="game-icons:crown" className="size-3.5 text-primary" />
						{t("Create a game")}
						<TapHelp help={codeHelp}>
							<span role="img" aria-label={codeHelp} className="text-muted-foreground">
								<Icon icon="lucide:info" className="size-3.5" />
							</span>
						</TapHelp>
					</h3>
					<p className="text-xs text-muted-foreground">
						{prepare.deckName
							? t("You play with “{deck}”. Give the code to the others.", {
									deck: deckName(prepare.deckName),
								})
							: t("Choose a deck in the list first.")}
					</p>
					<Button className="mt-auto" disabled={noDeck || busy || working} onClick={create}>
						{busy && !working ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icon icon="lucide:play" className="size-4" />
						)}
						{t("Create game")}
					</Button>
				</section>
				<section className="flex flex-col gap-2.5 rounded-lg border bg-card/40 p-2.5">
					<h3 className="flex items-center gap-1.5 text-xs font-semibold">
						<Icon icon="lucide:users" className="size-3.5 text-primary" />
						{t("Join with a code")}
					</h3>
					<Input
						value={code}
						onChange={(e) => setCode(e.target.value)}
						onKeyDown={(e) => {
							if (e.key === "Enter") {
								e.preventDefault();
								void join();
							}
						}}
						placeholder="TP1-…"
						aria-label={t("Game code")}
						className="h-7 font-mono text-xs"
						spellCheck={false}
						autoCapitalize="none"
						autoCorrect="off"
					/>
					{code.trim() !== "" && !isCodeValid && (
						<p className="text-[11px] text-amber-700 dark:text-amber-400">
							{t("A code starts with “TP1-”: paste all of it, just as you got it.")}
						</p>
					)}
					<SelectField<RoomRole>
						value={role}
						onChange={setRole}
						options={[
							{ value: "player", label: t("Play") },
							{ value: "spectator", label: t("Just watch") },
						]}
					/>
					<Button className="mt-auto" disabled={!canJoin} onClick={join}>
						{working || busy ? (
							<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
						) : (
							<Icon icon="lucide:plug" className="size-4" />
						)}
						{t("Join")}
					</Button>
				</section>
			</div>
		</DialogBody>
	);
}

function WaitingRoom({ prepare }: { prepare: Preparation }) {
	const { t } = useLang();
	const deckName = useDeckName();
	const netRole = useNet((s) => s.role);
	const code = useNet((s) => s.code);
	const room = useNet((s) => s.room);
	const working = useTableBusy();
	const [copied, setCopied] = useState<"code" | "link" | null>(null);
	const isHost = netRole === "host";
	// The host only says which deck they are seen with (it is prepared on start); a
	// guest prepares it and sends it to the host.
	const applyDeck = useCallback(
		(e: AppliedChoice) => {
			if (isHost) void changeHostDeck(e.deckId);
			else void changeGuestDeck(e.deckId, e.list, e.format);
		},
		[isHost],
	);

	// What the host decides: seats (themselves first), teams and settings.
	const [settings, setSettings] = useState<LocalSettings>({
		...DEFAULT_LOCAL_SETTINGS,
		format: prepare.format,
		steps: useUi.getState().table.phases,
		drawAtStart: prepare.options.assists.drawAtStart,
		combat: useUi.getState().table.combat,
		sharedTax: useUi.getState().table.sharedTax,
		unidentified: useUi.getState().table.unidentified,
	});
	// Over the network the others' battlefield is closed by default (see `Options`).
	const [protectedBattlefield, setProtectedBattlefield] = useState(true);
	const [ids, setIds] = useState<number[]>([HOST_ID]);
	const currentIds = useRef(ids);
	const [teams, setTeams] = useState<Record<number, number | null>>({});
	const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));

	// Newcomers sit at the end; those who leave get up.
	useEffect(() => {
		const r = syncSeats(currentIds.current, seatedIds(room));
		if (sameOrder(currentIds.current, r.ids)) return;
		currentIds.current = r.ids;
		setIds(r.ids);
		if (r.removed.length) {
			setSettings((a) => r.removed.reduce((x, i) => settingsAfterRemove(x, i), a));
		}
	}, [room]);

	const reorder = (order: number[]) => {
		const next = applyOrder(currentIds.current, order);
		currentIds.current = next;
		setIds(next);
		setSettings((a) => settingsAfterReorder(a, order));
	};
	const onRelease = (e: DragEndEvent) => {
		const from = Number(e.active.id);
		const a = e.over ? Number(e.over.id) : from;
		// The host stays in the first seat.
		if (from === 0 || a === 0 || from === a) return;
		reorder(orderAfterMove(ids.length, from, a));
	};

	const canShare = useCanShare();
	// The web link (opens the app or leads to downloading it) goes without the host's IPs.
	const link = async () => (code ? call("deep_link_invitation", { code: code }) : null);
	const copy = async (what: "code" | "link") => {
		const text = what === "code" ? code : await link().catch(() => null);
		if (!text || !(await copyText(text))) return;
		setCopied(what);
		window.setTimeout(() => setCopied(null), 1500);
	};
	const share = async () => {
		const text = (await link().catch(() => null)) ?? code;
		if (text) await shareText(text);
	};

	const nameOf = (id: number) =>
		id === HOST_ID
			? prepare.name.trim() || t("Host")
			: room.find((j) => j.id === id)?.nickname || t("Player");
	const seats: LocalSeat[] = ids.map((id) => ({
		name: nameOf(id),
		deckId: id === HOST_ID ? (prepare.deckId ?? "") : "",
		team: teams[id] ?? null,
		list: id === HOST_ID ? (prepare.list ?? undefined) : undefined,
	}));
	const seatName = (i: number) => seats[i]?.name || `${t("Player")} ${i + 1}`;
	const problem = teamsProblem(seats, settings.mode);
	const byTeams = settings.mode === "teams";

	const changeSettings = (c: Partial<LocalSettings>) => setSettings((a) => ({ ...a, ...c }));

	const start = () => {
		const config = buildConfig(
			seats,
			settings,
			(n) => t("Team {n}", { n }),
			t("Against the archenemy"),
		);
		// Without teams, the options chosen when preparing the table apply.
		const base = settings.mode === "none" ? prepare.options : config.options;
		if (base) {
			config.options = {
				...base,
				assists: { ...base.assists, drawAtStart: settings.drawAtStart },
				othersBattlefieldProtected: protectedBattlefield,
			};
		}
		void startNetGame(config, ids.slice(1));
	};

	const withDeck = room.filter((j) => j.role === "player" && j.deck).length;
	const seatedNow = new Set(ids);
	const apart = room.filter((j) => !seatedNow.has(j.id));
	/** The code, who is there and with which deck. */
	const people = (
		<>
			{isHost && code && (
				<div className="flex flex-col gap-1.5">
					<span className="text-xs font-medium landscape:[[data-form-factor=phone]_&]:sr-only">
						{t("Game code")}
					</span>
					<div className="flex items-start gap-1.5">
						<code className="max-h-24 flex-1 landscape:[[data-form-factor=phone]_&]:max-h-10 overflow-hidden rounded-md border bg-muted/40 p-1.5 font-mono text-[10px] break-all select-text">
							{code}
						</code>
						<Button size="sm" variant="outline" onClick={() => void copy("code")}>
							{copied === "code" ? (
								<Icon icon="lucide:check" className="size-3.5" />
							) : (
								<Icon icon="lucide:copy" className="size-3.5" />
							)}
							{copied === "code" ? t("Copied") : t("Copy")}
						</Button>
						{canShare ? (
							// Android's app chooser: the link, to send it by messaging.
							<Button size="sm" onClick={() => void share()}>
								<Icon icon="lucide:share-2" className="size-3.5" />
								{t("Share")}
							</Button>
						) : (
							<Button size="sm" variant="outline" onClick={() => void copy("link")}>
								{copied === "link" ? (
									<Icon icon="lucide:check" className="size-3.5" />
								) : (
									<Icon icon="lucide:link" className="size-3.5" />
								)}
								{copied === "link" ? t("Copied") : t("Copy link")}
							</Button>
						)}
					</div>
				</div>
			)}
			{isHost && code && <InviteFriends code={code} />}
			<RoomChoice
				prepare={prepare}
				plays={netRole !== "spectator"}
				playsMissing={isHost ? settings.unidentified : null}
				onAllow={() => setSettings((a) => ({ ...a, unidentified: true }))}
				toName={changeNickname}
				apply={applyDeck}
			/>
			<div className="flex flex-col gap-1.5">
				<span className="text-xs font-medium">{t("In the lobby")}</span>
				{isHost ? (
					<DndContext sensors={sensors} onDragEnd={onRelease}>
						<ul className="flex flex-col gap-1">
							{ids.map((id, i) => {
								const row = room.find((j) => j.id === id);
								const detail = deckName(
									id === HOST_ID ? (prepare.deckName ?? "") : (row?.deck ?? ""),
								);
								const content = (
									<>
										<span
											className="size-2.5 shrink-0 rounded-full"
											style={{ background: PLAYER_COLORS[i % PLAYER_COLORS.length] }}
										/>
										<span className="truncate text-xs font-medium">{nameOf(id)}</span>
										{id === HOST_ID && (
											<Icon icon="game-icons:crown" className="size-3.5 text-amber-500" />
										)}
										<span className="ml-auto truncate text-[11px] text-muted-foreground">
											{detail}
										</span>
										{byTeams && (
											<TeamSelector
												team={teams[id] ?? null}
												onChange={(e) => setTeams((x) => ({ ...x, [id]: e }))}
											/>
										)}
									</>
								);
								return id === HOST_ID ? (
									<li
										key={id}
										className="flex items-center gap-2.5 rounded-md border bg-card px-2.5 py-1.5 pl-9"
									>
										{content}
									</li>
								) : (
									<li key={id}>
										<SortableRow
											i={i}
											label={t("Move {player}", { player: nameOf(id) })}
											onMove={seatButtons(ids.length, i, reorder, 1)}
										>
											<div className="flex min-w-0 flex-1 items-center gap-2.5 rounded-md border bg-card px-2.5 py-1.5">
												{content}
											</div>
										</SortableRow>
									</li>
								);
							})}
						</ul>
					</DndContext>
				) : (
					<ul className="flex flex-col gap-1">
						{room.map((j, i) => (
							<RoomRow
								key={`${i}-${j.nickname}`}
								name={j.nickname || t("Player")}
								detail={
									j.role === "spectator"
										? t("Watching")
										: j.deck
											? deckName(j.deck)
											: t("Preparing their deck…")
								}
								color={j.role === "player" ? PLAYER_COLORS[i % PLAYER_COLORS.length] : null}
								// The host goes first.
								icon={
									i === 0 ? (
										<Icon icon="game-icons:crown" className="size-3.5 text-amber-500" />
									) : j.role === "spectator" ? (
										<Icon icon="lucide:eye" className="size-3.5" />
									) : null
								}
							/>
						))}
					</ul>
				)}
				{isHost && apart.length > 0 && (
					<ul className="flex flex-col gap-1">
						{apart.map((j) => (
							<RoomRow
								key={j.id}
								name={j.nickname || t("Player")}
								detail={
									j.role === "spectator"
										? t("Watching")
										: j.deck
											? deckName(j.deck)
											: t("Preparing their deck…")
								}
								color={null}
								icon={
									j.role === "spectator" ? <Icon icon="lucide:eye" className="size-3.5" /> : null
								}
							/>
						))}
					</ul>
				)}
				{room.length <= 1 && (
					<p className="p-2.5 text-center text-xs text-muted-foreground">
						{t("Nobody has arrived yet.")}
					</p>
				)}
			</div>
		</>
	);
	return (
		<div className="flex min-h-0 flex-1 flex-col gap-2.5">
			{isHost ? (
				<SectionTabs
					inDialog
					sections={[
						{
							id: "players",
							label: t("Players"),
							content: (
								<>
									{people}
									{ids.length > 2 && (
										<div className="flex items-center gap-2">
											<Button
												size="sm"
												variant="outline"
												onClick={() =>
													reorder([0, ...randomOrder(ids.length - 1).map((i) => i + 1)])
												}
											>
												<Icon icon="lucide:shuffle" className="size-3.5" />
												{t("Shuffle the seats")}
											</Button>
											<span className="text-[11px] text-muted-foreground">
												{t("You, the host, keep the first seat.")}
											</span>
										</div>
									)}
									<TeamSettings
										settings={settings}
										onChange={changeSettings}
										seats={ids.length}
										seatName={seatName}
									/>
									<StartingPlayerRow
										settings={settings}
										onChange={changeSettings}
										seats={ids.length}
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
									<GameRules
										settings={settings}
										onChange={changeSettings}
										format={prepare.format}
									/>
									<SwitchRow
										label={t("Protect other players' battlefields")}
										help={t(
											"On the battlefield you only touch what you control; take someone else's with “Take control”. Graveyard, exile and stack stay open.",
										)}
										value={protectedBattlefield}
										onChange={setProtectedBattlefield}
									/>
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
			) : (
				<DialogBody>
					<div className="flex flex-col gap-2.5 p-1">{people}</div>
				</DialogBody>
			)}
			{/* On the phone sideways, notice and buttons in one row: height is for the settings. */}
			<div className="flex flex-col gap-2.5 landscape:[[data-form-factor=phone]_&]:flex-row landscape:[[data-form-factor=phone]_&]:items-center">
				{isHost && problem ? (
					// Here and not among the settings: it says why it cannot start from any tab.
					<div className="min-w-0 flex-1">
						<TeamsWarning seats={seats} mode={settings.mode} />
					</div>
				) : isHost ? (
					<p className="min-w-0 flex-1 text-[11px] text-muted-foreground">
						{t(
							"Whoever hasn't sent their deck when the game starts is left out; spectators keep watching.",
						)}
					</p>
				) : (
					<p className="flex min-w-0 flex-1 items-center gap-1.5 text-xs text-muted-foreground">
						<Icon icon="lucide:loader-2" className="size-3.5 animate-spin" />
						{t("Waiting for the host to start…")}
					</p>
				)}
				<div className="flex shrink-0 flex-wrap justify-end gap-2.5">
					<Button variant="outline" onClick={() => void leaveNet()}>
						<Icon icon="lucide:log-out" className="size-4" />
						{isHost ? t("Close the game") : t("Exit")}
					</Button>
					{isHost && (
						<Button
							disabled={!prepare.deckId || prepare.withoutList || working || problem !== null}
							onClick={start}
						>
							{working ? (
								<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
							) : (
								<Icon icon="lucide:play" className="size-4" />
							)}
							{withDeck <= 1 ? t("Start (just you)") : t("Start ({n} players)", { n: withDeck })}
						</Button>
					)}
				</div>
			</div>
		</div>
	);
}

function RoomRow({
	name,
	detail,
	color,
	icon,
}: {
	name: string;
	detail: string;
	color: string | null;
	icon: React.ReactNode;
}) {
	return (
		<li className="flex items-center gap-2.5 rounded-md border bg-card px-2.5 py-1.5">
			<span
				className="size-2.5 shrink-0 rounded-full"
				style={{ background: color ?? "var(--muted-foreground)" }}
			/>
			<span className="truncate text-xs font-medium">{name}</span>
			{icon}
			<span className="ml-auto truncate text-[11px] text-muted-foreground">{detail}</span>
		</li>
	);
}

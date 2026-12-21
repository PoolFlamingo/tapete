import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { CardId } from "@/bindings/CardId";
import type { CardRules } from "@/bindings/CardRules";
import type { PtRow } from "@/bindings/PtRow";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, Row, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { WithTooltip } from "@/components/ui/with-tooltip";
import { call } from "@/lib/ipc";
import { localeOf } from "@/lib/languages";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { useUi } from "@/stores/ui-store";
import { perform } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { CARD_COUNTERS, LABEL_COLORS, OTHER_COUNTERS, PT_COUNTERS } from "../colors";
import {
	counterName,
	isTemporary,
	MANA_COUNTERS,
	rememberCustom,
	toggleFavorite,
	typedKind,
	withTemporary,
} from "../counters";
import { givesOfCounter } from "../linked/logic";
import { link, pickSource } from "../linked/operations";
import { type TableDialog, useScreen } from "../screen";
import { prettyKey, SHORTCUTS } from "../shortcuts";

const close = () => useScreen.getState().open(null);

/** Asks for a number (mill N, draw N, damage…). */
export function NumberDialog({ d }: { d: Extract<TableDialog, { kind: "number" }> }) {
	const { t } = useLang();
	const [text, setText] = useState(String(d.initial));
	const n = Number.parseInt(text, 10);
	const valid = Number.isFinite(n) && n !== 0 && Math.abs(n) <= 1000;
	const ok = () => {
		if (!valid) return;
		close();
		d.run(n);
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-xs" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{d.title}</DialogTitle>
				</DialogHeader>
				<Input
					autoFocus
					inputMode="numeric"
					value={text}
					onChange={(e) => setText(e.target.value)}
					onKeyDown={(e) => e.key === "Enter" && ok()}
					onFocus={(e) => e.currentTarget.select()}
					className="text-center text-lg"
				/>
				<DialogFooter>
					<Button variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button onClick={ok} disabled={!valid}>
						{t("OK##accept")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** Asks for a text (ability to the stack). */
export function TextDialog({ d }: { d: Extract<TableDialog, { kind: "text" }> }) {
	const { t } = useLang();
	const [text, setText] = useState("");
	const ok = () => {
		if (!text.trim()) return;
		close();
		d.run(text.trim());
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md">
				<DialogHeader>
					<DialogTitle>{d.title}</DialogTitle>
				</DialogHeader>
				<Input
					autoFocus
					value={text}
					maxLength={d.max}
					onChange={(e) => setText(e.target.value)}
					onKeyDown={(e) => e.key === "Enter" && ok()}
					className="select-text"
				/>
				<DialogFooter>
					<Button variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button onClick={ok} disabled={!text.trim()}>
						{t("OK##accept")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** Add a counter: the kind (from the list or typed) and how many. */
export function CounterDialog({ d }: { d: Extract<TableDialog, { kind: "counter" }> }) {
	const { t, lang } = useLang();
	const { cards, source, temporal: initialTemporary = false } = d;
	const sourceName = useTable((s) =>
		source === undefined ? null : (s.cards[source]?.origin?.name ?? t("a card")),
	);
	// What is added (`kind`) and what is typed to search (`text`) are different
	// things: the search box starts empty and shows the whole catalog; typing there
	// also leaves a custom kind (empty: one has to be chosen), and pressing a button
	// chooses that kind without touching the search box.
	const [kind, setKind] = useState(d.draft?.kind ?? "+1/+1");
	const [text, setText] = useState("");
	const [n, setN] = useState(d.draft?.n ?? 1);
	const [temporary, setTemporary] = useState(initialTemporary);
	const custom = useUi((s) => s.table.customCounters);
	const favorites = useUi((s) => s.table.favoriteCounters);
	const setTableSettings = useUi((s) => s.setTableSettings);
	// Typed text that matches one in the catalog ("shield") is that one, not a custom one.
	const chosen = typedKind(kind, t);
	const isFavorite = chosen !== "" && favorites.includes(chosen);
	const isCustom = custom.includes(chosen);
	const ok = () => {
		close();
		// One typed by hand that is not in the catalog is remembered, temporary or not.
		const added = rememberCustom(custom, chosen);
		if (added !== custom) setTableSettings({ customCounters: added });
		// From a card: it is not a counter written on each one but an effect that goes away with it.
		if (source !== undefined) {
			void link({
				source,
				gives: givesOfCounter(chosen, n),
				to: { type: "cards", cards },
				lasts: { type: temporary ? "endOfTurn" : "whileSource" },
				condition: null,
				offer: null,
				snapshot: false,
			});
			return;
		}
		void perform({
			type: "counter",
			cards: cards,
			kind: withTemporary(chosen, temporary),
			delta: n,
		});
	};
	/** Goes to the table to choose the card it comes from, and comes back with what was written. */
	const chooseSource = () => {
		const back = (from?: CardId) =>
			useScreen.getState().open({
				kind: "counter",
				cards,
				temporal: temporary,
				...(from !== undefined && { source: from }),
				draft: { kind: chosen || "+1/+1", n },
			});
		close();
		pickSource(back);
	};
	const forget = () => {
		setTableSettings({
			customCounters: custom.filter((x) => x !== chosen),
			favoriteCounters: favorites.filter((x) => x !== chosen),
		});
		setKind("+1/+1");
		setText("");
	};
	const withName = (kinds: string[]) =>
		kinds.map((kind) => ({ kind: kind, name: counterName(kind, t) }));
	const filter = text.trim().toLowerCase();
	const sections = [
		{ title: t("Favourites"), items: withName(favorites), sorted: false },
		{ title: t("Your counters"), items: withName(custom), sorted: false },
		{ title: t("Common##usual"), items: CARD_COUNTERS, sorted: false, translate: true },
		{ title: t("Mana"), items: MANA_COUNTERS, sorted: false, translate: true },
		{
			title: t("Power and toughness"),
			items: PT_COUNTERS.map((c) => ({ kind: c, name: c })),
			sorted: false,
		},
		{ title: t("Other counters"), items: OTHER_COUNTERS, sorted: true, translate: true },
	]
		.map((section) => ({
			...section,
			items: section.items
				.map((c) => ({ kind: c.kind, name: section.translate ? t(c.name) : c.name }))
				.sort((a, b) => (section.sorted ? a.name.localeCompare(b.name, localeOf(lang)) : 0))
				.filter(
					(c) =>
						filter === "" ||
						c.kind.toLowerCase().includes(filter) ||
						c.name.toLowerCase().includes(filter),
				),
		}))
		.filter((section) => section.items.length > 0);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Add counter")}</DialogTitle>
				</DialogHeader>
				<div className="flex gap-2.5">
					<Input
						value={text}
						onChange={(e) => {
							setText(e.target.value);
							setKind(e.target.value.trim());
						}}
						maxLength={29}
						placeholder={t("Other type…")}
						className="h-8 min-w-0 flex-1 text-xs"
					/>
					<WithTooltip content={isFavorite ? t("Remove from favourites") : t("Add to favourites")}>
						<Button
							size="icon-sm"
							variant={isFavorite ? "default" : "outline"}
							disabled={!chosen}
							aria-label={isFavorite ? t("Remove from favourites") : t("Add to favourites")}
							aria-pressed={isFavorite}
							onClick={() =>
								setTableSettings({ favoriteCounters: toggleFavorite(favorites, chosen) })
							}
						>
							<Icon icon={isFavorite ? "lucide:star-off" : "lucide:star"} />
						</Button>
					</WithTooltip>
					{isCustom && (
						<WithTooltip content={t("Forget this counter")}>
							<Button
								size="icon-sm"
								variant="outline"
								aria-label={t("Forget this counter")}
								onClick={forget}
							>
								<Icon icon="lucide:trash-2" />
							</Button>
						</WithTooltip>
					)}
					<NumberField value={n} onChange={(v) => setN(v ?? 0)} step={1} ariaLabel={t("Amount")} />
				</div>
				<SwitchRow
					label={t("Temporary")}
					help={t("Lost at the end of the turn.")}
					value={temporary}
					onChange={setTemporary}
				/>
				<Row
					label={t("Comes from a card")}
					help={t("It goes away by itself when that card leaves, and you can remove it before.")}
				>
					{sourceName !== null && (
						<Button
							size="icon-sm"
							variant="ghost"
							aria-label={t("Unlink")}
							onClick={() =>
								useScreen.getState().open({
									kind: "counter",
									cards,
									temporal: temporary,
									draft: { kind: chosen || "+1/+1", n },
								})
							}
						>
							<Icon icon="lucide:x" />
						</Button>
					)}
					<Button
						size="sm"
						variant={sourceName === null ? "outline" : "default"}
						className="max-w-48 min-w-0"
						onClick={chooseSource}
					>
						<Icon icon="lucide:link-2" />
						<span className="truncate">{sourceName ?? t("Choose…")}</span>
					</Button>
				</Row>
				<ScrollArea viewportClassName="max-h-[40vh]">
					<div className="flex flex-col gap-2.5 p-1">
						{sections.map((section) => (
							<div key={section.title} className="flex flex-col gap-1.5">
								<span className="text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
									{section.title}
								</span>
								<div className="flex flex-wrap gap-1.5">
									{section.items.map((c) => (
										<Button
											key={c.kind}
											size="sm"
											variant={chosen === c.kind ? "default" : "outline"}
											onClick={() => setKind(c.kind)}
										>
											{c.name}
										</Button>
									))}
								</div>
							</div>
						))}
					</div>
				</ScrollArea>
				<DialogFooter>
					<Button variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button onClick={ok} disabled={!chosen || n === 0}>
						{t("Add")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

type CounterRow = { kind: string; n: number; key: boolean };

/**
 * **Edit a card's counters** without removing and adding them again: change the
 * amount (with the buttons or by typing it), remove them, and turn them from
 * permanent into temporary (lost at the end of the turn) and back. They appear
 * in two groups; the keyword ones have no amount.
 */
export function EditCountersDialog({ card }: { card: CardId }) {
	const { t } = useLang();
	const c = useTable((s) => s.cards[card]);
	useEffect(() => {
		if (!c) close();
	}, [c]);
	if (!c) return null;
	const rows: CounterRow[] = [
		...Object.entries(c.counters).map(([kind, n]) => ({ kind, n, key: false })),
		...c.keywords.map((kind) => ({ kind, n: 1, key: true })),
	];
	const groups = [
		{ title: t("Permanent counters"), temporal: false },
		{ title: t("Temporary counters"), temporal: true },
	]
		.map((g) => ({ ...g, rows: rows.filter((f) => isTemporary(f.kind) === g.temporal) }))
		.filter((g) => g.rows.length > 0);
	const add = (kind: string, delta: number) =>
		perform({ type: "counter", cards: [card], kind: kind, delta });
	const setCount = (kind: string, value: number) =>
		perform({ type: "setCounter", card: card, kind: kind, value: value });
	const key = (word: string, on: boolean) =>
		perform({ type: "keywordCounter", cards: [card], keyword: word, value: on });
	// The new one is set before removing the old one: if something fails, nothing is lost.
	const toggle = async (f: CounterRow) => {
		const next = withTemporary(f.kind, !isTemporary(f.kind));
		if (f.key) {
			if (await key(next, true)) await key(f.kind, false);
		} else if (await add(next, f.n)) {
			await setCount(f.kind, 0);
		}
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Edit counters")}</DialogTitle>
					<DialogDescription>{c.origin?.name}</DialogDescription>
				</DialogHeader>
				<ScrollArea viewportClassName="max-h-[55vh]">
					<div className="flex flex-col gap-3 p-1">
						{groups.length === 0 && (
							<p className="text-xs text-muted-foreground">{t("This card has no counters.")}</p>
						)}
						{groups.map((g) => (
							<div key={g.title} className="flex flex-col gap-1.5">
								<span className="flex items-center gap-1 text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
									{g.temporal && <Icon icon="lucide:clock" className="size-3" />}
									{g.title}
								</span>
								{g.rows.map((f) => (
									<div key={`${f.key}${f.kind}`} className="flex items-center gap-1.5">
										<span className="min-w-0 flex-1 truncate text-xs">
											{counterName(f.kind, t)}
										</span>
										{!f.key && (
											<>
												<Button
													size="icon-sm"
													variant="outline"
													aria-label={t("Remove one")}
													onClick={() => void add(f.kind, -1)}
												>
													<Icon icon="lucide:minus" />
												</Button>
												<NumberField
													value={f.n}
													onChange={(v) => void setCount(f.kind, v ?? 0)}
													min={-1_000_000}
													max={1_000_000}
													step={1}
													width="w-16"
													ariaLabel={t("Amount")}
												/>
												<Button
													size="icon-sm"
													variant="outline"
													aria-label={t("Add one")}
													onClick={() => void add(f.kind, 1)}
												>
													<Icon icon="lucide:plus" />
												</Button>
											</>
										)}
										<WithTooltip
											content={
												g.temporal
													? t("Make it permanent")
													: t("Make it temporary (lost at the end of the turn)")
											}
										>
											<Button
												size="icon-sm"
												variant={g.temporal ? "default" : "outline"}
												aria-label={g.temporal ? t("Make it permanent") : t("Make it temporary")}
												onClick={() => void toggle(f)}
											>
												<Icon icon="lucide:clock" />
											</Button>
										</WithTooltip>
										<Button
											size="icon-sm"
											variant="outline"
											aria-label={t("Remove")}
											onClick={() => void (f.key ? key(f.kind, false) : setCount(f.kind, 0))}
										>
											<Icon icon="lucide:trash-2" />
										</Button>
									</div>
								))}
							</div>
						))}
					</div>
				</ScrollArea>
				<DialogFooter>
					<Button onClick={close}>{t("Close")}</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** The power and toughness rows of a card (`capturas/playgroup`, §2.2). */
export function PtDialog({ card }: { card: CardId }) {
	const { t } = useLang();
	const c = useTable((s) => s.cards[card]);
	if (!c) return null;
	const row = (name: string, f: PtRow, value: [number, number] | null, isNull: boolean) => (
		<EditablePtRow
			key={f}
			name={name}
			value={value}
			isNull={isNull}
			onChange={(v) => void perform({ type: "pt", card: card, row: f, value: v })}
		/>
	);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Power and toughness")}</DialogTitle>
					<DialogDescription>
						{t("Printed: {power}/{toughness}", {
							power: c.origin?.info.power ?? "–",
							toughness: c.origin?.info.toughness ?? "–",
						})}
					</DialogDescription>
				</DialogHeader>
				{row(t("Other bonuses"), "others", c.pt.others, false)}
				{row(t("Until end of turn"), "untilEndOfTurn", c.pt.untilEndOfTurn, false)}
				{row(t("Set (overrides everything else)"), "fixed", c.pt.fixed, true)}
			</AdaptiveDialog>
		</Dialog>
	);
}

function EditablePtRow({
	name,
	value,
	isNull,
	onChange,
}: {
	name: string;
	value: [number, number] | null;
	isNull: boolean;
	onChange: (v: [number, number] | null) => void;
}) {
	const { t } = useLang();
	const [f, setF] = useState(String(value?.[0] ?? 0));
	const [r, setR] = useState(String(value?.[1] ?? 0));
	useEffect(() => {
		setF(String(value?.[0] ?? 0));
		setR(String(value?.[1] ?? 0));
	}, [value]);
	const apply = () => onChange([Number.parseInt(f, 10) || 0, Number.parseInt(r, 10) || 0]);
	return (
		<div className="flex items-center gap-2.5 text-xs">
			<span className="flex-1">{name}</span>
			<Input
				value={f}
				onChange={(e) => setF(e.target.value)}
				onBlur={apply}
				className="h-7 w-14 text-center"
			/>
			<span>/</span>
			<Input
				value={r}
				onChange={(e) => setR(e.target.value)}
				onBlur={apply}
				className="h-7 w-14 text-center"
			/>
			{isNull && (
				<Button size="sm" variant="ghost" onClick={() => onChange(null)} disabled={value === null}>
					{t("Remove")}
				</Button>
			)}
		</div>
	);
}

export function LabelDialog({ card }: { card: CardId }) {
	const { t } = useLang();
	const c = useTable((s) => s.cards[card]);
	const [text, setText] = useState("");
	const [color, setColor] = useState(0);
	if (!c) return null;
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Tags")}</DialogTitle>
					<DialogDescription>{t("Up to 4 per card, 20 characters at most.")}</DialogDescription>
				</DialogHeader>
				<div className="flex flex-wrap gap-1.5">
					{c.labels.map((e) => (
						<button
							key={e.text}
							type="button"
							onClick={() => void perform({ type: "label", card: card, label: e, add: false })}
							className="rounded px-1.5 py-0.5 text-[11px] text-white"
							style={{ background: LABEL_COLORS[e.color] }}
						>
							{e.text} ✕
						</button>
					))}
				</div>
				<div className="flex flex-wrap gap-1.5 p-1">
					{LABEL_COLORS.map((col, i) => (
						<button
							key={col}
							type="button"
							aria-label={col}
							onClick={() => setColor(i)}
							className={cn("size-5 rounded-full", color === i && "ring-2 ring-foreground")}
							style={{ background: col }}
						/>
					))}
				</div>
				<div className="flex gap-2.5">
					<Input
						autoFocus
						value={text}
						maxLength={20}
						onChange={(e) => setText(e.target.value)}
						onKeyDown={(e) => {
							if (e.key === "Enter" && text.trim()) {
								void perform({
									type: "label",
									card: card,
									label: { text: text.trim(), color },
									add: true,
								});
								setText("");
							}
						}}
						className="h-8 text-xs"
					/>
					<Button
						size="sm"
						disabled={!text.trim() || c.labels.length >= 4}
						onClick={() => {
							void perform({
								type: "label",
								card: card,
								label: { text: text.trim(), color },
								add: true,
							});
							setText("");
						}}
					>
						{t("Add")}
					</Button>
				</div>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** "Inspect": the card in large and its rules text. */
export function InspectDialog() {
	const { t, message: errorMessage } = useLang();
	const id = useTable((s) => s.inspection);
	const c = useTable((s) => (s.inspection !== null ? s.cards[s.inspection] : undefined));
	const [rules, setRules] = useState<CardRules | null>(null);
	useEffect(() => {
		setRules(null);
		if (id === null) return;
		call("table_card_info", { card: id })
			.then(setRules)
			.catch((e) => toast.error(errorMessage(e)));
	}, [id, errorMessage]);
	if (id === null || !c) return null;
	return (
		<Dialog open onOpenChange={(o) => !o && useTable.getState().inspect(null)}>
			<AdaptiveDialog className="sm:max-w-3xl">
				<DialogHeader>
					<DialogTitle>{c.origin?.name ?? t("Face-down card")}</DialogTitle>
				</DialogHeader>
				<div className="flex gap-2.5">
					<div className="flex shrink-0 gap-2.5">
						{(c.origin?.faces ?? [visibleFace(c)]).map((face, i) => (
							<div key={i} className="h-[350px] w-[250px] overflow-hidden rounded-card">
								<CardImage image={face} width={488} name={c.origin?.name} />
							</div>
						))}
					</div>
					<ScrollArea className="min-h-0 flex-1" viewportClassName="max-h-[350px]">
						<div className="flex flex-col gap-2.5 p-1 text-xs select-text">
							{rules?.faces.map((f) => (
								<div key={f.name} className="flex flex-col gap-1">
									<div className="flex justify-between font-semibold">
										<span>{f.name}</span>
										<span className="text-muted-foreground">{f.cost}</span>
									</div>
									<span className="text-muted-foreground">{f.kind}</span>
									{f.text && <p className="whitespace-pre-wrap">{f.text}</p>}
									{(f.power || f.loyalty) && (
										<span className="font-semibold">
											{f.loyalty ?? `${f.power}/${f.toughness}`}
										</span>
									)}
								</div>
							))}
						</div>
					</ScrollArea>
				</div>
			</AdaptiveDialog>
		</Dialog>
	);
}

const CONTEXTS = [
	["card", markForTranslation("With the mouse over a card (or selected ones)")],
	["library", markForTranslation("With the mouse over the library")],
	["table", markForTranslation("Anywhere on the table")],
] as const;

export function ShortcutsDialog() {
	const { t } = useLang();
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-2xl">
				<DialogHeader>
					<DialogTitle>{t("Keyboard shortcuts")}</DialogTitle>
					<DialogDescription>
						{t(
							"Over the library, 1 to 9 draws that many cards. Double-click a card on the battlefield to tap or untap it.",
						)}{" "}
						{t("In online games, Alt + click on a card or a player alerts everyone with a ring.")}
					</DialogDescription>
				</DialogHeader>
				<ScrollArea viewportClassName="max-h-[60vh]">
					<div className="grid grid-cols-3 gap-4 p-1 text-xs">
						{CONTEXTS.map(([c, title]) => (
							<div key={c} className="flex flex-col gap-1">
								<h4 className="font-semibold">{t(title)}</h4>
								{SHORTCUTS.filter((a) => a.context === c).map((a) => (
									<div key={a.keyName} className="flex justify-between gap-2">
										<span>{t(a.name)}</span>
										<kbd className="rounded border bg-muted px-1 font-mono text-[10px]">
											{prettyKey(a.keyName)}
										</kbd>
									</div>
								))}
							</div>
						))}
					</div>
				</ScrollArea>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** What is remembered from Settings > Table so as not to paint the ghost's life. */
export function useShowGhost() {
	return useUi((s) => s.table.ghost);
}

import { type ReactNode, useEffect, useMemo, useState } from "react";
import type { CardFilter } from "@/bindings/CardFilter";
import type { CardId } from "@/bindings/CardId";
import type { Condition } from "@/bindings/Condition";
import type { Count } from "@/bindings/Count";
import type { Lasts } from "@/bindings/Lasts";
import type { Whose } from "@/bindings/Whose";
import type { Zone } from "@/bindings/Zone";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, Row, SelectField, SwitchRow } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogBody,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { CARD_COUNTERS, OTHER_COUNTERS } from "../colors";
import { effectName, PLAYER_EFFECTS, playerEffectKind } from "../combat-names";
import { counterName } from "../counters";
import { useScreen } from "../screen";
import { actingSeat } from "../turn-control-logic";
import { AbilityPicker } from "./ability-picker";
import {
	type Draft,
	draftOf,
	durationsFor,
	effectOfDraft,
	givesOf,
	isIncomplete,
	lastsOf,
	newDraft,
	onlyNow,
	ptOfGives,
	withPt,
	withTrait,
} from "./draft";
import { Chip, Chosen, FilterButton, FilterFields, TypePicker } from "./filter-fields";
import { NO_FILTER, visibleOffers } from "./logic";
import {
	filterText,
	givesText,
	LASTS_NAMES,
	loadSubtypes,
	offerText,
	useSubtypes,
	WHOSE_NAMES,
} from "./names";
import * as op from "./operations";
import { partnerOf } from "./pairs";

const close = () => useScreen.getState().open(null);

/** Sideways on a phone, with the keyboard there is only room for the field being written. */
const HIDE_TYPING = "landscape:[[data-form-factor=phone][data-keyboard]_&]:hidden";

/** The width of the selects of the dialog: they line up. */
const W = "w-48";

/** The usual groups, by name; any other is «With a filter…». */
const GROUPS: { value: string; filter: CardFilter }[] = [
	{ value: "others", filter: { ...NO_FILTER, other: true, types: ["Creature"] } },
	{ value: "mine", filter: { ...NO_FILTER, types: ["Creature"] } },
	{ value: "opponents", filter: { ...NO_FILTER, whose: "opponents", types: ["Creature"] } },
	{ value: "all", filter: { ...NO_FILTER, whose: "all", types: ["Creature"] } },
];

const CREATURES: CardFilter = { ...NO_FILTER, types: ["Creature"] };

function useNames() {
	const { lang } = useLang();
	useSubtypes((s) => s.names);
	useEffect(() => {
		void loadSubtypes(lang);
	}, [lang]);
}

/** A counter of a card: the usual ones, the ones it already has and the rest. */
function CounterSelect({
	card,
	value,
	onChange,
}: {
	card: CardId;
	value: string;
	onChange: (kind: string) => void;
}) {
	const { t } = useLang();
	const own = useTable((s) => s.cards[card]?.counters);
	const kinds = [
		...new Set([
			...Object.keys(own ?? {}),
			...CARD_COUNTERS.map((k) => k.kind),
			...(value ? [value] : []),
			...OTHER_COUNTERS.map((k) => k.kind),
		]),
	];
	return (
		<SelectField
			value={value}
			onChange={onChange}
			width="w-36"
			ariaLabel={t("Counters")}
			options={kinds.map((k) => ({ value: k, label: counterName(k, t) }))}
		/>
	);
}

/** Power and toughness: added or set, and for each what. */
function PtFields({
	draft: d,
	source,
	onChange,
}: {
	draft: Draft;
	source: CardId;
	onChange: (d: Draft) => void;
}) {
	const { t } = useLang();
	const [filterOpen, setFilterOpen] = useState(false);
	const pt = ptOfGives(d.gives);
	const set = (x: Partial<typeof pt>) =>
		onChange({ ...d, gives: withPt(d.gives, { ...pt, ...x }) });
	const pair = (key: "each" | "plus", names: [string, string]) => (
		<>
			{([0, 1] as const).map((i) => (
				<span key={i} className="flex items-center gap-1.5 text-xs">
					{i === 1 && "/"}
					<NumberField
						value={pt[key][i]}
						onChange={(v) => {
							const next: [number, number] = [...pt[key]];
							next[i] = v ?? 0;
							set({ [key]: next });
						}}
						min={-1000}
						max={1000}
						step={1}
						width="w-12"
						ariaLabel={names[i]}
					/>
				</span>
			))}
		</>
	);
	const per = pt.per;
	const zone = per === null ? "once" : per.type === "cards" ? per.zone : per.type;
	const setZone = (z: string) => {
		const filter = per?.type === "cards" ? per.filter : CREATURES;
		const count: Count | null =
			z === "once"
				? null
				: z === "hand"
					? { type: "hand", whose: "mine" }
					: z === "counters"
						? { type: "counters", kind: "+1/+1" }
						: { type: "cards", zone: z as Zone, filter };
		setFilterOpen(false);
		const each = pt.each.some((n) => n !== 0) ? pt.each : ([1, 1] as [number, number]);
		set({ per: count, ...(count ? { each } : { plus: [0, 0] }) });
	};
	return (
		<>
			<Row label={t("Power / toughness")}>
				<SelectField
					value={pt.base ? "base" : "add"}
					onChange={(v) => set({ base: v === "base" })}
					width="w-24"
					ariaLabel={t("Power / toughness")}
					options={[
						{ value: "add", label: t("Adds##power") },
						{ value: "base", label: t("Becomes##power") },
					]}
				/>
				{pair("each", [t("Power"), t("Toughness")])}
			</Row>
			<Row label={t("For each")}>
				<SelectField
					value={zone}
					onChange={setZone}
					width={per?.type === "cards" ? "w-44" : W}
					ariaLabel={t("For each")}
					options={[
						{ value: "once", label: t("Only once") },
						{ value: "battlefield", label: t("Card on the battlefield") },
						{ value: "graveyard", label: t("Card in the graveyard") },
						{ value: "exile", label: t("Card in exile") },
						{ value: "hand", label: t("Card in hand") },
						{ value: "counters", label: t("Counter on it") },
					]}
				/>
				{per?.type === "cards" && (
					<FilterButton open={filterOpen} onClick={() => setFilterOpen(!filterOpen)} />
				)}
			</Row>
			{per?.type === "hand" && (
				<Row label={t("Whose")}>
					<SelectField
						value={per.whose}
						onChange={(whose) => set({ per: { type: "hand", whose } })}
						width={W}
						ariaLabel={t("Whose")}
						options={(["mine", "opponents", "all"] as Whose[]).map((w) => ({
							value: w,
							label: t(WHOSE_NAMES[w]),
						}))}
					/>
				</Row>
			)}
			{per?.type === "counters" && (
				<Row label={t("Counters")}>
					<CounterSelect
						card={source}
						value={per.kind}
						onChange={(kind) => set({ per: { type: "counters", kind } })}
					/>
				</Row>
			)}
			{per?.type === "cards" && (
				<>
					{filterOpen ? (
						<FilterFields
							filter={per.filter}
							noPower
							onChange={(filter) => set({ per: { ...per, filter } })}
						/>
					) : (
						<p className="truncate text-right text-[11px] text-muted-foreground">
							{filterText(per.filter, t)}
						</p>
					)}
				</>
			)}
			{per !== null && (
				<Row label={t("And besides, once")}>{pair("plus", [t("Power"), t("Toughness")])}</Row>
			)}
		</>
	);
}

/** What it does to players: the effects on combat of the combat assistance. */
function PlayerFields({ draft: d, onChange }: { draft: Draft; onChange: (d: Draft) => void }) {
	const { t } = useLang();
	const [n, setN] = useState(1);
	const count = Math.max(1, Math.round(n));
	const g = d.gives;
	const set = (playerEffects: string[]) => onChange({ ...d, gives: { ...g, playerEffects } });
	return (
		<>
			<Row label={t("Which players")}>
				<SelectField
					value={g.players}
					onChange={(players) => onChange({ ...d, gives: { ...g, players } })}
					width={W}
					ariaLabel={t("Which players")}
					options={[
						{ value: "mine", label: t("Me##player") },
						{ value: "opponents", label: t("My opponents") },
						{ value: "all", label: t("Everyone") },
					]}
				/>
			</Row>
			{g.playerEffects.length > 0 && (
				<div className="flex flex-wrap gap-1">
					{g.playerEffects.map((e) => (
						<Chosen key={e} onRemove={() => set(g.playerEffects.filter((x) => x !== e))}>
							{effectName(e, t)}
						</Chosen>
					))}
				</div>
			)}
			<div className="flex flex-wrap items-center gap-1">
				{PLAYER_EFFECTS.filter((e) => !e.numbered && !g.playerEffects.includes(e.kind)).map((e) => (
					<Chip key={e.kind} on={false} onClick={() => set([...g.playerEffects, e.kind])}>
						<span className="truncate">{t(e.name)}</span>
					</Chip>
				))}
				<NumberField
					value={n}
					onChange={(v) => setN(v ?? 1)}
					min={1}
					max={99}
					step={1}
					width="w-12"
					ariaLabel={t("Number")}
				/>
				{PLAYER_EFFECTS.filter((e) => e.numbered).map((e) => {
					const kind = playerEffectKind(e.kind, count);
					return (
						<Chip
							key={e.kind}
							on={g.playerEffects.includes(kind)}
							onClick={() => set([...g.playerEffects.filter((x) => x !== kind), kind])}
						>
							<span className="truncate">{t(e.name, { n: count })}</span>
						</Chip>
					);
				})}
			</div>
		</>
	);
}

/** «As long as…»: what has to be met for it to be in force. */
function ConditionFields({
	condition: c,
	source,
	onChange,
}: {
	condition: Condition | null;
	source: CardId;
	onChange: (c: Condition | null) => void;
}) {
	const { t } = useLang();
	const [filterOpen, setFilterOpen] = useState(false);
	const choose = (type: string) => {
		setFilterOpen(type === "atLeast");
		if (type === "always") onChange(null);
		else if (type === "atLeast") onChange({ type, n: 1, filter: CREATURES });
		else if (type === "sourceCounters") onChange({ type, n: 1, kind: "+1/+1" });
		else onChange({ type } as Condition);
	};
	const n = (value: number, set: (n: number) => void) => (
		<NumberField
			value={value}
			onChange={(v) => set(Math.max(1, v ?? 1))}
			min={1}
			max={1000}
			step={1}
			width="w-12"
			ariaLabel={t("Number")}
		/>
	);
	return (
		<>
			<Row label={t("Only")}>
				<SelectField
					value={c?.type ?? "always"}
					onChange={choose}
					width={W}
					ariaLabel={t("Only")}
					options={[
						{ value: "always", label: t("Always##condition") },
						{ value: "sourceTapped", label: t("while it is tapped") },
						{ value: "sourceUntapped", label: t("while it is untapped") },
						{ value: "myTurn", label: t("on my turn") },
						{ value: "commanderInPlay", label: t("with my commander on the battlefield") },
						{ value: "blessing", label: t("with the city's blessing") },
						{ value: "monarch", label: t("while I'm the monarch") },
						{ value: "atLeast", label: t("with so many cards…") },
						{ value: "sourceCounters", label: t("with so many counters on it…") },
					]}
				/>
			</Row>
			{c?.type === "atLeast" && (
				<>
					<Row label={t("At least")}>
						{n(c.n, (v) => onChange({ ...c, n: v }))}
						<span className="max-w-44 truncate text-xs text-muted-foreground">
							{filterText(c.filter, t)}
						</span>
						<FilterButton open={filterOpen} onClick={() => setFilterOpen(!filterOpen)} />
					</Row>
					{filterOpen && (
						<FilterFields filter={c.filter} onChange={(filter) => onChange({ ...c, filter })} />
					)}
				</>
			)}
			{c?.type === "sourceCounters" && (
				<Row label={t("At least")}>
					{n(c.n, (v) => onChange({ ...c, n: v }))}
					<CounterSelect
						card={source}
						value={c.kind}
						onChange={(kind) => onChange({ ...c, kind })}
					/>
				</Row>
			)}
		</>
	);
}

function Line({ children }: { children: ReactNode }) {
	return <div className="flex flex-col gap-1.5 border-t pt-2.5">{children}</div>;
}

/**
 * **Give an effect from a card**: what it does, to whom and until when. It is linked to the card:
 * it goes away with it (`table_engine::linked`). A row for each thing, and what a row needs opens
 * under it, so everything the texts of the cards can do fits here (`draft.ts`): an effect the
 * card already says can be the starting point.
 */
export function LinkEffectDialog({ source }: { source: CardId }) {
	const { t } = useLang();
	useNames();
	const c = useTable((s) => s.cards[source]);
	const me = useTable(actingSeat) ?? 0;
	const [d, setD] = useState<Draft>(() => newDraft(c?.attachedTo != null));
	const [filterOpen, setFilterOpen] = useState(false);
	const [textsOpen, setTextsOpen] = useState(false);
	const [reach, setReach] = useState<number | null>(null);
	const set = (x: Partial<Draft>) => setD({ ...d, ...x });

	const attachedTo = c?.attachedTo ?? null;
	const paired = useTable((s) => partnerOf(s.general?.pairs, source) !== null);
	const isHold = d.does === "exile" || d.does === "control";
	const incomplete = isIncomplete(d);
	const effect = useMemo(
		() => (isIncomplete(d) ? null : effectOfDraft(d, source, attachedTo, me)),
		[d, source, attachedTo, me],
	);

	// How many it reaches now: the engine says it (the same count it will do).
	useEffect(() => {
		if (effect === null || effect.to.type === "nobody") return setReach(null);
		let alive = true;
		const id = window.setTimeout(() => {
			void op.reachOf(effect, me).then((ids) => alive && setReach(ids.length));
		}, 120);
		return () => {
			alive = false;
			window.clearTimeout(id);
		};
	}, [effect, me]);

	useEffect(() => {
		if (!c) close();
	}, [c]);
	if (!c) return null;

	const choosesCards = isHold || (d.does === "cards" && d.to === "chosen");
	const ok = () => {
		close();
		const lasts = lastsOf(d.lasts, me);
		if (d.does === "exile" || d.does === "control") return op.holdChosen(source, d.does, lasts);
		if (choosesCards) {
			return op.giveToChosen(source, givesOf(d), lasts, null, { condition: d.condition });
		}
		if (effect) void op.apply(effect);
	};
	const preset = GROUPS.find((g) => JSON.stringify(g.filter) === JSON.stringify(d.filter));
	const to = d.to === "group" ? (preset?.value ?? "filter") : d.to;
	const setTo = (v: string) => {
		const group = GROUPS.find((g) => g.value === v);
		setFilterOpen(v === "filter");
		if (group) set({ to: "group", filter: group.filter });
		else if (v === "filter") set({ to: "group" });
		else set({ to: v as Draft["to"] });
	};
	const setDoes = (does: Draft["does"]) => {
		const next = { ...d, does };
		setD(durationsFor(next, c.tapped).includes(d.lasts) ? next : { ...next, lasts: "whileSource" });
	};
	const offers = visibleOffers(c);
	const forced = onlyNow(d);
	const attaches = attachedTo !== null || /\b(Aura|Equipment)\b/.test(c.origin?.info.kind ?? "");
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" unsavedChanges={false}>
				<DialogHeader className={HIDE_TYPING}>
					<DialogTitle>{t("Give an effect")}</DialogTitle>
					<DialogDescription className="truncate">
						{t("From {name}: it goes away with it.", { name: c.origin?.name ?? t("a card") })}
					</DialogDescription>
				</DialogHeader>
				<DialogBody>
					<div className="flex flex-col gap-2.5 p-1">
						{offers.length > 0 && (
							<div className="flex flex-col gap-1">
								<Button
									size="xs"
									variant="ghost"
									className="self-start"
									aria-expanded={textsOpen}
									onClick={() => setTextsOpen(!textsOpen)}
								>
									<Icon
										icon="lucide:chevron-right"
										className={cn("transition-transform", textsOpen && "rotate-90")}
									/>
									{t("Start from what its text says")}
								</Button>
								{textsOpen &&
									offers.map((x) => (
										<Button
											key={x.i}
											size="sm"
											variant="outline"
											className="h-auto min-h-7 min-w-0 justify-start py-1 text-left whitespace-normal"
											onClick={() => {
												setD(draftOf(x.offer));
												setTextsOpen(false);
												setFilterOpen(x.offer.chooseType);
											}}
										>
											<Icon icon="lucide:sparkles" className="shrink-0" />
											<span className="line-clamp-2 min-w-0">{offerText(x.offer, t)}</span>
										</Button>
									))}
							</div>
						)}
						<Row label={t("What it does")}>
							<SelectField
								value={d.does}
								onChange={setDoes}
								width="w-60"
								ariaLabel={t("What it does")}
								options={[
									{ value: "cards", label: t("Give something to cards") },
									{ value: "players", label: t("Change combat for players") },
									{ value: "exile", label: t("Exile cards for a while") },
									{ value: "control", label: t("Take control of cards") },
								]}
							/>
						</Row>
						{d.does === "cards" && (
							<>
								<PtFields draft={d} source={source} onChange={setD} />
								<AbilityPicker
									gives={d.gives}
									onChange={(gives) => set({ gives })}
									onTrait={(kind, on) => setD(withTrait(d, kind, on))}
								/>
								<Line>
									<Row label={t("To whom")}>
										<SelectField
											value={to}
											onChange={setTo}
											width={d.to === "group" ? "w-44" : W}
											ariaLabel={t("To whom")}
											options={[
												{ value: "others", label: t("My other creatures") },
												{ value: "mine", label: t("All my creatures") },
												{ value: "opponents", label: t("My opponents' creatures") },
												{ value: "all", label: t("Everyone's creatures") },
												{ value: "filter", label: t("With a filter…") },
												{ value: "source", label: t("Itself") },
												...(attaches
													? [{ value: "attachedTo", label: t("What it is attached to") }]
													: []),
												...(paired ? [{ value: "pair", label: t("The pair") }] : []),
												{ value: "chosen", label: t("Choose cards…") },
											]}
										/>
										{d.to === "group" && (
											<FilterButton open={filterOpen} onClick={() => setFilterOpen(!filterOpen)} />
										)}
									</Row>
									{d.to === "group" && filterOpen && (
										<FilterFields filter={d.filter} onChange={(filter) => set({ filter })} />
									)}
									{d.to === "group" && (
										<SwitchRow
											label={t("Only the ones there now")}
											help={t("The ones that enter later don't get it, as with a spell.")}
											value={d.snapshot || forced}
											disabled={forced}
											onChange={(snapshot) => set({ snapshot })}
										/>
									)}
								</Line>
							</>
						)}
						{d.does === "players" && <PlayerFields draft={d} onChange={setD} />}
						<Line>
							<Row label={t("Until when")}>
								<SelectField
									value={d.lasts}
									onChange={(lasts) => set({ lasts })}
									width={W}
									ariaLabel={t("Until when")}
									options={durationsFor(d, c.tapped).map((x: Lasts["type"]) => ({
										value: x,
										label: t(LASTS_NAMES[x]),
									}))}
								/>
							</Row>
							{!isHold && (
								<ConditionFields
									condition={d.condition}
									source={source}
									onChange={(condition) => set({ condition })}
								/>
							)}
						</Line>
					</div>
				</DialogBody>
				<p
					className={cn("line-clamp-2 min-w-0 text-[11px] text-muted-foreground", HIDE_TYPING)}
					aria-live="polite"
				>
					{!isHold && !incomplete && givesText(givesOf(d), t)}
					{!incomplete && d.does === "cards" && d.to === "group" && ` → ${filterText(d.filter, t)}`}
					{reach !== null && ` · ${t("Now: {n}", { n: reach })}`}
				</p>
				<DialogFooter className={HIDE_TYPING}>
					<Button variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button onClick={ok} disabled={!choosesCards ? effect === null : incomplete}>
						{choosesCards ? t("Choose cards…") : t("Give##effect")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** «Of the chosen type»: which one, before applying the offer. */
export function ChooseTypeDialog({ card, offer }: { card: CardId; offer: number }) {
	const { t } = useLang();
	useNames();
	const c = useTable((s) => s.cards[card]);
	const x = c && visibleOffers(c).find((o) => o.i === offer);
	useEffect(() => {
		if (!x) close();
	}, [x]);
	if (!x) return null;
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Choose a type")}</DialogTitle>
					<DialogDescription className="truncate">{c?.origin?.name}</DialogDescription>
				</DialogHeader>
				<TypePicker
					onPick={(type) => {
						close();
						op.applyOffer(card, x, type);
					}}
				/>
				<DialogFooter>
					<Button variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

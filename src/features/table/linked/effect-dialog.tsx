import { type ReactNode, useEffect, useMemo, useState } from "react";
import type { Amount } from "@/bindings/Amount";
import type { CardFilter } from "@/bindings/CardFilter";
import type { CardId } from "@/bindings/CardId";
import type { Condition } from "@/bindings/Condition";
import type { Count } from "@/bindings/Count";
import type { Gives } from "@/bindings/Gives";
import type { Lasts } from "@/bindings/Lasts";
import type { NewEffect } from "@/bindings/NewEffect";
import type { Targets } from "@/bindings/Targets";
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
import { Input } from "@/components/ui/input";
import { call } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import { useTable } from "@/stores/table-store";
import { KEYWORDS } from "../colors";
import { COMBAT_MARKS } from "../combat-names";
import { typedKind } from "../counters";
import { useScreen } from "../screen";
import { actingSeat } from "../turn-control-logic";
import {
	fixed,
	givesNothing,
	givesOfCounter,
	lastsFor,
	NO_FILTER,
	NOTHING,
	subtypesInPlay,
	visibleOffers,
} from "./logic";
import {
	COLOR_NAMES,
	filterText,
	givesText,
	LASTS_NAMES,
	loadSubtypes,
	typeName,
	useSubtypes,
} from "./names";
import * as op from "./operations";

const close = () => useScreen.getState().open(null);

/** Sideways on a phone, with the keyboard there is only room for the field being written. */
const HIDE_TYPING = "landscape:[[data-form-factor=phone][data-keyboard]_&]:hidden";

/** Whom it is for, as it is chosen: the usual ones by name, and the rest with a filter. */
type To = "others" | "mine" | "opponents" | "all" | "type" | "source" | "attached" | "chosen";

const GROUPS: Partial<Record<To, Partial<CardFilter>>> = {
	others: { other: true, types: ["Creature"] },
	mine: { types: ["Creature"] },
	opponents: { whose: "opponents", types: ["Creature"] },
	all: { whose: "all", types: ["Creature"] },
};

function Section({ title, children }: { title: string; children: ReactNode }) {
	return (
		<section className="flex flex-col gap-1.5">
			<h4 className="text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
				{title}
			</h4>
			{children}
		</section>
	);
}

function Chip({
	on,
	onClick,
	children,
}: {
	on: boolean;
	onClick: () => void;
	children: ReactNode;
}) {
	return (
		<Button
			size="sm"
			variant={on ? "default" : "outline"}
			aria-pressed={on}
			onClick={onClick}
			className="min-w-0"
		>
			{children}
		</Button>
	);
}

/** The creature types: the ones in play as buttons and, for any other, a field that searches them. */
function TypePicker({ value, onChange }: { value: string | null; onChange: (t: string) => void }) {
	const { t } = useLang();
	const cards = useTable((s) => s.cards);
	const me = useTable(actingSeat);
	const names = useSubtypes((s) => s.names);
	const [text, setText] = useState("");
	const inPlay = useMemo(() => subtypesInPlay(cards, me).slice(0, 8), [cards, me]);
	const wanted = text.trim().toLowerCase();
	const found =
		wanted === ""
			? []
			: [...names]
					.filter(
						([en, n]) => en.toLowerCase().startsWith(wanted) || n.toLowerCase().startsWith(wanted),
					)
					.slice(0, 8)
					.map(([en]) => en);
	const shown = [...new Set([...(value ? [value] : []), ...(wanted ? found : inPlay)])];
	return (
		<div className="flex flex-col gap-1.5">
			<Input
				value={text}
				onChange={(e) => setText(e.target.value)}
				placeholder={t("Search for a type…")}
				className="h-8 text-xs"
			/>
			<div className="flex flex-wrap gap-1.5">
				{shown.map((x) => (
					<Chip key={x} on={value === x} onClick={() => onChange(x)}>
						{typeName(x, t)}
					</Chip>
				))}
			</div>
		</div>
	);
}

function useNames() {
	const { lang } = useLang();
	useSubtypes((s) => s.names);
	useEffect(() => {
		void loadSubtypes(lang);
	}, [lang]);
}

/** What can be counted for «+1/+1 for each…». */
const COUNTS: { value: string; count: Count }[] = [
	{
		value: "creatures",
		count: { type: "cards", zone: "battlefield", filter: { ...NO_FILTER, types: ["Creature"] } },
	},
	{
		value: "artifacts",
		count: { type: "cards", zone: "battlefield", filter: { ...NO_FILTER, types: ["Artifact"] } },
	},
	{
		value: "enchantments",
		count: { type: "cards", zone: "battlefield", filter: { ...NO_FILTER, types: ["Enchantment"] } },
	},
	{
		value: "lands",
		count: { type: "cards", zone: "battlefield", filter: { ...NO_FILTER, types: ["Land"] } },
	},
	{ value: "hand", count: { type: "hand", whose: "mine" } },
	{
		value: "graveyard",
		count: { type: "cards", zone: "graveyard", filter: { ...NO_FILTER, types: ["Creature"] } },
	},
];

/**
 * **Give an effect from a card**: what it gives, to whom and until when; and, apart, the condition
 * and what is counted. It is linked to the card: it goes away with it (`table_engine::linked`).
 */
export function LinkEffectDialog({ source }: { source: CardId }) {
	const { t } = useLang();
	useNames();
	const c = useTable((s) => s.cards[source]);
	const me = useTable(actingSeat) ?? 0;
	const [p, setP] = useState(1);
	const [r, setR] = useState(1);
	const [traits, setTraits] = useState<string[]>([]);
	const [counter, setCounter] = useState("");
	const [losesAbilities, setLosesAbilities] = useState(false);
	const [noUntap, setNoUntap] = useState(false);
	const [asBase, setAsBase] = useState(false);
	const [to, setTo] = useState<To>(c?.attachedTo != null ? "attached" : "others");
	const [type, setType] = useState<string | null>(null);
	const [lasts, setLasts] = useState<Lasts["type"]>("whileSource");
	const [more, setMore] = useState(false);
	const [per, setPer] = useState("no");
	const [condition, setCondition] = useState("always");
	const [color, setColor] = useState("any");
	const [tokens, setTokens] = useState("any");
	const [attacking, setAttacking] = useState(false);
	const [reach, setReach] = useState<number | null>(null);

	const gives = useMemo((): Gives => {
		const count = COUNTS.find((x) => x.value === per)?.count;
		const amount = (n: number): Amount =>
			count && n !== 0 ? { type: "per", each: n, count, plus: 0 } : fixed(n);
		const kind = typedKind(counter, t);
		const extra = kind ? givesOfCounter(kind, 1) : NOTHING;
		return {
			...NOTHING,
			...(asBase
				? { base: [amount(p), amount(r)] as [Amount, Amount] }
				: p !== 0 || r !== 0
					? { power: amount(p), toughness: amount(r) }
					: {}),
			counters: extra.counters,
			traits,
			losesAbilities,
			noUntap,
		};
	}, [p, r, per, traits, counter, losesAbilities, noUntap, asBase, t]);

	const targets = useMemo((): Targets | null => {
		if (to === "chosen") return null;
		if (to === "source") return { type: "source" };
		if (to === "attached") return { type: "attachedTo" };
		const base =
			to === "type" ? (type ? { types: [type], other: true } : null) : (GROUPS[to] ?? null);
		if (base === null) return null;
		const filter: CardFilter = {
			...NO_FILTER,
			...base,
			color: color === "any" ? null : color,
			token: tokens === "any" ? null : tokens === "tokens",
			attacking,
		};
		return { type: "group", filter, except: [] };
	}, [to, type, color, tokens, attacking]);

	const effect = useMemo((): NewEffect | null => {
		if (targets === null) return null;
		const conditions: Record<string, Condition> = {
			sourceTapped: { type: "sourceTapped" },
			sourceUntapped: { type: "sourceUntapped" },
			myTurn: { type: "myTurn" },
			blessing: { type: "blessing" },
			monarch: { type: "monarch" },
			commanderInPlay: { type: "commanderInPlay" },
		};
		const until: Lasts = lasts === "untilTurnOf" ? { type: lasts, player: me } : { type: lasts };
		return {
			source,
			gives,
			to: targets,
			lasts: lastsFor(until, me),
			condition: conditions[condition] ?? null,
			offer: null,
			snapshot: false,
		};
	}, [targets, gives, lasts, condition, source, me]);

	// How many it reaches now: the engine says it (the same count it will do).
	useEffect(() => {
		if (effect === null) return setReach(null);
		let alive = true;
		const id = window.setTimeout(() => {
			call("table_effect_reach", { effect, player: me })
				.then((ids) => alive && setReach(ids.length))
				.catch(() => alive && setReach(null));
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
	const nothing = givesNothing(gives);
	const ok = () => {
		close();
		if (to === "chosen") {
			const until: Lasts = lasts === "untilTurnOf" ? { type: lasts, player: me } : { type: lasts };
			return op.giveToChosen(source, gives, until);
		}
		if (effect) void op.link(effect);
	};
	const options: { value: To; label: string }[] = [
		{ value: "others", label: t("My other creatures") },
		{ value: "mine", label: t("All my creatures") },
		{ value: "type", label: t("The others of a type…") },
		{ value: "opponents", label: t("My opponents' creatures") },
		{ value: "all", label: t("Everyone's creatures") },
		{ value: "source", label: t("Itself") },
		...(c.attachedTo !== null || /\b(Aura|Equipment)\b/.test(c.origin?.info.kind ?? "")
			? [{ value: "attached" as const, label: t("What it is attached to") }]
			: []),
		{ value: "chosen", label: t("Choose cards…") },
	];
	const durations: Lasts["type"][] = [
		"whileSource",
		...(c.tapped ? (["whileSourceTapped"] as const) : []),
		"whileControlled",
		"endOfTurn",
		"untilTurnOf",
		"manual",
	];
	const isGroup = targets?.type === "group";
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-lg" unsavedChanges={false}>
				<DialogHeader className={HIDE_TYPING}>
					<DialogTitle>{t("Give an effect")}</DialogTitle>
					<DialogDescription className="truncate">
						{t("From {name}: it goes away with it.", { name: c.origin?.name ?? t("a card") })}
					</DialogDescription>
				</DialogHeader>
				<DialogBody>
					<div className="flex flex-col gap-3.5 p-1">
						<Section title={t("What it gives")}>
							<div className="flex flex-wrap items-center gap-1.5">
								<span className="text-xs">{t("Power / toughness")}</span>
								<NumberField
									value={p}
									onChange={(v) => setP(v ?? 0)}
									min={-1000}
									max={1000}
									step={1}
									width="w-16"
									ariaLabel={t("Power")}
								/>
								<span className="text-xs">/</span>
								<NumberField
									value={r}
									onChange={(v) => setR(v ?? 0)}
									min={-1000}
									max={1000}
									step={1}
									width="w-16"
									ariaLabel={t("Toughness")}
								/>
							</div>
							<div className="flex flex-wrap gap-1.5">
								{(more ? [...KEYWORDS, ...COMBAT_MARKS] : KEYWORDS.slice(0, 17)).map((k) => (
									<Chip
										key={k.kind}
										on={traits.includes(k.kind)}
										onClick={() =>
											setTraits((v) =>
												v.includes(k.kind) ? v.filter((x) => x !== k.kind) : [...v, k.kind],
											)
										}
									>
										{t(k.name)}
									</Chip>
								))}
							</div>
							<Input
								value={counter}
								onChange={(e) => setCounter(e.target.value)}
								maxLength={29}
								placeholder={t("A counter with a name…")}
								className="h-8 text-xs"
							/>
						</Section>
						<Section title={t("To whom")}>
							<div className="flex flex-wrap gap-1.5">
								{options.map((o) => (
									<Chip key={o.value} on={to === o.value} onClick={() => setTo(o.value)}>
										{o.label}
									</Chip>
								))}
							</div>
							{to === "type" && <TypePicker value={type} onChange={setType} />}
						</Section>
						<Section title={t("Until when")}>
							<div className="flex flex-wrap gap-1.5">
								{durations.map((d) => (
									<Chip key={d} on={lasts === d} onClick={() => setLasts(d)}>
										{t(LASTS_NAMES[d])}
									</Chip>
								))}
							</div>
						</Section>
						<Button
							size="sm"
							variant="ghost"
							className="self-start"
							aria-expanded={more}
							onClick={() => setMore(!more)}
						>
							<Icon
								icon="lucide:chevron-right"
								className={cn("transition-transform", more && "rotate-90")}
							/>
							{t("More options")}
						</Button>
						{more && (
							<div className="flex flex-col gap-1.5">
								<Row
									label={t("Times")}
									help={t("The power and toughness, once for each: it changes by itself.")}
								>
									<SelectField
										value={per}
										onChange={setPer}
										width="w-44"
										ariaLabel={t("Times")}
										options={[
											{ value: "no", label: t("Only once") },
											{ value: "creatures", label: t("Each creature of mine") },
											{ value: "artifacts", label: t("Each artifact of mine") },
											{ value: "enchantments", label: t("Each enchantment of mine") },
											{ value: "lands", label: t("Each land of mine") },
											{ value: "hand", label: t("Each card in my hand") },
											{ value: "graveyard", label: t("Each creature in my graveyard") },
										]}
									/>
								</Row>
								<Row label={t("Only")}>
									<SelectField
										value={condition}
										onChange={setCondition}
										width="w-44"
										ariaLabel={t("Only")}
										options={[
											{ value: "always", label: t("Always##condition") },
											{ value: "sourceTapped", label: t("while it is tapped") },
											{ value: "sourceUntapped", label: t("while it is untapped") },
											{ value: "myTurn", label: t("on my turn") },
											{
												value: "commanderInPlay",
												label: t("with my commander on the battlefield"),
											},
											{ value: "blessing", label: t("with the city's blessing") },
											{ value: "monarch", label: t("while I'm the monarch") },
										]}
									/>
								</Row>
								<SwitchRow
									label={t("They become the base power and toughness")}
									value={asBase}
									onChange={setAsBase}
								/>
								<SwitchRow
									label={t("Loses its abilities")}
									value={losesAbilities}
									onChange={setLosesAbilities}
								/>
								<SwitchRow label={t("Doesn't untap")} value={noUntap} onChange={setNoUntap} />
								{isGroup && (
									<>
										<Row label={t("Color")}>
											<SelectField
												value={color}
												onChange={setColor}
												width="w-44"
												ariaLabel={t("Color")}
												options={[
													{ value: "any", label: t("Any##color") },
													...COLOR_NAMES.map((x) => ({ value: x.kind, label: t(x.name) })),
												]}
											/>
										</Row>
										<Row label={t("Tokens")}>
											<SelectField
												value={tokens}
												onChange={setTokens}
												width="w-44"
												ariaLabel={t("Tokens")}
												options={[
													{ value: "any", label: t("Tokens or not") },
													{ value: "tokens", label: t("tokens") },
													{ value: "cards", label: t("not tokens") },
												]}
											/>
										</Row>
										<SwitchRow
											label={t("Only the attacking ones")}
											value={attacking}
											onChange={setAttacking}
										/>
									</>
								)}
							</div>
						)}
					</div>
				</DialogBody>
				<p
					className={cn("min-w-0 truncate text-[11px] text-muted-foreground", HIDE_TYPING)}
					aria-live="polite"
				>
					{!nothing && givesText(gives, t)}
					{targets?.type === "group" && ` → ${filterText(targets.filter, t)}`}
					{reach !== null && ` · ${t("Now: {n}", { n: reach })}`}
				</p>
				<DialogFooter className={HIDE_TYPING}>
					<Button variant="outline" onClick={close}>
						{t("Cancel")}
					</Button>
					<Button onClick={ok} disabled={nothing || (to !== "chosen" && effect === null)}>
						{to === "chosen" ? t("Choose cards…") : t("Give##effect")}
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
					value={null}
					onChange={(type) => {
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

import { type ReactNode, useMemo, useState } from "react";
import type { CardFilter } from "@/bindings/CardFilter";
import type { Whose } from "@/bindings/Whose";
import { NumberField, Row, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { useFormFactor } from "@/lib/form-factor";
import { useTable } from "@/stores/table-store";
import { KEYWORDS } from "../colors";
import { COMBAT_MARKS } from "../combat-names";
import { counterName } from "../counters";
import { actingSeat } from "../turn-control-logic";
import { type FilterFlag, type TypeRule, withType } from "./draft";
import { asksPower, asksToughness, subtypesInPlay, withRange } from "./logic";
import { CARD_TYPES, COLOR_NAMES, typeName, useSubtypes, WHOSE_NAMES } from "./names";

/** A small option that is on or off. */
export function Chip({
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
			size="xs"
			variant={on ? "default" : "outline"}
			aria-pressed={on}
			onClick={onClick}
			className="min-w-0"
		>
			{children}
		</Button>
	);
}

/** Something already chosen: tapping it takes it out. */
export function Chosen({ onRemove, children }: { onRemove: () => void; children: ReactNode }) {
	return (
		<Button size="xs" variant="secondary" onClick={onRemove} className="min-w-0">
			<span className="truncate">{children}</span>
			<Icon icon="lucide:x" className="size-3 opacity-60" />
		</Button>
	);
}

/**
 * The types: the ones in play as buttons (`fixed`, before them, always there) and, for any other,
 * a field that searches them.
 */
export function TypePicker({
	fixed = [],
	not = [],
	before,
	onPick,
}: {
	fixed?: string[];
	/** The ones already chosen, shown elsewhere. */
	not?: string[];
	/** What goes in the row of the field. */
	before?: ReactNode;
	onPick: (type: string) => void;
}) {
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
			: [
					...CARD_TYPES.map((x) => [x.kind, t(x.name)] as const),
					...[...names].filter(([en]) => !CARD_TYPES.some((x) => x.kind === en)),
				]
					.filter(
						([en, n]) => en.toLowerCase().startsWith(wanted) || n.toLowerCase().startsWith(wanted),
					)
					.slice(0, 8)
					.map(([en]) => en);
	const shown = (wanted ? found : [...fixed, ...inPlay]).filter((x) => !not.includes(x));
	return (
		<div className="flex flex-col gap-1.5">
			<div className="flex items-center gap-1.5">
				{before}
				<Input
					value={text}
					onChange={(e) => setText(e.target.value)}
					placeholder={t("Search for a type…")}
					className="h-7 min-w-0 flex-1 text-xs"
				/>
			</div>
			<div className="flex flex-wrap gap-1">
				{shown.map((x) => (
					<Chip
						key={x}
						on={false}
						onClick={() => {
							setText("");
							onPick(x);
						}}
					>
						{typeName(x, t)}
					</Chip>
				))}
			</div>
		</div>
	);
}

const FLAGS: { flag: FilterFlag; name: string }[] = [
	{ flag: "other", name: markForTranslation("not itself") },
	{ flag: "attacking", name: markForTranslation("attacking") },
	{ flag: "legendary", name: markForTranslation("legendary") },
	{ flag: "commander", name: markForTranslation("commanders") },
	{ flag: "withCounter", name: markForTranslation("with a counter") },
	{ flag: "modified", name: markForTranslation("modified") },
];

const RULES: { value: TypeRule; label: string }[] = [
	{ value: "types", label: markForTranslation("All of these##types") },
	{ value: "anyType", label: markForTranslation("Any of these##types") },
	{ value: "notTypes", label: markForTranslation("None of these##types") },
];

/** What the engine can look at on a card (`combat::traits`): the rest are only a name. */
const UNREAD = new Set(["Haste", "Hexproof", "Shroud", "Ward"]);
const FILTER_KEYWORDS = [...KEYWORDS.filter((k) => !UNREAD.has(k.kind)), ...COMBAT_MARKS];

const YES_NO = { any: null, yes: true, no: false } as const;
type YesNo = keyof typeof YES_NO;
const yesNo = (v: boolean | null): YesNo => (v === null ? "any" : v ? "yes" : "no");

/**
 * **Which cards**: everything a filter can ask for, in little room. It is used for whom an effect
 * reaches, for what is counted and for «if you control…»; `noPower` where the power and
 * toughness of the cards cannot be asked; `oneBattlefield` where whose they are is already known.
 */
export function FilterFields({
	filter: f,
	onChange,
	noPower = false,
	oneBattlefield = false,
}: {
	filter: CardFilter;
	onChange: (f: CardFilter) => void;
	noPower?: boolean;
	oneBattlefield?: boolean;
}) {
	const { t } = useLang();
	const [rule, setRule] = useState<TypeRule>("types");
	const set = (x: Partial<CardFilter>) => onChange({ ...f, ...x });
	const chosen = RULES.flatMap((r) => f[r.value].map((type) => ({ type, rule: r.value })));
	return (
		<div className="flex flex-col gap-1.5 rounded-lg border bg-muted/30 p-2">
			{chosen.length > 0 && (
				<div className="flex flex-wrap gap-1">
					{chosen.map((x) => (
						<Chosen key={x.type} onRemove={() => onChange(withType(f, x.type, null))}>
							{x.rule === "notTypes"
								? t("not {type}", { type: typeName(x.type, t) })
								: x.rule === "anyType" && f.anyType[0] !== x.type
									? `/ ${typeName(x.type, t)}`
									: typeName(x.type, t)}
						</Chosen>
					))}
				</div>
			)}
			<TypePicker
				fixed={CARD_TYPES.map((x) => x.kind)}
				not={chosen.map((x) => x.type)}
				onPick={(type) => f[rule].length < 6 && onChange(withType(f, type, rule))}
				before={
					<SelectField
						value={rule}
						onChange={setRule}
						width="w-32"
						ariaLabel={t("Type")}
						options={RULES.map((r) => ({ ...r, label: t(r.label) }))}
					/>
				}
			/>
			<div className="grid grid-cols-2 gap-1.5">
				{!oneBattlefield && (
					<SelectField
						value={f.whose}
						onChange={(whose) => set({ whose })}
						width="w-full"
						ariaLabel={t("Whose")}
						options={(["mine", "opponents", "all"] as Whose[]).map((w) => ({
							value: w,
							label: t(WHOSE_NAMES[w]),
						}))}
					/>
				)}
				<SelectField
					value={f.color ?? "any"}
					onChange={(c) => set({ color: c === "any" ? null : c })}
					width="w-full"
					ariaLabel={t("Color")}
					options={[
						{ value: "any", label: t("Any color") },
						...COLOR_NAMES.map((x) => ({ value: x.kind, label: t(x.name) })),
					]}
				/>
				<SelectField
					value={yesNo(f.token)}
					onChange={(v) => set({ token: YES_NO[v] })}
					width="w-full"
					ariaLabel={t("Tokens")}
					options={[
						{ value: "any", label: t("Tokens or not") },
						{ value: "yes", label: t("tokens") },
						{ value: "no", label: t("not tokens") },
					]}
				/>
				<SelectField
					value={yesNo(f.tapped)}
					onChange={(v) => set({ tapped: YES_NO[v] })}
					width="w-full"
					ariaLabel={t("tapped")}
					options={[
						{ value: "any", label: t("Tapped or not") },
						{ value: "yes", label: t("tapped") },
						{ value: "no", label: t("untapped") },
					]}
				/>
			</div>
			<KeywordField value={f.keyword} onChange={(keyword) => set({ keyword })} />
			{!noPower && (
				<>
					<Range
						name={t("Power")}
						min={f.minPower}
						max={f.maxPower}
						labels={[t("Power, at least"), t("Power, at most")]}
						onChange={(min, max) => onChange(withRange(f, "power", min, max))}
					/>
					{asksPower(f) && asksToughness(f) && (
						<SelectField
							value={f.powerOrToughness ? "either" : "both"}
							onChange={(v) => set({ powerOrToughness: v === "either" })}
							width="w-full"
							ariaLabel={t("Power and toughness")}
							options={[
								{ value: "either", label: t("Power or toughness: one is enough") },
								{ value: "both", label: t("Power and toughness: both") },
							]}
						/>
					)}
					<Range
						name={t("Toughness")}
						min={f.minToughness ?? null}
						max={f.maxToughness ?? null}
						labels={[t("Toughness, at least"), t("Toughness, at most")]}
						onChange={(min, max) => onChange(withRange(f, "toughness", min, max))}
					/>
				</>
			)}
			<div className="flex flex-wrap gap-1">
				{FLAGS.filter((x) => !(oneBattlefield && x.flag === "other")).map((x) => (
					<Chip key={x.flag} on={f[x.flag]} onClick={() => set({ [x.flag]: !f[x.flag] })}>
						{t(x.name)}
					</Chip>
				))}
			</div>
		</div>
	);
}

const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** The ability the cards have to have already: a list to search in, not a long drop-down. */
function KeywordField({
	value,
	onChange,
}: {
	value: string | null;
	onChange: (keyword: string | null) => void;
}) {
	const { t } = useLang();
	const { touch } = useFormFactor();
	const [open, setOpen] = useState(false);
	const [text, setText] = useState("");
	const wanted = plain(text.trim());
	const shown = FILTER_KEYWORDS.map((k) => ({ kind: k.kind, name: t(k.name) }))
		.filter((k) => plain(k.name).includes(wanted) || plain(k.kind).includes(wanted))
		.sort((a, b) => a.name.localeCompare(b.name));
	const pick = (kind: string | null) => {
		onChange(kind);
		setOpen(false);
		setText("");
	};
	return (
		<>
			<Row label={t("That already have")}>
				{value !== null && <Chosen onRemove={() => pick(null)}>{counterName(value, t)}</Chosen>}
				<Button size="xs" variant="outline" aria-expanded={open} onClick={() => setOpen(!open)}>
					<Icon icon={open ? "lucide:chevron-up" : "lucide:chevron-down"} />
					{value === null ? t("Any ability") : t("Another##ability")}
				</Button>
			</Row>
			{open && (
				<div className="flex flex-col gap-1.5 rounded-md border bg-background/50 p-1.5">
					<Input
						value={text}
						onChange={(e) => setText(e.target.value)}
						// With a finger the keyboard would cover the list.
						autoFocus={!touch}
						placeholder={t("Search an ability…")}
						className="h-7 text-xs"
					/>
					<ScrollArea viewportClassName="max-h-32 landscape:[[data-form-factor=phone]_&]:max-h-24">
						<div className="flex flex-wrap gap-1 p-0.5">
							{shown.map((k) => (
								<Chip
									key={k.kind}
									on={k.kind === value}
									onClick={() => pick(k.kind === value ? null : k.kind)}
								>
									<span className="truncate">{k.name}</span>
								</Chip>
							))}
						</div>
					</ScrollArea>
				</div>
			)}
		</>
	);
}

/** From how much to how much; empty, whatever it is. */
function Range({
	name,
	min,
	max,
	labels,
	onChange,
}: {
	name: string;
	min: number | null;
	max: number | null;
	labels: [string, string];
	onChange: (min: number | null, max: number | null) => void;
}) {
	const { t } = useLang();
	const field = { min: -99, max: 999, step: 1, width: "w-11", emptyIsNull: true } as const;
	return (
		<Row label={name}>
			<span className="text-[11px] text-muted-foreground">{t("at least")}</span>
			<NumberField
				{...field}
				live
				value={min}
				onChange={(v) => onChange(v, max)}
				placeholder="–"
				ariaLabel={labels[0]}
			/>
			<span className="text-[11px] text-muted-foreground">{t("at most")}</span>
			<NumberField
				{...field}
				live
				value={max}
				onChange={(v) => onChange(min, v)}
				placeholder="–"
				ariaLabel={labels[1]}
			/>
		</Row>
	);
}

/** Opens and closes the filter of the row it is in. */
export function FilterButton({ open, onClick }: { open: boolean; onClick: () => void }) {
	const { t } = useLang();
	return (
		<Button
			size="icon-sm"
			variant={open ? "secondary" : "outline"}
			aria-label={t("Which cards")}
			aria-expanded={open}
			onClick={onClick}
		>
			<Icon icon="lucide:sliders-horizontal" />
		</Button>
	);
}

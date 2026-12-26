import { type ReactNode, useMemo, useState } from "react";
import type { CardFilter } from "@/bindings/CardFilter";
import type { Whose } from "@/bindings/Whose";
import { NumberField, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useTable } from "@/stores/table-store";
import { KEYWORDS } from "../colors";
import { COMBAT_MARKS } from "../combat-names";
import { actingSeat } from "../turn-control-logic";
import { type FilterFlag, type TypeRule, withType } from "./draft";
import { subtypesInPlay } from "./logic";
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
 * reaches, for what is counted and for «if you control…»; `noPower` where the power of the cards
 * cannot be asked.
 */
export function FilterFields({
	filter: f,
	onChange,
	noPower = false,
}: {
	filter: CardFilter;
	onChange: (f: CardFilter) => void;
	noPower?: boolean;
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
				<SelectField
					value={f.keyword ?? "any"}
					onChange={(k) => set({ keyword: k === "any" ? null : k })}
					width="w-full"
					ariaLabel={t("Ability")}
					options={[
						{ value: "any", label: t("Any ability") },
						...FILTER_KEYWORDS.map((k) => ({ value: k.kind, label: t(k.name) })),
					]}
				/>
				{!noPower && (
					<div className="flex min-w-0 items-center gap-1 text-xs">
						<span className="min-w-0 flex-1 truncate">{t("Power")}</span>
						<NumberField
							value={f.minPower}
							onChange={(minPower) => set({ minPower })}
							min={-99}
							max={999}
							step={1}
							width="w-11"
							emptyIsNull
							placeholder="≥"
							ariaLabel={t("Power, at least")}
						/>
						<NumberField
							value={f.maxPower}
							onChange={(maxPower) => set({ maxPower })}
							min={-99}
							max={999}
							step={1}
							width="w-11"
							emptyIsNull
							placeholder="≤"
							ariaLabel={t("Power, at most")}
						/>
					</div>
				)}
			</div>
			<div className="flex flex-wrap gap-1">
				{FLAGS.map((x) => (
					<Chip key={x.flag} on={f[x.flag]} onClick={() => set({ [x.flag]: !f[x.flag] })}>
						{t(x.name)}
					</Chip>
				))}
			</div>
		</div>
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

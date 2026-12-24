import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import type { CardId } from "@/bindings/CardId";
import type { PtRow } from "@/bindings/PtRow";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { sharedPtRow } from "../pt";
import { useScreen } from "../screen";

const close = () => useScreen.getState().open(null);

/**
 * The power and toughness rows of a card or of all the chosen ones at once (Bello makes 4/4 what
 * was not a creature): one row is one action, and one undo.
 */
export function PtDialog({ cards }: { cards: CardId[] }) {
	const { t } = useLang();
	// Those that are gone while it is open (a token) are left out.
	const present = useTable(
		useShallow((s) => cards.flatMap((id) => (s.cards[id] ? [s.cards[id]] : []))),
	);
	const only = present.length === 1 ? present[0] : null;
	if (present.length === 0) return null;
	const row = (name: string, f: PtRow) => (
		<EditablePtRow
			key={f}
			name={name}
			value={sharedPtRow(present, f)}
			removable={f === "fixed"}
			onChange={(value) =>
				void perform({ type: "setPt", cards: present.map((c) => c.id), row: f, value })
			}
		/>
	);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" unsavedChanges={false}>
				<DialogHeader>
					<DialogTitle>{t("Power and toughness")}</DialogTitle>
					<DialogDescription>
						{only
							? t("Printed: {power}/{toughness}", {
									power: only.origin?.info.power ?? "–",
									toughness: only.origin?.info.toughness ?? "–",
								})
							: t("For the {n} selected cards at once.", { n: present.length })}
					</DialogDescription>
				</DialogHeader>
				{row(t("Other bonuses"), "others")}
				{row(t("Until end of turn"), "untilEndOfTurn")}
				{row(t("Set (overrides everything else)"), "fixed")}
			</AdaptiveDialog>
		</Dialog>
	);
}

const NUMBER = /^[+-]?\d+$/;

/**
 * Power / toughness of a row. It is sent on leaving the row (not each field: 4/4 would go through
 * 4/0) or with Enter, and only if something was written, so passing over a row where the cards
 * differ («–») does not make them all the same.
 */
export function EditablePtRow({
	name,
	value,
	removable,
	onChange,
}: {
	name: string;
	value: [number, number] | null | "mixed";
	removable: boolean;
	onChange: (v: [number, number] | null) => void;
}) {
	const { t } = useLang();
	const [power, toughness] =
		value === null || value === "mixed" ? ["", ""] : [String(value[0]), String(value[1])];
	const [f, setF] = useState(power);
	const [r, setR] = useState(toughness);
	const [incomplete, setIncomplete] = useState(false);
	useEffect(() => {
		setF(power);
		setR(toughness);
		setIncomplete(false);
	}, [power, toughness]);
	const isNumber = (x: string) => NUMBER.test(x.trim());
	const apply = () => {
		if (f === power && r === toughness) return setIncomplete(false);
		if (!isNumber(f) || !isNumber(r)) return setIncomplete(true);
		setIncomplete(false);
		onChange([Number.parseInt(f, 10), Number.parseInt(r, 10)]);
	};
	const field = (text: string, set: (x: string) => void, label: string) => (
		<Input
			value={text}
			placeholder="–"
			aria-label={`${name}: ${label}`}
			aria-invalid={incomplete && !isNumber(text)}
			onChange={(e) => set(e.target.value)}
			onFocus={(e) => e.currentTarget.select()}
			onKeyDown={(e) => e.key === "Enter" && apply()}
			className="h-7 w-14 text-center"
		/>
	);
	return (
		<div
			className="flex items-center gap-2.5 text-xs"
			onBlur={(e) => !e.currentTarget.contains(e.relatedTarget) && apply()}
		>
			<span className="flex-1">{name}</span>
			{field(f, setF, t("Power"))}
			<span>/</span>
			{field(r, setR, t("Toughness"))}
			{removable && (
				<Button size="sm" variant="ghost" onClick={() => onChange(null)} disabled={value === null}>
					{t("Remove")}
				</Button>
			)}
		</div>
	);
}

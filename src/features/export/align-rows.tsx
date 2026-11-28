import { useState } from "react";
import type { Offset } from "@/bindings/Offset";
import type { RowOffsets } from "@/bindings/RowOffsets";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import {
	Dialog,
	DialogCuerpo,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@/components/ui/dialog";
import { useDeck } from "@/stores/deck-store";
import { OffsetPresets } from "./presets";

const ZERO: Offset = { xMm: 0, yMm: 0 };

function rowAt(list: Offset[], i: number): Offset {
	return list[i] ?? ZERO;
}

function withRow(list: Offset[], i: number, o: Offset, rows: number): Offset[] {
	const out = Array.from({ length: Math.max(rows, list.length) }, (_, k) => rowAt(list, k));
	out[i] = o;
	return out;
}

/**
 * “Align rows”: how much each row moves when printing, on the front and on the back. 🛑 The back
 * ones are given in the FRONT's frame of reference (what you see looking at the sheet against the
 * light from the front); Rust applies them before mirroring.
 */
export function AlignRows({ filas: rows }: { filas: number }) {
	const { t } = useLang();
	const offsets = useDeck((s) => s.deck?.settings.rowOffsets);
	const setSettings = useDeck((s) => s.setAjustes);
	const [measure, setMeasure] = useState(false);
	if (!offsets) return null;

	const put = (face: keyof RowOffsets, i: number, o: Offset) =>
		setSettings((s) => ({
			...s,
			rowOffsets: { ...s.rowOffsets, [face]: withRow(s.rowOffsets[face], i, o, rows) },
		}));

	const table = (face: keyof RowOffsets, title: string) => (
		<div className="flex flex-col gap-1">
			<div className="grid grid-cols-[2rem_1fr_1fr] items-center gap-1.5 text-[10px] font-semibold tracking-wider text-muted-foreground uppercase">
				<span>{title}</span>
				<span className="text-center">X</span>
				<span className="text-center">Y</span>
			</div>
			{Array.from({ length: rows }, (_, i) => {
				const o = rowAt(offsets[face], i);
				return (
					<div key={i} className="grid grid-cols-[2rem_1fr_1fr] items-center gap-1.5">
						<span className="font-mono text-[11px] text-muted-foreground">R{i + 1}</span>
						<NumberField
							valor={o.xMm}
							onChange={(v) => put(face, i, { ...o, xMm: v ?? 0 })}
							min={-20}
							max={20}
							paso={0.1}
							sufijo="mm"
							ancho="w-full"
							ariaLabel={`${title} R${i + 1} X`}
						/>
						<NumberField
							valor={o.yMm}
							onChange={(v) => put(face, i, { ...o, yMm: v ?? 0 })}
							min={-20}
							max={20}
							paso={0.1}
							sufijo="mm"
							ancho="w-full"
							ariaLabel={`${title} R${i + 1} Y`}
						/>
					</div>
				);
			})}
		</div>
	);

	return (
		<div className="flex flex-col gap-2.5">
			{table("front", t("Front"))}
			<OffsetPresets kind="frontOffsets" />
			{table("back", t("Back##card back"))}
			<OffsetPresets kind="backOffsets" />
			<div className="grid grid-cols-2 gap-1.5">
				<Button size="sm" variant="outline" onClick={() => setMeasure(true)}>
					<Icon icon="lucide:crosshair" />
					{t("Correct with measurements")}
				</Button>
				<Button
					size="sm"
					variant="ghost"
					onClick={() => setSettings((s) => ({ ...s, rowOffsets: { front: [], back: [] } }))}
				>
					<Icon icon="lucide:rotate-ccw" />
					{t("Reset")}
				</Button>
			</div>
			<CorrectFromMeasurements abierto={measure} onCerrar={() => setMeasure(false)} filas={rows} />
		</div>
	);
}

/**
 * You type what you read on the calibration sheet (how far the back cross deviates, rightwards and
 * downwards being positive) and its opposite is added to the back offset of each row.
 */
function CorrectFromMeasurements({
	abierto: isOpen,
	onCerrar: onClose,
	filas: rows,
}: {
	abierto: boolean;
	onCerrar: () => void;
	filas: number;
}) {
	const { t } = useLang();
	const [measurements, setMeasurements] = useState<Offset[]>([]);
	const apply = () => {
		useDeck.getState().setAjustes((s) => {
			const back = Array.from({ length: Math.max(rows, s.rowOffsets.back.length) }, (_, i) => {
				const a = rowAt(s.rowOffsets.back, i);
				const m = rowAt(measurements, i);
				return {
					xMm: Number((a.xMm - m.xMm).toFixed(2)),
					yMm: Number((a.yMm - m.yMm).toFixed(2)),
				};
			});
			return { ...s, rowOffsets: { ...s.rowOffsets, back } };
		});
		setMeasurements([]);
		onClose();
	};
	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && onClose()}>
			<AdaptiveDialog className="sm:max-w-sm">
				<DialogHeader>
					<DialogTitle>{t("Correct with measurements")}</DialogTitle>
					<DialogDescription>
						{t(
							"Holding the calibration sheet up to the light from the front, how far is each row's red cross off? Right and down are positive.",
						)}
					</DialogDescription>
				</DialogHeader>
				<DialogCuerpo>
					<div className="flex flex-col gap-1.5">
						{Array.from({ length: rows }, (_, i) => {
							const m = rowAt(measurements, i);
							return (
								<div key={i} className="grid grid-cols-[2rem_1fr_1fr] items-center gap-1.5">
									<span className="font-mono text-[11px] text-muted-foreground">R{i + 1}</span>
									<NumberField
										valor={m.xMm}
										onChange={(v) =>
											setMeasurements((l) => withRow(l, i, { ...m, xMm: v ?? 0 }, rows))
										}
										min={-20}
										max={20}
										sufijo="mm"
										ancho="w-full"
										ariaLabel={`R${i + 1} X`}
									/>
									<NumberField
										valor={m.yMm}
										onChange={(v) =>
											setMeasurements((l) => withRow(l, i, { ...m, yMm: v ?? 0 }, rows))
										}
										min={-20}
										max={20}
										sufijo="mm"
										ancho="w-full"
										ariaLabel={`R${i + 1} Y`}
									/>
								</div>
							);
						})}
					</div>
				</DialogCuerpo>
				<DialogFooter>
					<Button size="sm" variant="outline" onClick={onClose}>
						{t("Cancel")}
					</Button>
					<Button size="sm" onClick={apply}>
						{t("Correct the back")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

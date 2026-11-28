import { useMemo, useState } from "react";
import type { Event } from "@/bindings/Event";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, SelectField } from "@/components/fields";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { Button } from "@/components/ui/button";
import { Dialog, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { useTable } from "@/stores/table-store";
import { perform } from "../actions";
import { LiveRoll } from "../dice/en-vivo";
import { rollFrom } from "../dice/queue";
import { useStyleFor } from "../dice/result";
import { useScreen } from "../screen";

const DICE = [4, 6, 8, 10, 12, 20] as const;

/**
 * **Dice and coins** (`capturas/pablo/01.jpg`): coins (until losing, with
 * Krark's thumbs), quick rolls, N X-sided dice, d100 and the planar die. The
 * result is decided by Rust and shows here and in the log.
 */
export function RandomDialog() {
	const { t } = useLang();
	const [n, setN] = useState(2);
	const [faces, setFaces] = useState<number>(6);
	const [thumbs, setThumbs] = useState(0);
	const [untilLoss, setUntilLoss] = useState(false);
	// The last random event (with who rolled, to paint their dice).
	const last = useTable((s) => {
		for (let i = s.registro.length - 1; i >= 0; i--) {
			const ev = s.registro[i];
			const c = ev?.cambio;
			if (c && (c.tipo === "dados" || c.tipo === "monedas" || c.tipo === "dadoPlanar")) return ev;
		}
		return null;
	});
	// Rolling closes it: the roll and its result show over the table (`dice/layer.tsx`).
	const launch = (a: Parameters<typeof perform>[0]) =>
		void perform(a).then((ok) => ok && useScreen.getState().abrir(null));
	const rollDice = (dice: [number, number][]) => launch({ que: "tirarDados", dados: dice });
	return (
		<Dialog open onOpenChange={(o) => !o && useScreen.getState().abrir(null)}>
			<AdaptiveDialog className="sm:max-w-md" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Dice and coins")}</DialogTitle>
					<DialogDescription>{t("The result also appears in the game log.")}</DialogDescription>
				</DialogHeader>
				<LastRoll ultimo={last} />
				<section className="flex flex-col gap-1.5">
					<h4 className="text-xs font-semibold">{t("Coin")}</h4>
					<div className="flex flex-wrap items-center gap-2.5 text-xs">
						<Button
							size="sm"
							onClick={() =>
								launch({ que: "moneda", cuantas: 1, hastaPerder: untilLoss, pulgares: thumbs })
							}
						>
							<Icon icon="game-icons:two-coins" className="size-3.5" />
							{t("Flip the coin")}
						</Button>
						<label className="flex items-center gap-1.5">
							<Switch checked={untilLoss} onCheckedChange={setUntilLoss} />
							{t("Until you lose")}
						</label>
						<label className="flex items-center gap-1.5">
							{t("Krark's Thumbs")}
							<NumberField
								valor={thumbs}
								onChange={(v) => setThumbs(v ?? 0)}
								min={0}
								max={4}
								paso={1}
								ancho="w-14"
							/>
						</label>
					</div>
				</section>
				<section className="flex flex-col gap-1.5">
					<h4 className="text-xs font-semibold">{t("Quick rolls")}</h4>
					<div className="flex flex-wrap gap-1.5">
						{DICE.map((d) => (
							<Button key={d} size="sm" variant="outline" onClick={() => rollDice([[d, 1]])}>
								d{d}
							</Button>
						))}
						<Button size="sm" variant="outline" onClick={() => rollDice([[100, 1]])}>
							d100
						</Button>
						<Button size="sm" variant="outline" onClick={() => launch({ que: "dadoPlanar" })}>
							{t("Planar die")}
						</Button>
					</div>
				</section>
				<section className="flex items-center gap-2.5 text-xs">
					<NumberField
						valor={n}
						onChange={(v) => setN(v ?? 1)}
						min={1}
						max={100}
						paso={1}
						ancho="w-16"
						ariaLabel={t("How many dice")}
					/>
					<span>{t("dice of")}</span>
					<SelectField<string>
						valor={String(faces)}
						onChange={(v) => setFaces(Number(v))}
						opciones={[...DICE, 100].map((d) => ({ valor: String(d), etiqueta: `d${d}` }))}
						ancho="w-20"
					/>
					<Button size="sm" onClick={() => rollDice([[faces, n]])}>
						<Icon icon="game-icons:rolling-dices" className="size-3.5" />
						{t("Roll")}
					</Button>
				</section>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * The last roll, as it falls on the table (`LiveRoll`: 3D with physics and
 * shadows, the same fall as in the game because the physics goes by the seed)
 * and, underneath, what is not visible on the pieces: the sum or the face of the
 * planar die.
 */
function LastRoll({ ultimo: last }: { ultimo: Event | null }) {
	const { t } = useLang();
	const roll = useMemo(() => (last ? rollFrom(last) : null), [last]);
	const { estilo: style } = useStyleFor(roll?.actor ?? null);
	if (!roll) return null;
	const c = roll.cambio;
	const sum = c.tipo === "dados" ? c.tiradas.reduce((a, x) => a + x.valor, 0) : 0;
	return (
		<div className="flex flex-col items-center gap-1 rounded-lg bg-muted/50">
			<LiveRoll tirada={roll} estilo={style} sonido={false} className="h-40 w-full" />
			{c.tipo === "dados" && (
				<span className="pb-2 text-xs text-muted-foreground">
					{c.tiradas.length > 1 || c.tiradas.some((x) => x.caras === 100)
						? `${c.tiradas.map((x) => x.valor).join(" · ")} — ${t("Sum: {n}", { n: sum })}`
						: c.tiradas.map((x) => x.valor).join(" · ")}
				</span>
			)}
			{c.tipo === "dadoPlanar" && (
				<span className="pb-2 text-xs">
					<span className="font-semibold">
						{c.cara === "planeswalk"
							? t("Planeswalk")
							: c.cara === "caos"
								? t("Chaos")
								: t("Blank")}
					</span>
					<span className="ml-2 text-muted-foreground">
						{t("This roll cost {n}", { n: c.coste })}
					</span>
				</span>
			)}
		</div>
	);
}

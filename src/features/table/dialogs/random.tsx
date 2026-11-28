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
 * **Dados y monedas** (`capturas/pablo/01.jpg`): monedas (hasta perder, con
 * pulgares de Krark), tiradas rápidas, N dados de X, d100 y el dado
 * planar. El resultado lo decide Rust y sale aquí y en el registro.
 */
export function RandomDialog() {
	const { t } = useLang();
	const [n, setN] = useState(2);
	const [faces, setFaces] = useState<number>(6);
	const [thumbs, setThumbs] = useState(0);
	const [untilLoss, setUntilLoss] = useState(false);
	// El último evento de azar (con quién tiró, para pintar sus dados).
	const last = useTable((s) => {
		for (let i = s.registro.length - 1; i >= 0; i--) {
			const ev = s.registro[i];
			const c = ev?.cambio;
			if (c && (c.tipo === "dados" || c.tipo === "monedas" || c.tipo === "dadoPlanar")) return ev;
		}
		return null;
	});
	// Al tirar se cierra: la tirada y su resultado salen sobre la mesa (`dados/capa.tsx`).
	const launch = (a: Parameters<typeof perform>[0]) =>
		void perform(a).then((ok) => ok && useScreen.getState().abrir(null));
	const rollDice = (dice: [number, number][]) => launch({ que: "tirarDados", dados: dice });
	return (
		<Dialog open onOpenChange={(o) => !o && useScreen.getState().abrir(null)}>
			<AdaptiveDialog className="sm:max-w-md" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Dados y monedas")}</DialogTitle>
					<DialogDescription>
						{t("El resultado sale también en el registro de la partida.")}
					</DialogDescription>
				</DialogHeader>
				<LastRoll ultimo={last} />
				<section className="flex flex-col gap-1.5">
					<h4 className="text-xs font-semibold">{t("Moneda")}</h4>
					<div className="flex flex-wrap items-center gap-2.5 text-xs">
						<Button
							size="sm"
							onClick={() =>
								launch({ que: "moneda", cuantas: 1, hastaPerder: untilLoss, pulgares: thumbs })
							}
						>
							<Icon icon="game-icons:two-coins" className="size-3.5" />
							{t("Lanzar la moneda")}
						</Button>
						<label className="flex items-center gap-1.5">
							<Switch checked={untilLoss} onCheckedChange={setUntilLoss} />
							{t("Hasta perder")}
						</label>
						<label className="flex items-center gap-1.5">
							{t("Pulgares de Krark")}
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
					<h4 className="text-xs font-semibold">{t("Tiradas rápidas")}</h4>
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
							{t("Dado planar")}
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
						ariaLabel={t("Cuántos dados")}
					/>
					<span>{t("dados de")}</span>
					<SelectField<string>
						valor={String(faces)}
						onChange={(v) => setFaces(Number(v))}
						opciones={[...DICE, 100].map((d) => ({ valor: String(d), etiqueta: `d${d}` }))}
						ancho="w-20"
					/>
					<Button size="sm" onClick={() => rollDice([[faces, n]])}>
						<Icon icon="game-icons:rolling-dices" className="size-3.5" />
						{t("Tirar")}
					</Button>
				</section>
			</AdaptiveDialog>
		</Dialog>
	);
}

/**
 * La última tirada, como cae en la mesa (`TiradaEnVivo`: 3D con física y
 * sombras, la misma caída que en la partida porque la física va por la
 * semilla) y, debajo, lo que no se ve en las piezas: la suma o la cara del
 * dado planar.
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
						? `${c.tiradas.map((x) => x.valor).join(" · ")} — ${t("Suma: {n}", { n: sum })}`
						: c.tiradas.map((x) => x.valor).join(" · ")}
				</span>
			)}
			{c.tipo === "dadoPlanar" && (
				<span className="pb-2 text-xs">
					<span className="font-semibold">
						{c.cara === "planeswalk" ? t("Planeswalk") : c.cara === "caos" ? t("Caos") : t("Nada")}
					</span>
					<span className="ml-2 text-muted-foreground">
						{t("Esta tirada costaba {n}", { n: c.coste })}
					</span>
				</span>
			)}
		</div>
	);
}

import { useMemo, useState } from "react";
import type { CardId } from "@/bindings/CardId";
import type { Destination } from "@/bindings/Destination";
import type { DigMode } from "@/bindings/DigMode";
import type { DigRest } from "@/bindings/DigRest";
import type { Filter } from "@/bindings/Filter";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, Row, SelectField } from "@/components/fields";
import { useLang } from "@/components/language-provider";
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
import { Switch } from "@/components/ui/switch";
import { useTable } from "@/stores/table-store";
import { destination, perform, sharedDestination } from "../actions";
import { CardImage, visibleFace } from "../card-image";
import { enlargeHandlers } from "../enlarge";
import { useScreen } from "../screen";

type Preset = "descubrir" | "cascada" | "hasta" | "revelarN" | "jodah" | "sunbird" | "medida";

const EMPTY_FILTER: Filter = {
	noTierra: false,
	supertipo: null,
	tipo: null,
	cmc: null,
	colores: [],
	nombre: null,
};

/**
 * Lo que manda cada preset de «Revelar y lanzar» (`capturas/playgroup/64–69`):
 * la forma, el filtro, cuántas aciertos parar y a dónde va el resto.
 */
export function digPlan(
	preset: Preset,
	n: number,
	kind: string,
	stopAfter: number,
	rest: DigRest,
	custom: { noTierra: boolean; legendaria: boolean },
): { forma: DigMode; filtro: Filter; pararTras: number; resto: DigRest } {
	switch (preset) {
		case "descubrir":
			return {
				forma: { tipo: "hastaQueCoincida" },
				filtro: { ...EMPTY_FILTER, noTierra: true, cmc: ["menorOIgual", n] },
				pararTras: 1,
				resto: "abajoAlAzar",
			};
		case "cascada":
			return {
				forma: { tipo: "hastaQueCoincida" },
				filtro: { ...EMPTY_FILTER, noTierra: true, cmc: ["menor", n] },
				pararTras: 1,
				resto: "abajoAlAzar",
			};
		case "hasta":
			return {
				forma: { tipo: "hastaQueCoincida" },
				filtro: { ...EMPTY_FILTER, tipo: kind.trim() || null },
				pararTras: stopAfter,
				resto: rest,
			};
		case "revelarN":
			return { forma: { tipo: "revelarN", n }, filtro: EMPTY_FILTER, pararTras: 1, resto: rest };
		case "jodah":
			return {
				forma: { tipo: "hastaQueCoincida" },
				filtro: { ...EMPTY_FILTER, noTierra: true, supertipo: "Legendary", cmc: ["menor", n] },
				pararTras: 1,
				resto: "abajoAlAzar",
			};
		case "sunbird":
			return {
				forma: { tipo: "revelarN", n },
				filtro: EMPTY_FILTER,
				pararTras: 1,
				resto: "abajoAlAzar",
			};
		case "medida":
			return {
				forma: { tipo: "hastaQueCoincida" },
				filtro: {
					...EMPTY_FILTER,
					noTierra: custom.noTierra,
					supertipo: custom.legendaria ? "Legendary" : null,
					tipo: kind.trim() || null,
					cmc: n > 0 ? ["menorOIgual", n] : null,
				},
				pararTras: stopAfter,
				resto: rest,
			};
	}
}

type RevealDestination = "resto" | "lanzar" | "mano" | "campo";

/**
 * **Revelar y lanzar**: un solo diálogo con los presets (descubrir, cascada,
 * revelar hasta, revelar N, Jodah, Sunbird's) y la excavación a medida.
 * Primero se revela (todos lo ven); después se elige qué hace cada carta y
 * a dónde va el resto.
 */
export function RevealDialog({ presetInicial: initialPreset }: { presetInicial?: Preset }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const library = useTable((s) => s.zonas[`${me}:biblioteca`]);
	const cards = useTable((s) => s.cartas);
	const [preset, setPreset] = useState<Preset>(initialPreset ?? "descubrir");
	const [n, setN] = useState(3);
	const [kind, setKind] = useState("Creature");
	const [stopAfter, setStopAfter] = useState(1);
	const [rest, setRest] = useState<DigRest>("abajoAlAzar");
	const [custom, setCustom] = useState({ noTierra: true, legendaria: false });
	// Las veces que se repite (Apex Devastator: cascada cuatro veces) y por cuál va.
	const [times, setTimes] = useState(1);
	const [iteration, setIteration] = useState(1);
	const [revealedCards, setRevealedCards] = useState<CardId[] | null>(null);
	const [destinations, setDestinations] = useState<Record<CardId, RevealDestination>>({});
	const plan = digPlan(preset, n, kind, stopAfter, rest, custom);
	const repeatable = preset === "descubrir" || preset === "cascada" || preset === "jodah";
	const total = repeatable ? times : 1;

	// Lo revelado: lo de arriba de la biblioteca que todos ven.
	const now = useMemo(
		() =>
			(library?.visibles ?? [])
				.filter(([, id]) => cards[id]?.revelada)
				.sort(([a], [b]) => a - b)
				.map(([, id]) => id),
		[library, cards],
	);
	const close = () => useScreen.getState().abrir(null);

	const dig = () =>
		perform({
			que: "excavar",
			forma: plan.forma,
			filtro: plan.filtro,
			pararTras: plan.pararTras,
		});
	const reveal = async () => {
		setIteration(1);
		if (await dig()) setRevealedCards([]);
	};
	const list = revealedCards !== null ? now : [];
	// La que coincide (la última revelada en «hasta que»), elegida para lanzar.
	const defaultChosen = plan.forma.tipo === "hastaQueCoincida" ? list[list.length - 1] : undefined;
	const destinationOf = (id: CardId): RevealDestination =>
		destinations[id] ?? (id === defaultChosen ? "lanzar" : "resto");
	const finish = async () => {
		const picked: [CardId, Destination][] = [];
		const remaining: CardId[] = [];
		for (const id of list) {
			const d = destinationOf(id);
			if (d === "resto") remaining.push(id);
			else
				picked.push([
					id,
					d === "lanzar"
						? sharedDestination("pila")
						: d === "mano"
							? destination("mano")
							: destination("campo", { tipo: "arriba" }, me),
				]);
		}
		const ok = await perform({
			que: "resolverExcavacion",
			elegidas: picked,
			resto: remaining,
			a: plan.resto,
		});
		if (!ok) return;
		// Otra vez, con el mismo valor: lo de antes ya está abajo o en la pila.
		if (iteration < total) {
			setIteration(iteration + 1);
			setDestinations({});
			if (!(await dig())) close();
			return;
		}
		close();
	};

	const PRESETS: { valor: Preset; etiqueta: string }[] = [
		{ valor: "descubrir", etiqueta: t("Descubrir N") },
		{ valor: "cascada", etiqueta: t("Cascada (coste menor que N)") },
		{ valor: "hasta", etiqueta: t("Revelar hasta un tipo") },
		{ valor: "revelarN", etiqueta: t("Revelar N") },
		{ valor: "jodah", etiqueta: t("Jodah (legendaria, coste menor que N)") },
		{ valor: "sunbird", etiqueta: t("Sunbird's Invocation (revelar N)") },
		{ valor: "medida", etiqueta: t("A medida") },
	];

	return (
		<Dialog open onOpenChange={(o) => !o && revealedCards === null && close()}>
			<AdaptiveDialog className="sm:max-w-3xl" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Revelar y lanzar")}</DialogTitle>
					<DialogDescription>
						{revealedCards === null
							? t("Elige cómo se revela. Todos verán lo revelado.")
							: total > 1
								? t(
										"Revelación {vez} de {veces}. Elige qué haces con cada carta; el resto va abajo.",
										{
											vez: iteration,
											veces: total,
										},
									)
								: t("Elige qué haces con cada carta revelada; el resto va a su sitio.")}
					</DialogDescription>
				</DialogHeader>
				{revealedCards === null ? (
					<div className="flex flex-col gap-2.5">
						<Row etiqueta={t("Efecto")}>
							<SelectField<Preset>
								valor={preset}
								onChange={setPreset}
								opciones={PRESETS}
								ancho="w-72"
							/>
						</Row>
						{preset !== "hasta" && (
							<Row
								etiqueta={
									preset === "cascada" || preset === "jodah"
										? t("Coste de maná de la carta (N)")
										: "N"
								}
							>
								<NumberField valor={n} onChange={(v) => setN(v ?? 1)} min={0} max={30} paso={1} />
							</Row>
						)}
						{repeatable && (
							<Row etiqueta={t("Veces")}>
								<NumberField
									valor={times}
									onChange={(v) => setTimes(v ?? 1)}
									min={1}
									max={20}
									paso={1}
								/>
							</Row>
						)}
						{(preset === "hasta" || preset === "medida") && (
							<>
								<Row etiqueta={t("Tipo o subtipo (en inglés)")}>
									<Input
										value={kind}
										onChange={(e) => setKind(e.target.value)}
										className="h-7 w-48 text-xs"
									/>
								</Row>
								<Row etiqueta={t("Parar tras cuántas")}>
									<NumberField
										valor={stopAfter}
										onChange={(v) => setStopAfter(v ?? 1)}
										min={1}
										max={10}
										paso={1}
									/>
								</Row>
							</>
						)}
						{preset === "medida" && (
							<>
								<Row etiqueta={t("Que no sea tierra")}>
									<Switch
										checked={custom.noTierra}
										onCheckedChange={(v) => setCustom({ ...custom, noTierra: v })}
									/>
								</Row>
								<Row etiqueta={t("Legendaria")}>
									<Switch
										checked={custom.legendaria}
										onCheckedChange={(v) => setCustom({ ...custom, legendaria: v })}
									/>
								</Row>
							</>
						)}
						{(preset === "hasta" || preset === "revelarN" || preset === "medida") && (
							<Row etiqueta={t("El resto va")}>
								<SelectField<DigRest>
									valor={rest}
									onChange={setRest}
									opciones={[
										{ valor: "abajoAlAzar", etiqueta: t("Abajo, en orden al azar") },
										{ valor: "abajo", etiqueta: t("Abajo, en este orden") },
										{ valor: "cementerio", etiqueta: t("Al cementerio") },
										{ valor: "exilio", etiqueta: t("Al exilio") },
										{ valor: "arriba", etiqueta: t("Se queda arriba") },
									]}
								/>
							</Row>
						)}
					</div>
				) : (
					<ScrollArea viewportClassName="max-h-[55vh]">
						<div className="flex flex-wrap gap-2.5 p-1">
							{list.map((id) => {
								const c = cards[id];
								if (!c) return null;
								return (
									<div key={id} className="flex w-32 flex-col gap-1">
										<div
											className="h-[178px] overflow-hidden rounded-carta"
											{...enlargeHandlers(id)}
										>
											<CardImage imagen={visibleFace(c)} ancho={244} nombre={c.origen?.nombre} />
										</div>
										<div className="grid grid-cols-2 gap-0.5">
											{(
												[
													["lanzar", t("Lanzar")],
													["mano", t("Mano")],
													["campo", t("Campo")],
													["resto", t("Rechazar")],
												] as [RevealDestination, string][]
											).map(([d, name]) => (
												<Button
													key={d}
													size="sm"
													variant={destinationOf(id) === d ? "default" : "outline"}
													className="h-6 px-1 text-[10px]"
													onClick={() => setDestinations({ ...destinations, [id]: d })}
												>
													{name}
												</Button>
											))}
										</div>
									</div>
								);
							})}
							{list.length === 0 && (
								<p className="p-4 text-xs text-muted-foreground">{t("No se ha revelado nada.")}</p>
							)}
						</div>
					</ScrollArea>
				)}
				<DialogFooter>
					{revealedCards === null ? (
						<>
							<Button variant="outline" onClick={close}>
								{t("Cancelar")}
							</Button>
							<Button onClick={() => void reveal()}>{t("Revelar")}</Button>
						</>
					) : (
						<Button onClick={() => void finish()}>
							{iteration < total ? t("Siguiente revelación") : t("Hecho")}
						</Button>
					)}
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

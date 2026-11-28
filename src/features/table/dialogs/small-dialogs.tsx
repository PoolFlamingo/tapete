import { useEffect, useState } from "react";
import { toast } from "sonner";
import type { CardId } from "@/bindings/CardId";
import type { CardRules } from "@/bindings/CardRules";
import type { PtRow } from "@/bindings/PtRow";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { NumberField, SwitchRow } from "@/components/fields";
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
import { type TableDialog, useScreen } from "../screen";
import { prettyKey, SHORTCUTS } from "../shortcuts";

const close = () => useScreen.getState().abrir(null);

/** Pide un número (moler N, robar N, daño…). */
export function NumberDialog({ d }: { d: Extract<TableDialog, { tipo: "numero" }> }) {
	const { t } = useLang();
	const [text, setText] = useState(String(d.inicial));
	const n = Number.parseInt(text, 10);
	const valid = Number.isFinite(n) && n !== 0 && Math.abs(n) <= 1000;
	const ok = () => {
		if (!valid) return;
		close();
		d.hacer(n);
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-xs" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{d.titulo}</DialogTitle>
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
						{t("Cancelar")}
					</Button>
					<Button onClick={ok} disabled={!valid}>
						{t("Aceptar")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** Pide un texto (habilidad a la pila). */
export function TextDialog({ d }: { d: Extract<TableDialog, { tipo: "texto" }> }) {
	const { t } = useLang();
	const [text, setText] = useState("");
	const ok = () => {
		if (!text.trim()) return;
		close();
		d.hacer(text.trim());
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md">
				<DialogHeader>
					<DialogTitle>{d.titulo}</DialogTitle>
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
						{t("Cancelar")}
					</Button>
					<Button onClick={ok} disabled={!text.trim()}>
						{t("Aceptar")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** Añadir un contador: el tipo (de la lista o escrito) y cuántos. */
export function CounterDialog({
	cartas: cards,
	temporal: initialTemporary = false,
}: {
	cartas: CardId[];
	temporal?: boolean;
}) {
	const { t, lang } = useLang();
	// Lo que se añade (`tipo`) y lo que se escribe para buscar (`texto`) son cosas
	// distintas: el buscador empieza vacío y enseña todo el catálogo; escribir
	// ahí también deja un tipo propio (vacío: hay que elegir uno), y pulsar un
	// botón elige ese tipo sin tocar el buscador.
	const [kind, setKind] = useState("+1/+1");
	const [text, setText] = useState("");
	const [n, setN] = useState(1);
	const [temporary, setTemporary] = useState(initialTemporary);
	const custom = useUi((s) => s.mesa.contadoresPropios);
	const favorites = useUi((s) => s.mesa.contadoresFavoritos);
	const setTableSettings = useUi((s) => s.setMesa);
	// Lo escrito que coincide con uno del catálogo («escudo») es ese, no uno propio.
	const chosen = typedKind(kind, t);
	const isFavorite = chosen !== "" && favorites.includes(chosen);
	const isCustom = custom.includes(chosen);
	const ok = () => {
		close();
		// Uno escrito a mano que no es del catálogo se recuerda, temporal o no.
		const added = rememberCustom(custom, chosen);
		if (added !== custom) setTableSettings({ contadoresPropios: added });
		void perform({
			que: "contador",
			cartas: cards,
			tipo: withTemporary(chosen, temporary),
			delta: n,
		});
	};
	const forget = () => {
		setTableSettings({
			contadoresPropios: custom.filter((x) => x !== chosen),
			contadoresFavoritos: favorites.filter((x) => x !== chosen),
		});
		setKind("+1/+1");
		setText("");
	};
	const withName = (kinds: string[]) =>
		kinds.map((kind) => ({ tipo: kind, nombre: counterName(kind, t) }));
	const filter = text.trim().toLowerCase();
	const sections = [
		{ titulo: t("Favoritos"), items: withName(favorites), ordenar: false },
		{ titulo: t("Tus contadores"), items: withName(custom), ordenar: false },
		{ titulo: t("Habituales"), items: CARD_COUNTERS, ordenar: false, traducir: true },
		{ titulo: t("Maná"), items: MANA_COUNTERS, ordenar: false, traducir: true },
		{
			titulo: t("Fuerza y resistencia"),
			items: PT_COUNTERS.map((c) => ({ tipo: c, nombre: c })),
			ordenar: false,
		},
		{ titulo: t("Otros contadores"), items: OTHER_COUNTERS, ordenar: true, traducir: true },
	]
		.map((section) => ({
			...section,
			items: section.items
				.map((c) => ({ tipo: c.tipo, nombre: section.traducir ? t(c.nombre) : c.nombre }))
				.sort((a, b) => (section.ordenar ? a.nombre.localeCompare(b.nombre, localeOf(lang)) : 0))
				.filter(
					(c) =>
						filter === "" ||
						c.tipo.toLowerCase().includes(filter) ||
						c.nombre.toLowerCase().includes(filter),
				),
		}))
		.filter((section) => section.items.length > 0);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Añadir contador")}</DialogTitle>
				</DialogHeader>
				<div className="flex gap-2.5">
					<Input
						value={text}
						onChange={(e) => {
							setText(e.target.value);
							setKind(e.target.value.trim());
						}}
						maxLength={29}
						placeholder={t("Otro tipo…")}
						className="h-8 min-w-0 flex-1 text-xs"
					/>
					<WithTooltip content={isFavorite ? t("Quitar de favoritos") : t("Añadir a favoritos")}>
						<Button
							size="icon-sm"
							variant={isFavorite ? "default" : "outline"}
							disabled={!chosen}
							aria-label={isFavorite ? t("Quitar de favoritos") : t("Añadir a favoritos")}
							aria-pressed={isFavorite}
							onClick={() =>
								setTableSettings({ contadoresFavoritos: toggleFavorite(favorites, chosen) })
							}
						>
							<Icon icon={isFavorite ? "lucide:star-off" : "lucide:star"} />
						</Button>
					</WithTooltip>
					{isCustom && (
						<WithTooltip content={t("Olvidar este contador")}>
							<Button
								size="icon-sm"
								variant="outline"
								aria-label={t("Olvidar este contador")}
								onClick={forget}
							>
								<Icon icon="lucide:trash-2" />
							</Button>
						</WithTooltip>
					)}
					<NumberField
						valor={n}
						onChange={(v) => setN(v ?? 0)}
						paso={1}
						ariaLabel={t("Cantidad")}
					/>
				</div>
				<SwitchRow
					etiqueta={t("Temporal")}
					ayuda={t("Se pierde al terminar el turno.")}
					valor={temporary}
					onChange={setTemporary}
				/>
				<ScrollArea viewportClassName="max-h-[40vh]">
					<div className="flex flex-col gap-2.5 p-1">
						{sections.map((section) => (
							<div key={section.titulo} className="flex flex-col gap-1.5">
								<span className="text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
									{section.titulo}
								</span>
								<div className="flex flex-wrap gap-1.5">
									{section.items.map((c) => (
										<Button
											key={c.tipo}
											size="sm"
											variant={chosen === c.tipo ? "default" : "outline"}
											onClick={() => setKind(c.tipo)}
										>
											{c.nombre}
										</Button>
									))}
								</div>
							</div>
						))}
					</div>
				</ScrollArea>
				<DialogFooter>
					<Button variant="outline" onClick={close}>
						{t("Cancelar")}
					</Button>
					<Button onClick={ok} disabled={!chosen || n === 0}>
						{t("Añadir")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

type CounterRow = { tipo: string; n: number; clave: boolean };

/**
 * **Editar los contadores de una carta** sin quitarlos y volverlos a poner:
 * cambiar la cantidad (con los botones o escribiéndola), quitarlos, y pasarlos
 * de permanentes a temporales (se pierden al terminar el turno) y al revés.
 * Salen en dos grupos; los de palabra clave van sin cantidad.
 */
export function EditCountersDialog({ carta: card }: { carta: CardId }) {
	const { t } = useLang();
	const c = useTable((s) => s.cartas[card]);
	useEffect(() => {
		if (!c) close();
	}, [c]);
	if (!c) return null;
	const rows: CounterRow[] = [
		...Object.entries(c.contadores).map(([kind, n]) => ({ tipo: kind, n, clave: false })),
		...c.palabrasClave.map((kind) => ({ tipo: kind, n: 1, clave: true })),
	];
	const groups = [
		{ titulo: t("Contadores permanentes"), temporal: false },
		{ titulo: t("Contadores temporales"), temporal: true },
	]
		.map((g) => ({ ...g, filas: rows.filter((f) => isTemporary(f.tipo) === g.temporal) }))
		.filter((g) => g.filas.length > 0);
	const add = (kind: string, delta: number) =>
		perform({ que: "contador", cartas: [card], tipo: kind, delta });
	const setCount = (kind: string, value: number) =>
		perform({ que: "fijarContador", carta: card, tipo: kind, valor: value });
	const key = (word: string, on: boolean) =>
		perform({ que: "contadorClave", cartas: [card], palabra: word, si: on });
	// Se pone el nuevo antes de quitar el viejo: si algo falla, no se pierde nada.
	const toggle = async (f: CounterRow) => {
		const next = withTemporary(f.tipo, !isTemporary(f.tipo));
		if (f.clave) {
			if (await key(next, true)) await key(f.tipo, false);
		} else if (await add(next, f.n)) {
			await setCount(f.tipo, 0);
		}
	};
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-md" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Editar contadores")}</DialogTitle>
					<DialogDescription>{c.origen?.nombre}</DialogDescription>
				</DialogHeader>
				<ScrollArea viewportClassName="max-h-[55vh]">
					<div className="flex flex-col gap-3 p-1">
						{groups.length === 0 && (
							<p className="text-xs text-muted-foreground">
								{t("Esta carta no tiene contadores.")}
							</p>
						)}
						{groups.map((g) => (
							<div key={g.titulo} className="flex flex-col gap-1.5">
								<span className="flex items-center gap-1 text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
									{g.temporal && <Icon icon="lucide:clock" className="size-3" />}
									{g.titulo}
								</span>
								{g.filas.map((f) => (
									<div key={`${f.clave}${f.tipo}`} className="flex items-center gap-1.5">
										<span className="min-w-0 flex-1 truncate text-xs">
											{counterName(f.tipo, t)}
										</span>
										{!f.clave && (
											<>
												<Button
													size="icon-sm"
													variant="outline"
													aria-label={t("Quitar uno")}
													onClick={() => void add(f.tipo, -1)}
												>
													<Icon icon="lucide:minus" />
												</Button>
												<NumberField
													valor={f.n}
													onChange={(v) => void setCount(f.tipo, v ?? 0)}
													min={-1_000_000}
													max={1_000_000}
													paso={1}
													ancho="w-16"
													ariaLabel={t("Cantidad")}
												/>
												<Button
													size="icon-sm"
													variant="outline"
													aria-label={t("Añadir uno")}
													onClick={() => void add(f.tipo, 1)}
												>
													<Icon icon="lucide:plus" />
												</Button>
											</>
										)}
										<WithTooltip
											content={
												g.temporal
													? t("Hacerlo permanente")
													: t("Hacerlo temporal (se pierde al terminar el turno)")
											}
										>
											<Button
												size="icon-sm"
												variant={g.temporal ? "default" : "outline"}
												aria-label={g.temporal ? t("Hacerlo permanente") : t("Hacerlo temporal")}
												onClick={() => void toggle(f)}
											>
												<Icon icon="lucide:clock" />
											</Button>
										</WithTooltip>
										<Button
											size="icon-sm"
											variant="outline"
											aria-label={t("Quitar")}
											onClick={() => void (f.clave ? key(f.tipo, false) : setCount(f.tipo, 0))}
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
					<Button onClick={close}>{t("Cerrar")}</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** Las filas de fuerza y resistencia de una carta (`capturas/playgroup`, §2.2). */
export function PtDialog({ carta: card }: { carta: CardId }) {
	const { t } = useLang();
	const c = useTable((s) => s.cartas[card]);
	if (!c) return null;
	const row = (name: string, f: PtRow, value: [number, number] | null, isNull: boolean) => (
		<EditablePtRow
			key={f}
			nombre={name}
			valor={value}
			nulo={isNull}
			onCambio={(v) => void perform({ que: "pt", carta: card, fila: f, valor: v })}
		/>
	);
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Fuerza y resistencia")}</DialogTitle>
					<DialogDescription>
						{t("Impresa: {f}/{r}", {
							f: c.origen?.info.fuerza ?? "–",
							r: c.origen?.info.resistencia ?? "–",
						})}
					</DialogDescription>
				</DialogHeader>
				{row(t("Otros bonos"), "otros", c.pt.otros, false)}
				{row(t("Hasta el final del turno"), "hastaFinDeTurno", c.pt.hastaFinDeTurno, false)}
				{row(t("Fija (tapa todo lo demás)"), "fijo", c.pt.fijo, true)}
			</AdaptiveDialog>
		</Dialog>
	);
}

function EditablePtRow({
	nombre: name,
	valor: value,
	nulo: isNull,
	onCambio: onChange,
}: {
	nombre: string;
	valor: [number, number] | null;
	nulo: boolean;
	onCambio: (v: [number, number] | null) => void;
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
					{t("Quitar")}
				</Button>
			)}
		</div>
	);
}

export function LabelDialog({ carta: card }: { carta: CardId }) {
	const { t } = useLang();
	const c = useTable((s) => s.cartas[card]);
	const [text, setText] = useState("");
	const [color, setColor] = useState(0);
	if (!c) return null;
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-sm" cambiosSinGuardar={false}>
				<DialogHeader>
					<DialogTitle>{t("Etiquetas")}</DialogTitle>
					<DialogDescription>{t("Hasta 4 por carta, de 20 letras como mucho.")}</DialogDescription>
				</DialogHeader>
				<div className="flex flex-wrap gap-1.5">
					{c.etiquetas.map((e) => (
						<button
							key={e.texto}
							type="button"
							onClick={() =>
								void perform({ que: "etiqueta", carta: card, etiqueta: e, poner: false })
							}
							className="rounded px-1.5 py-0.5 text-[11px] text-white"
							style={{ background: LABEL_COLORS[e.color] }}
						>
							{e.texto} ✕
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
									que: "etiqueta",
									carta: card,
									etiqueta: { texto: text.trim(), color },
									poner: true,
								});
								setText("");
							}
						}}
						className="h-8 text-xs"
					/>
					<Button
						size="sm"
						disabled={!text.trim() || c.etiquetas.length >= 4}
						onClick={() => {
							void perform({
								que: "etiqueta",
								carta: card,
								etiqueta: { texto: text.trim(), color },
								poner: true,
							});
							setText("");
						}}
					>
						{t("Añadir")}
					</Button>
				</div>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** «Inspeccionar»: la carta en grande y su texto de reglas. */
export function InspectDialog() {
	const { t, mensaje: errorMessage } = useLang();
	const id = useTable((s) => s.inspeccion);
	const c = useTable((s) => (s.inspeccion !== null ? s.cartas[s.inspeccion] : undefined));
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
		<Dialog open onOpenChange={(o) => !o && useTable.getState().inspeccionar(null)}>
			<AdaptiveDialog className="sm:max-w-3xl">
				<DialogHeader>
					<DialogTitle>{c.origen?.nombre ?? t("Carta boca abajo")}</DialogTitle>
				</DialogHeader>
				<div className="flex gap-2.5">
					<div className="flex shrink-0 gap-2.5">
						{(c.origen?.caras ?? [visibleFace(c)]).map((face, i) => (
							<div key={i} className="h-[350px] w-[250px] overflow-hidden rounded-carta">
								<CardImage imagen={face} ancho={488} nombre={c.origen?.nombre} />
							</div>
						))}
					</div>
					<ScrollArea className="min-h-0 flex-1" viewportClassName="max-h-[350px]">
						<div className="flex flex-col gap-2.5 p-1 text-xs select-text">
							{rules?.caras.map((f) => (
								<div key={f.nombre} className="flex flex-col gap-1">
									<div className="flex justify-between font-semibold">
										<span>{f.nombre}</span>
										<span className="text-muted-foreground">{f.coste}</span>
									</div>
									<span className="text-muted-foreground">{f.tipo}</span>
									{f.texto && <p className="whitespace-pre-wrap">{f.texto}</p>}
									{(f.fuerza || f.lealtad) && (
										<span className="font-semibold">
											{f.lealtad ?? `${f.fuerza}/${f.resistencia}`}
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
	["carta", markForTranslation("Con el ratón sobre una carta (o elegidas)")],
	["biblioteca", markForTranslation("Con el ratón sobre la biblioteca")],
	["mesa", markForTranslation("En toda la mesa")],
] as const;

export function ShortcutsDialog() {
	const { t } = useLang();
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-2xl">
				<DialogHeader>
					<DialogTitle>{t("Atajos de teclado")}</DialogTitle>
					<DialogDescription>
						{t(
							"Sobre la biblioteca, del 1 al 9 roba esas cartas. Doble clic en una carta del campo la gira.",
						)}{" "}
						{t("En red, Alt + clic en una carta o en un jugador avisa a todos con un aro.")}
					</DialogDescription>
				</DialogHeader>
				<ScrollArea viewportClassName="max-h-[60vh]">
					<div className="grid grid-cols-3 gap-4 p-1 text-xs">
						{CONTEXTS.map(([c, title]) => (
							<div key={c} className="flex flex-col gap-1">
								<h4 className="font-semibold">{t(title)}</h4>
								{SHORTCUTS.filter((a) => a.contexto === c).map((a) => (
									<div key={a.tecla} className="flex justify-between gap-2">
										<span>{t(a.nombre)}</span>
										<kbd className="rounded border bg-muted px-1 font-mono text-[10px]">
											{prettyKey(a.tecla)}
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

/** Lo que se recuerda de Ajustes > Mesa para no pintar la vida del fantasma. */
export function useShowGhost() {
	return useUi((s) => s.mesa.fantasma);
}

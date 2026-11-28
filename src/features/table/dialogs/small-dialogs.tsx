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

/** Asks for a number (mill N, draw N, damage…). */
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
						{t("Cancel")}
					</Button>
					<Button onClick={ok} disabled={!valid}>
						{t("OK##accept")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** Asks for a text (ability to the stack). */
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
						{t("Cancel")}
					</Button>
					<Button onClick={ok} disabled={!text.trim()}>
						{t("OK##accept")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** Add a counter: the kind (from the list or typed) and how many. */
export function CounterDialog({
	cartas: cards,
	temporal: initialTemporary = false,
}: {
	cartas: CardId[];
	temporal?: boolean;
}) {
	const { t, lang } = useLang();
	// What is added (`tipo`) and what is typed to search (`texto`) are different
	// things: the search box starts empty and shows the whole catalog; typing there
	// also leaves a custom kind (empty: one has to be chosen), and pressing a button
	// chooses that kind without touching the search box.
	const [kind, setKind] = useState("+1/+1");
	const [text, setText] = useState("");
	const [n, setN] = useState(1);
	const [temporary, setTemporary] = useState(initialTemporary);
	const custom = useUi((s) => s.mesa.contadoresPropios);
	const favorites = useUi((s) => s.mesa.contadoresFavoritos);
	const setTableSettings = useUi((s) => s.setMesa);
	// Typed text that matches one in the catalog ("shield") is that one, not a custom one.
	const chosen = typedKind(kind, t);
	const isFavorite = chosen !== "" && favorites.includes(chosen);
	const isCustom = custom.includes(chosen);
	const ok = () => {
		close();
		// One typed by hand that is not in the catalog is remembered, temporary or not.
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
		{ titulo: t("Favourites"), items: withName(favorites), ordenar: false },
		{ titulo: t("Your counters"), items: withName(custom), ordenar: false },
		{ titulo: t("Common##usual"), items: CARD_COUNTERS, ordenar: false, traducir: true },
		{ titulo: t("Mana"), items: MANA_COUNTERS, ordenar: false, traducir: true },
		{
			titulo: t("Power and toughness"),
			items: PT_COUNTERS.map((c) => ({ tipo: c, nombre: c })),
			ordenar: false,
		},
		{ titulo: t("Other counters"), items: OTHER_COUNTERS, ordenar: true, traducir: true },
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
					<DialogTitle>{t("Add counter")}</DialogTitle>
				</DialogHeader>
				<div className="flex gap-2.5">
					<Input
						value={text}
						onChange={(e) => {
							setText(e.target.value);
							setKind(e.target.value.trim());
						}}
						maxLength={29}
						placeholder={t("Other type…")}
						className="h-8 min-w-0 flex-1 text-xs"
					/>
					<WithTooltip content={isFavorite ? t("Remove from favourites") : t("Add to favourites")}>
						<Button
							size="icon-sm"
							variant={isFavorite ? "default" : "outline"}
							disabled={!chosen}
							aria-label={isFavorite ? t("Remove from favourites") : t("Add to favourites")}
							aria-pressed={isFavorite}
							onClick={() =>
								setTableSettings({ contadoresFavoritos: toggleFavorite(favorites, chosen) })
							}
						>
							<Icon icon={isFavorite ? "lucide:star-off" : "lucide:star"} />
						</Button>
					</WithTooltip>
					{isCustom && (
						<WithTooltip content={t("Forget this counter")}>
							<Button
								size="icon-sm"
								variant="outline"
								aria-label={t("Forget this counter")}
								onClick={forget}
							>
								<Icon icon="lucide:trash-2" />
							</Button>
						</WithTooltip>
					)}
					<NumberField valor={n} onChange={(v) => setN(v ?? 0)} paso={1} ariaLabel={t("Amount")} />
				</div>
				<SwitchRow
					etiqueta={t("Temporary")}
					ayuda={t("Lost at the end of the turn.")}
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
						{t("Cancel")}
					</Button>
					<Button onClick={ok} disabled={!chosen || n === 0}>
						{t("Add")}
					</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

type CounterRow = { tipo: string; n: number; clave: boolean };

/**
 * **Edit a card's counters** without removing and adding them again: change the
 * amount (with the buttons or by typing it), remove them, and turn them from
 * permanent into temporary (lost at the end of the turn) and back. They appear
 * in two groups; the keyword ones have no amount.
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
		{ titulo: t("Permanent counters"), temporal: false },
		{ titulo: t("Temporary counters"), temporal: true },
	]
		.map((g) => ({ ...g, filas: rows.filter((f) => isTemporary(f.tipo) === g.temporal) }))
		.filter((g) => g.filas.length > 0);
	const add = (kind: string, delta: number) =>
		perform({ que: "contador", cartas: [card], tipo: kind, delta });
	const setCount = (kind: string, value: number) =>
		perform({ que: "fijarContador", carta: card, tipo: kind, valor: value });
	const key = (word: string, on: boolean) =>
		perform({ que: "contadorClave", cartas: [card], palabra: word, si: on });
	// The new one is set before removing the old one: if something fails, nothing is lost.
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
					<DialogTitle>{t("Edit counters")}</DialogTitle>
					<DialogDescription>{c.origen?.nombre}</DialogDescription>
				</DialogHeader>
				<ScrollArea viewportClassName="max-h-[55vh]">
					<div className="flex flex-col gap-3 p-1">
						{groups.length === 0 && (
							<p className="text-xs text-muted-foreground">{t("This card has no counters.")}</p>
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
													aria-label={t("Remove one")}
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
													ariaLabel={t("Amount")}
												/>
												<Button
													size="icon-sm"
													variant="outline"
													aria-label={t("Add one")}
													onClick={() => void add(f.tipo, 1)}
												>
													<Icon icon="lucide:plus" />
												</Button>
											</>
										)}
										<WithTooltip
											content={
												g.temporal
													? t("Make it permanent")
													: t("Make it temporary (lost at the end of the turn)")
											}
										>
											<Button
												size="icon-sm"
												variant={g.temporal ? "default" : "outline"}
												aria-label={g.temporal ? t("Make it permanent") : t("Make it temporary")}
												onClick={() => void toggle(f)}
											>
												<Icon icon="lucide:clock" />
											</Button>
										</WithTooltip>
										<Button
											size="icon-sm"
											variant="outline"
											aria-label={t("Remove")}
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
					<Button onClick={close}>{t("Close")}</Button>
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** The power and toughness rows of a card (`capturas/playgroup`, §2.2). */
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
					<DialogTitle>{t("Power and toughness")}</DialogTitle>
					<DialogDescription>
						{t("Printed: {f}/{r}", {
							f: c.origen?.info.fuerza ?? "–",
							r: c.origen?.info.resistencia ?? "–",
						})}
					</DialogDescription>
				</DialogHeader>
				{row(t("Other bonuses"), "otros", c.pt.otros, false)}
				{row(t("Until end of turn"), "hastaFinDeTurno", c.pt.hastaFinDeTurno, false)}
				{row(t("Set (overrides everything else)"), "fijo", c.pt.fijo, true)}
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
					{t("Remove")}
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
					<DialogTitle>{t("Tags")}</DialogTitle>
					<DialogDescription>{t("Up to 4 per card, 20 characters at most.")}</DialogDescription>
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
						{t("Add")}
					</Button>
				</div>
			</AdaptiveDialog>
		</Dialog>
	);
}

/** "Inspect": the card in large and its rules text. */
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
					<DialogTitle>{c.origen?.nombre ?? t("Face-down card")}</DialogTitle>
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
	["carta", markForTranslation("With the mouse over a card (or selected ones)")],
	["biblioteca", markForTranslation("With the mouse over the library")],
	["mesa", markForTranslation("Anywhere on the table")],
] as const;

export function ShortcutsDialog() {
	const { t } = useLang();
	return (
		<Dialog open onOpenChange={(o) => !o && close()}>
			<AdaptiveDialog className="sm:max-w-2xl">
				<DialogHeader>
					<DialogTitle>{t("Keyboard shortcuts")}</DialogTitle>
					<DialogDescription>
						{t(
							"Over the library, 1 to 9 draws that many cards. Double-click a card on the battlefield to tap or untap it.",
						)}{" "}
						{t("In online games, Alt + click on a card or a player alerts everyone with a ring.")}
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

/** What is remembered from Settings > Table so as not to paint the ghost's life. */
export function useShowGhost() {
	return useUi((s) => s.mesa.fantasma);
}

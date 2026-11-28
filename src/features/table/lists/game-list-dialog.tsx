import { useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import type { ListCard } from "@/bindings/ListCard";
import type { ListWarning } from "@/bindings/ListWarning";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { MenuButton, MenuRow, MenuSheet } from "@/components/menu-sheet";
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
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { COVER_WIDTH } from "@/features/library/grid-view";
import { useFormFactor } from "@/lib/form-factor";
import { thumbnailUrl } from "@/lib/image-url";
import { call } from "@/lib/ipc";
import { useCloseGuardState } from "@/lib/open-dialogs";
import { cn } from "@/lib/utils";
import { useMobileTable } from "../table-format";
import {
	blocksStart,
	countCards,
	defaultChoice,
	type ListChoice,
	toggleCard,
	toggleCommander,
	withCopies,
} from "./choice";

type T = (source: string, vars?: Record<string, string | number>) => string;

/** Un aviso de la comprobación, en palabras. */
export function warningText(a: ListWarning, t: T): string {
	switch (a.tipo) {
		case "tamano":
			return a.hasta === null
				? t("Lleva {n} cartas y el formato pide al menos {desde}.", { n: a.hay, desde: a.desde })
				: a.hasta === a.desde
					? t("Lleva {n} cartas y el formato pide {desde}.", { n: a.hay, desde: a.desde })
					: t("Lleva {n} cartas y el formato pide de {desde} a {hasta}.", {
							n: a.hay,
							desde: a.desde,
							hasta: a.hasta,
						});
		case "sinComandante":
			return t("Falta el comandante.");
		case "demasiadosComandantes":
			return t("Como mucho, dos comandantes.");
		case "noPuedeSerComandante":
			return t("{carta} no puede ser comandante.", { carta: a.nombre });
		case "sinPareja":
			return t("Dos comandantes solo con compañero o trasfondo.");
		case "repetida":
			return t(
				"{carta} va {veces} veces. Si son copias que hacen de ficha, márcalas en el deck (clic derecho › Marca › Copia).",
				{ carta: a.nombre, veces: a.veces },
			);
		case "fueraDeIdentidad":
			return t("{carta} se sale de la identidad de color del comandante.", { carta: a.nombre });
		case "yaNoEstan":
			return t("{n} cartas de la lista ya no están en el deck.", { n: a.n });
	}
}

const MARKS: Record<string, string> = {
	variante: "Variante",
	opcional: "Opcional",
	banquillo: "Banquillo",
};

/**
 * **Editor de una lista para jugar**: de un deck con más cartas de las que
 * se juegan, el comandante (una copia concreta: la variante de diseño que se
 * quiera) y las demás. El deck no cambia. Rust comprueba la lista a cada
 * cambio y los avisos salen abajo; se puede guardar a medias, pero una lista
 * con avisos rojos no deja empezar la partida.
 *
 * En un móvil las cartas son lo primero: «Comandante» y «Cartas» son pestañas
 * a toda la altura, lo demás se queda en filas sueltas (de lado, en una columna
 * a la izquierda) y los avisos en una hoja.
 */
export function GameListDialog({
	abierto: isOpen,
	onCerrar: onClose,
	deckId,
	formato: format,
	lista: list,
	onGuardada: onSaved,
	onBorrada: onDeleted,
}: {
	abierto: boolean;
	onCerrar: () => void;
	deckId: string;
	formato: Format;
	/** La que se edita, o `null` para una nueva. */
	lista: GameList | null;
	onGuardada: (l: GameList) => void;
	onBorrada: (id: string) => void;
}) {
	const { t, mensaje: errorMessage } = useLang();
	const mobile = useMobileTable();
	const { horizontal } = useFormFactor();
	const side = mobile && horizontal;
	const [tab, setTab] = useState<"comandante" | "cartas">("cartas");
	const [showWarnings, setShowWarnings] = useState(false);
	const [all, setAll] = useState<ListCard[] | null>(null);
	const [name, setName] = useState("");
	const [choice, setChoice] = useState<ListChoice>({ comandantes: [], cartas: [] });
	const [warnings, setWarnings] = useState<ListWarning[]>([]);
	const [filter, setFilter] = useState("");
	const [onlyChosen, setOnlyChosen] = useState(false);
	const [saving, setSaving] = useState(false);
	// Quien abre puede pasar una función nueva en cada pintado: que no relea.
	const close = useRef(onClose);
	close.current = onClose;
	// Lo que había al abrir, para saber si hay cambios sin guardar.
	const atOpen = useRef("");
	const commander = format === "commander";
	const singleton = commander;

	// Las cartas del deck, al abrir.
	useEffect(() => {
		if (!isOpen) return;
		let alive = true;
		setAll(null);
		call("table_list_cards", { deck: deckId })
			.then((c) => {
				if (!alive) return;
				const initial = list
					? { comandantes: list.comandantes, cartas: list.cartas }
					: defaultChoice(c);
				atOpen.current = JSON.stringify([list?.nombre ?? "", initial]);
				setAll(c);
				setName(list?.nombre ?? "");
				setChoice(initial);
				setTab(initial.comandantes.length === 0 ? "comandante" : "cartas");
			})
			.catch((e) => {
				toast.error(errorMessage(e));
				close.current();
			});
		return () => {
			alive = false;
		};
	}, [isOpen, deckId, list, errorMessage]);

	// La comprobación de Rust, un poco después de cada cambio.
	useEffect(() => {
		if (!isOpen || !all) return;
		const id = window.setTimeout(() => {
			call("table_list_check", {
				deck: deckId,
				format: format,
				list: { id: list?.id ?? "", nombre: name, ...choice },
			})
				.then(setWarnings)
				.catch(() => setWarnings([]));
		}, 250);
		return () => window.clearTimeout(id);
	}, [isOpen, all, deckId, format, choice, list?.id, name]);

	const groups = useMemo(() => {
		const f = filter.trim().toLowerCase();
		const picked = new Set([...choice.comandantes, ...choice.cartas]);
		const m = new Map<string, ListCard[]>();
		for (const c of all ?? []) {
			if (f && !c.nombre.toLowerCase().includes(f) && !(c.tipo ?? "").toLowerCase().includes(f))
				continue;
			if (onlyChosen && !picked.has(c.id)) continue;
			m.set(c.nombre, [...(m.get(c.nombre) ?? []), c]);
		}
		return [...m.entries()].sort(([a], [b]) => a.localeCompare(b));
	}, [all, filter, onlyChosen, choice]);

	const candidates = useMemo(() => {
		const f = mobile ? filter.trim().toLowerCase() : "";
		return (all ?? []).filter(
			(c) =>
				c.puedeSerComandante &&
				(!f || c.nombre.toLowerCase().includes(f) || (c.tipo ?? "").toLowerCase().includes(f)),
		);
	}, [all, filter, mobile]);
	const n = countCards(choice);
	const requiredCount = commander ? 100 : null;
	const blocked = warnings.some(blocksStart);
	const unsaved = all !== null && JSON.stringify([name, choice]) !== atOpen.current;
	useCloseGuardState({ enCurso: saving, sinGuardar: unsaved });

	const save = async () => {
		setSaving(true);
		try {
			const l = await call("table_list_save", {
				deck: deckId,
				list: { id: list?.id ?? "", nombre: name, ...choice },
			});
			onSaved(l);
			onClose();
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			setSaving(false);
		}
	};
	const toDelete = async () => {
		if (!list) return;
		try {
			await call("table_list_delete", { deck: deckId, id: list.id });
			onDeleted(list.id);
			onClose();
		} catch (e) {
			toast.error(errorMessage(e));
		}
	};

	// En el móvil, tres por fila y a más resolución: se tienen que poder reconocer.
	const cardWidth = mobile ? 92 : 75;
	const thumbnail = (c: ListCard, chosen: boolean, onPress: () => void, crown = false) => (
		<button
			key={c.id}
			type="button"
			onClick={onPress}
			className={cn(
				"relative shrink-0 overflow-hidden rounded-carta bg-muted transition",
				mobile ? "h-[129px] w-[92px]" : "h-[105px] w-[75px]",
				chosen ? "ring-2 ring-primary" : "opacity-45 hover:opacity-80",
			)}
			aria-pressed={chosen}
			aria-label={c.nombre}
		>
			{c.imagen ? (
				<img
					src={thumbnailUrl(c.imagen, COVER_WIDTH, mobile ? 244 : 146)}
					alt=""
					loading="lazy"
					className="size-full object-cover"
					draggable={false}
				/>
			) : (
				<span className="flex size-full items-center p-1 text-center text-[9px]">{c.nombre}</span>
			)}
			{chosen && (
				<span className="absolute top-0.5 right-0.5 rounded-full bg-primary p-0.5 text-primary-foreground">
					{crown ? (
						<Icon icon="game-icons:crown" className="size-2.5" />
					) : (
						<Icon icon="lucide:check" className="size-2.5" />
					)}
				</span>
			)}
			{c.marca && MARKS[c.marca] && (
				<span className="absolute inset-x-0 bottom-0 bg-violet-600/85 text-center text-[8px] text-white">
					{t(MARKS[c.marca])}
				</span>
			)}
		</button>
	);

	// Una rejilla de celdas del mismo tamaño (la carta y su nombre debajo): las variantes de una
	// carta y las básicas con su contador ya no desordenan las filas.
	const gridStyle = { gridTemplateColumns: `repeat(auto-fill, ${cardWidth}px)` };
	const cell = (
		c: ListCard,
		chosen: boolean,
		onPress: () => void,
		crown = false,
		counter?: React.ReactNode,
	) => (
		<div key={c.id} className="flex flex-col items-center gap-1" style={{ width: cardWidth }}>
			{thumbnail(c, chosen, onPress, crown)}
			<span className="w-full truncate text-center text-[10px]">{c.nombre}</span>
			{counter}
		</div>
	);

	const commanderGrid = (
		<div className="grid content-start justify-center gap-x-1.5 gap-y-2 p-1" style={gridStyle}>
			{candidates.length === 0 && (
				<p className="col-span-full text-[11px] text-muted-foreground">
					{t("Ninguna carta del deck puede ser comandante.")}
				</p>
			)}
			{candidates.map((c) =>
				cell(
					c,
					choice.comandantes.includes(c.id),
					() => setChoice((e) => toggleCommander(e, c, all ?? [])),
					true,
				),
			)}
		</div>
	);
	const cardGrid = (
		<div className="grid content-start justify-center gap-x-2.5 gap-y-2 p-2" style={gridStyle}>
			{groups.flatMap(([cardName, copies]) => {
				const picked = copies.filter(
					(c) => choice.cartas.includes(c.id) || choice.comandantes.includes(c.id),
				).length;
				const first = copies[0];
				// Las básicas (sin límite): una celda con cuántas.
				if (first?.sinLimite && copies.length > 1)
					return [
						cell(
							first,
							picked > 0,
							() => setChoice((e) => withCopies(e, copies, picked > 0 ? 0 : copies.length)),
							false,
							<div key={`${cardName}-n`} className="flex items-center gap-1 text-[11px]">
								<Button
									size="icon"
									variant="outline"
									className="size-5"
									aria-label={t("Una menos")}
									onClick={() => setChoice((e) => withCopies(e, copies, picked - 1))}
								>
									−
								</Button>
								<span className="min-w-8 text-center tabular-nums">
									{picked}/{copies.length}
								</span>
								<Button
									size="icon"
									variant="outline"
									className="size-5"
									aria-label={t("Una más")}
									onClick={() => setChoice((e) => withCopies(e, copies, picked + 1))}
								>
									+
								</Button>
							</div>,
						),
					];
				return copies.map((c) =>
					cell(
						c,
						choice.cartas.includes(c.id) || choice.comandantes.includes(c.id),
						() => setChoice((e) => toggleCard(e, c, all ?? [], singleton)),
						choice.comandantes.includes(c.id),
					),
				);
			})}
			{groups.length === 0 && (
				<p className="col-span-full p-4 text-xs text-muted-foreground">
					{t("Ninguna carta coincide.")}
				</p>
			)}
		</div>
	);
	const warningList = (
		<ul className="flex flex-col gap-0.5 p-1 text-xs">
			{warnings.map((a, i) => (
				<li
					key={`${a.tipo}-${i}`}
					className={cn(
						"flex items-center gap-1.5",
						blocksStart(a) ? "text-destructive" : "text-amber-600 dark:text-amber-400",
					)}
				>
					<Icon icon="lucide:alert-triangle" className="size-3.5 shrink-0" />
					{warningText(a, t)}
				</li>
			))}
		</ul>
	);
	const tally = (
		<span
			className={cn(
				"shrink-0 rounded-full px-2 py-0.5 text-xs font-semibold tabular-nums",
				requiredCount !== null && n !== requiredCount
					? "bg-amber-500/20 text-amber-600 dark:text-amber-300"
					: "bg-primary/15 text-primary",
			)}
		>
			{requiredCount !== null ? `${n} / ${requiredCount}` : t("{n} cartas", { n })}
		</span>
	);
	const blockingText = t("Se puede guardar a medias, pero así no deja empezar la partida.");
	const saveButton = (
		<Button
			className={cn(mobile && "min-w-0 flex-1")}
			onClick={() => void save()}
			disabled={!all || !name.trim() || saving}
		>
			{saving ? (
				<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
			) : (
				<Icon icon="lucide:check" className="size-4" />
			)}
			{t("Guardar")}
		</Button>
	);
	const cancelButton = (
		<Button
			variant="outline"
			className={cn(mobile && "min-w-0 flex-1")}
			onClick={onClose}
			disabled={saving}
		>
			{t("Cancelar")}
		</Button>
	);
	const header = (
		<DialogHeader>
			<DialogTitle>
				{list ? t("Editar la lista para jugar") : t("Nueva lista para jugar")}
			</DialogTitle>
			<DialogDescription className={cn(mobile && "sr-only")}>
				{commander
					? t("Elige el comandante (la variante que quieras) y 99 cartas más. El deck no cambia.")
					: t("Elige las cartas que se juegan. El deck no cambia.")}
			</DialogDescription>
		</DialogHeader>
	);
	const reading = (
		<div className="flex flex-1 items-center justify-center gap-2 text-xs text-muted-foreground">
			<Icon icon="lucide:loader-2" className="size-4 animate-spin" />
			{t("Leyendo las cartas del deck…")}
		</div>
	);

	// ── El móvil
	if (mobile) {
		// De lado con el teclado quedan unos 120 dp: solo los campos y las cartas.
		const hiddenWithKeyboard = "landscape:[[data-teclado]_&]:hidden";
		const footer = (
			<DialogFooter className={cn("!flex-row items-center gap-1.5", hiddenWithKeyboard)}>
				{list && (
					<Button
						size="icon"
						variant="outline"
						className="shrink-0"
						aria-label={t("Borrar")}
						onClick={() => void toDelete()}
						disabled={saving}
					>
						<Icon icon="lucide:trash-2" className="size-4" />
					</Button>
				)}
				{cancelButton}
				{saveButton}
			</DialogFooter>
		);
		const warningsButton = warnings.length > 0 && (
			<Button
				variant="outline"
				className={cn(
					"w-full shrink-0",
					hiddenWithKeyboard,
					blocked ? "text-destructive" : "text-amber-600 dark:text-amber-400",
				)}
				onClick={() => setShowWarnings(true)}
			>
				<Icon icon="lucide:alert-triangle" className="size-4" />
				{t("Avisos")} ({warnings.length})
			</Button>
		);
		const controls = all && (
			<>
				<Input
					value={name}
					onChange={(e) => setName(e.target.value)}
					placeholder={t("Nombre de la lista")}
					aria-label={t("Nombre de la lista")}
					maxLength={60}
					className="h-10 w-full shrink-0 text-sm"
				/>
				<div className="flex shrink-0 items-center gap-1">
					<div className="relative min-w-0 flex-1">
						<Icon
							icon="lucide:search"
							className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
						/>
						<Input
							value={filter}
							onChange={(e) => setFilter(e.target.value)}
							placeholder={t("Nombre o tipo…")}
							className="h-10 pl-8 text-sm"
						/>
					</div>
					<Button
						size="icon-sm"
						variant={onlyChosen ? "secondary" : "ghost"}
						aria-label={t("Solo las elegidas")}
						aria-pressed={onlyChosen}
						onClick={() => setOnlyChosen((v) => !v)}
					>
						<Icon icon="lucide:list-checks" />
					</Button>
					<MenuButton etiqueta={t("Más acciones")} titulo={t("Lista para jugar")}>
						<MenuRow
							icono="lucide:list-restart"
							texto={t("Las del deck")}
							onClick={() => setChoice(defaultChoice(all))}
						/>
						<MenuRow
							icono="lucide:eraser"
							texto={t("Ninguna")}
							onClick={() => setChoice({ comandantes: [], cartas: [] })}
						/>
					</MenuButton>
				</div>
			</>
		);
		const cardsArea = all ? (
			<div className="flex min-h-0 min-w-0 flex-1 flex-col gap-1.5">
				{/* De lado, esta fila es la de la X de cerrar. */}
				<div
					className={cn(
						"flex shrink-0 items-center gap-1.5",
						side && "min-h-10 pr-10",
						hiddenWithKeyboard,
					)}
				>
					{commander && (
						<ToggleGroup
							type="single"
							variant="outline"
							value={tab}
							onValueChange={(v) => (v === "comandante" || v === "cartas") && setTab(v)}
							className="min-w-0 flex-1"
						>
							<ToggleGroupItem value="comandante" className="min-w-0 flex-1 gap-1 px-1 text-xs">
								<Icon icon="game-icons:crown" className="size-3.5" />
								<span className="truncate">{t("Comandante")}</span>
							</ToggleGroupItem>
							<ToggleGroupItem value="cartas" className="min-w-0 flex-1 px-1 text-xs">
								<span className="truncate">{t("Cartas")}</span>
							</ToggleGroupItem>
						</ToggleGroup>
					)}
					<span className={cn(!commander && "ml-auto")}>{tally}</span>
				</div>
				<ScrollArea className="min-h-0 flex-1 rounded-lg border">
					{commander && tab === "comandante" ? commanderGrid : cardGrid}
				</ScrollArea>
			</div>
		) : (
			reading
		);
		return (
			<Dialog open={isOpen} onOpenChange={(o) => !o && !saving && onClose()}>
				<AdaptiveDialog
					className={cn("flex flex-col gap-2 py-2", side && "flex-row")}
					cambiosSinGuardar={unsaved}
					ocupado={saving}
				>
					{side ? (
						<>
							<div className="flex min-h-0 w-64 shrink-0 flex-col gap-2">
								<div className={hiddenWithKeyboard}>{header}</div>
								{controls}
								<div className="mt-auto flex flex-col gap-2">
									{warningsButton}
									{footer}
								</div>
							</div>
							{cardsArea}
						</>
					) : (
						<>
							{header}
							{controls}
							{cardsArea}
							{warningsButton}
							{footer}
						</>
					)}
					<MenuSheet
						abierta={showWarnings && warnings.length > 0}
						onCerrar={() => setShowWarnings(false)}
						titulo={t("Avisos")}
					>
						{warningList}
						{blocked && <p className="text-xs text-muted-foreground">{blockingText}</p>}
					</MenuSheet>
				</AdaptiveDialog>
			</Dialog>
		);
	}

	return (
		<Dialog open={isOpen} onOpenChange={(o) => !o && !saving && onClose()}>
			<AdaptiveDialog
				className="flex h-[88vh] flex-col sm:max-w-6xl"
				cambiosSinGuardar={unsaved}
				ocupado={saving}
			>
				{header}
				{!all ? (
					reading
				) : (
					<>
						<div className="flex flex-wrap items-center gap-2.5">
							<Input
								value={name}
								onChange={(e) => setName(e.target.value)}
								placeholder={t("Nombre de la lista")}
								maxLength={60}
								className="h-8 w-64 text-xs"
							/>
							{tally}
							<div className="relative ml-auto">
								<Icon
									icon="lucide:search"
									className="pointer-events-none absolute top-1/2 left-2 size-3.5 -translate-y-1/2 text-muted-foreground"
								/>
								<Input
									value={filter}
									onChange={(e) => setFilter(e.target.value)}
									placeholder={t("Nombre o tipo…")}
									className="h-8 w-52 pl-7 text-xs"
								/>
							</div>
							<label className="flex items-center gap-1.5 text-xs">
								<Switch checked={onlyChosen} onCheckedChange={setOnlyChosen} />
								{t("Solo las elegidas")}
							</label>
							<Button size="sm" variant="outline" onClick={() => setChoice(defaultChoice(all))}>
								{t("Las del deck")}
							</Button>
							<Button
								size="sm"
								variant="outline"
								onClick={() => setChoice({ comandantes: [], cartas: [] })}
							>
								{t("Ninguna")}
							</Button>
						</div>
						<div className="flex min-h-0 flex-1 gap-2.5">
							{commander && (
								<section className="flex w-56 shrink-0 flex-col gap-1.5 rounded-lg border p-2">
									<h4 className="flex items-center gap-1.5 text-xs font-semibold">
										<Icon icon="game-icons:crown" className="size-3.5 text-amber-500" />
										{t("Comandante")}
									</h4>
									<ScrollArea className="min-h-0 flex-1">{commanderGrid}</ScrollArea>
								</section>
							)}
							<ScrollArea className="min-h-0 flex-1 rounded-lg border">{cardGrid}</ScrollArea>
						</div>
						{warnings.length > 0 && (
							<ScrollArea viewportClassName="max-h-24">{warningList}</ScrollArea>
						)}
					</>
				)}
				<DialogFooter className="items-center">
					{blocked && (
						<span className="mr-auto text-[11px] text-muted-foreground">{blockingText}</span>
					)}
					{list && (
						<Button variant="outline" onClick={() => void toDelete()} disabled={saving}>
							<Icon icon="lucide:trash-2" className="size-4" />
							{t("Borrar")}
						</Button>
					)}
					{cancelButton}
					{saveButton}
				</DialogFooter>
			</AdaptiveDialog>
		</Dialog>
	);
}

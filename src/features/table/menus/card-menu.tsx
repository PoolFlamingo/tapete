import type { ReactNode } from "react";
import type { CardId } from "@/bindings/CardId";
import type { CardView } from "@/bindings/CardView";
import type { ResolveMode } from "@/bindings/ResolveMode";
import { ContextualContent } from "@/components/contextual-content";
import { Icon } from "@/components/icon";
import { markForTranslation, useLang } from "@/components/language-provider";
import {
	ContextMenu,
	ContextMenuItem,
	ContextMenuSeparator,
	ContextMenuShortcut,
	ContextMenuSub,
	ContextMenuSubContent,
	ContextMenuSubTrigger,
	ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";
import {
	actionTargets,
	destination,
	moveCards,
	perform,
	positions,
	sharedDestination,
} from "../actions";
import { COLORS, KEYWORDS } from "../colors";
import { counterName, withTemporary } from "../counters";
import * as op from "../operations";
import { othersBattlefield } from "../privacy";
import { askNumber, useScreen } from "../screen";
import { prettyKey, shortcutKeyFor } from "../shortcuts";
import { CardMenuNotes } from "../table-notes";

function ShortcutHint({ nombre: name }: { nombre: string }) {
	const keyName = shortcutKeyFor("carta", name);
	return keyName ? <ContextMenuShortcut>{keyName}</ContextMenuShortcut> : null;
}

/**
 * **El menú del clic derecho de una carta** (`capturas/pablo/12–13`). Cambia
 * según la zona: campo, mano, pila, mando, cementerio y exilio. Actúa sobre
 * la selección si la carta está en ella.
 */
export function CardMenu({ c, children }: { c: CardView; children: ReactNode }) {
	const { t } = useLang();
	const zone = c.zona.tipo === "de" ? c.zona.zona : c.zona.zona;
	const open = (isOpen: boolean) => {
		if (!isOpen) return;
		const m = useTable.getState();
		if (!m.seleccion.includes(c.id)) m.seleccionar([c.id]);
	};
	const viewOnly = useNet((s) => s.papel === "espectador");
	// Del campo de otro (protegido) solo se mira o se toma el control.
	const isOthers = useTable((s) => othersBattlefield(s, c));
	const me = useTable((s) => s.yo);
	if (viewOnly) return <>{children}</>;
	return (
		<ContextMenu onOpenChange={open}>
			<ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
			<ContextualContent className="w-64 text-xs">
				<ContextMenuItem onSelect={() => op.inspect(c.id)} disabled={!c.origen}>
					<Icon icon="lucide:eye" />
					{t("Inspeccionar")}
					<ShortcutHint nombre="Inspeccionar" />
				</ContextMenuItem>
				<ContextMenuSeparator />
				{isOthers && <ControlSubmenu c={c} />}
				{zone === "campo" && !isOthers && <BattlefieldItems c={c} />}
				{/* La de la mano de otro (porque te la enseñó o la miraste) no se juega ni se
				    enseña por él: solo se lee o se mueve (un descarte elegido, Duress). */}
				{zone === "mano" && c.dueno === me && <HandCardItems c={c} />}
				{zone === "pila" && <StackCardItems c={c} />}
				{zone === "mando" && <CommandZoneItems c={c} />}
				{(zone === "cementerio" || zone === "exilio" || zone === "banquillo") && (
					<OtherZoneItems c={c} />
				)}
				{zone === "campo" && (
					<>
						<ContextMenuSeparator />
						<CardMenuNotes carta={c.id} />
					</>
				)}
				{!isOthers && (
					<>
						<ContextMenuSeparator />
						<MoveToSubmenu c={c} />
					</>
				)}
			</ContextualContent>
		</ContextMenu>
	);
}

function BattlefieldItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const several = useTable((s) => s.seleccion.length > 1 && s.seleccion.includes(c.id));
	const faces = c.origen?.caras.length ?? 1;
	return (
		<>
			<ContextMenuItem onSelect={() => op.tap(c.id)}>
				<Icon icon="lucide:rotate-cw" />
				{c.girada ? t("Enderezar") : t("Girar")}
				<ShortcutHint nombre="Girar / enderezar" />
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.turnFaceDown(c.id)}>
				{c.bocaAbajo ? <Icon icon="lucide:eye" /> : <Icon icon="lucide:eye-off" />}
				{c.bocaAbajo ? t("Boca arriba") : t("Boca abajo")}
				<ShortcutHint nombre="Boca abajo" />
			</ContextMenuItem>
			{faces > 1 && (
				<ContextMenuItem onSelect={() => op.transform(c.id)}>
					<Icon icon="lucide:flip-horizontal-2" />
					{t("Transformar")}
					<ShortcutHint nombre="Transformar" />
				</ContextMenuItem>
			)}
			<ControlSubmenu c={c} />
			{c.bocaAbajo && c.controlador === useTable.getState().yo && <ShowSubmenu c={c} />}
			<CountersSubmenu c={c} />
			<ContextMenuItem onSelect={() => useScreen.getState().abrir({ tipo: "pt", carta: c.id })}>
				<Icon icon="game-icons:crossed-swords" />
				{t("Fuerza y resistencia…")}
				<ShortcutHint nombre="Fuerza y resistencia" />
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => useScreen.getState().abrir({ tipo: "etiqueta", carta: c.id })}
			>
				<Icon icon="lucide:tag" />
				{t("Etiqueta…")}
			</ContextMenuItem>
			<ContextMenuSeparator />
			{c.adjuntaA !== null ? (
				<ContextMenuItem onSelect={() => op.detach(c.id)}>
					<Icon icon="lucide:link-2-off" />
					{t("Soltar")}
				</ContextMenuItem>
			) : (
				<ContextMenuItem onSelect={() => op.startAttaching(c.id)}>
					<Icon icon="lucide:paperclip" />
					{t("Adjuntar a…")}
					<ShortcutHint nombre="Adjuntar a…" />
				</ContextMenuItem>
			)}
			{several ? (
				<MultiArrowSubmenu c={c} />
			) : (
				<ContextMenuItem onSelect={() => op.arrow(c.id, "ataque")}>
					<Icon icon="game-icons:on-target" />
					{t("Atacar / objetivo")}
					<ShortcutHint nombre="Atacar / objetivo" />
				</ContextMenuItem>
			)}
			<ContextMenuItem onSelect={() => op.abilityOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Habilidad a la pila…")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.phaseOut(c.id)}>
				<Icon icon="game-icons:ghost" />
				{c.faseFuera ? t("Volver de la fase") : t("Fuera de fase")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.doesNotUntap(c.id)}>
				<Icon icon="lucide:ban" />
				{c.noEndereza ? t("Se endereza") : t("No se endereza")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.copyToken(c.id)}>
				<Icon icon="lucide:copy" />
				{t("Crear una copia ficha")}
			</ContextMenuItem>
			<HighlightSubmenu c={c} />
			{(c.cantidad > 1 || several) && <PileSubmenu c={c} varias={several} />}
		</>
	);
}

/**
 * «Atacar / objetivo» con varias elegidas: solo la carta pulsada o todas juntas
 * contra el mismo objetivo (una flecha desde cada una).
 */
function MultiArrowSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="game-icons:on-target" />
				{t("Atacar / objetivo")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-56 text-xs">
				<ContextMenuItem onSelect={() => op.arrow(c.id, "ataque")}>
					<Icon icon="game-icons:on-target" />
					{t("Solo esta")}
					<ShortcutHint nombre="Atacar / objetivo" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.arrow(c.id, "ataque", true)}>
					<Icon icon="game-icons:crossed-swords" />
					{t("En conjunto (todas las elegidas)")}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

/**
 * Dar el control de lo mío a otro jugador (regalar) o tomar el de lo que
 * controla otro (robar, para siempre o hasta el final del turno). Va con la
 * carta lo que lleva encima: contadores, equipos, auras y montones.
 */
function ControlSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo);
	const players = useTable((s) => s.jugadores);
	if (me === null) return null;
	if (c.controlador !== me) {
		return (
			<>
				<ContextMenuItem onSelect={() => op.takeControl(actionTargets(c.id))}>
					<Icon icon="lucide:arrow-left-right" />
					{t("Tomar el control")}
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.takeControl(actionTargets(c.id), true)}>
					<Icon icon="lucide:clock" />
					{t("Tomar el control hasta el final del turno")}
				</ContextMenuItem>
			</>
		);
	}
	const others = Object.values(players).filter((j) => j.id !== me && j.eliminado === null);
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger disabled={others.length === 0}>
				<Icon icon="lucide:gift" />
				{t("Dar el control a…")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="text-xs">
				{others.map((j) => (
					<ContextMenuItem key={j.id} onSelect={() => op.giveControl(actionTargets(c.id), j.id)}>
						<span className="size-2.5 rounded-full" style={{ background: j.color }} />
						{j.nombre}
					</ContextMenuItem>
				))}
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function CountersSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:hash" />
				{t("Contadores")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-56 text-xs">
				<ContextMenuItem onSelect={() => op.plusOne(c.id, 1)}>
					<Icon icon="lucide:plus" />
					{t("Añadir +1/+1")}
					<ShortcutHint nombre="Añadir +1/+1" />
				</ContextMenuItem>
				<ContextMenuItem onSelect={() => op.plusOne(c.id, -1)}>
					<Icon icon="lucide:minus" />
					{t("Quitar +1/+1")}
					<ShortcutHint nombre="Quitar +1/+1" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen.getState().abrir({ tipo: "contador", cartas: actionTargets(c.id) })
					}
				>
					<Icon icon="lucide:hash" />
					{t("Añadir contador…")}
					<ShortcutHint nombre="Añadir contador" />
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() =>
						useScreen
							.getState()
							.abrir({ tipo: "contador", cartas: actionTargets(c.id), temporal: true })
					}
				>
					<Icon icon="lucide:clock" />
					{t("Añadir contador temporal…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => useScreen.getState().abrir({ tipo: "editarContadores", carta: c.id })}
					disabled={Object.keys(c.contadores).length + c.palabrasClave.length === 0}
				>
					<Icon icon="lucide:pencil" />
					{t("Editar contadores…")}
				</ContextMenuItem>
				<ContextMenuItem
					onSelect={() => perform({ que: "multiplicarContadores", carta: c.id, por: 2 })}
					disabled={Object.keys(c.contadores).length === 0}
				>
					<Icon icon="lucide:layers" />
					{t("Duplicar los contadores")}
				</ContextMenuItem>
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Contadores de palabra clave")}</ContextMenuSubTrigger>
					<ContextMenuSubContent className="max-h-80 overflow-y-auto text-xs">
						{KEYWORDS.map((p) => (
							<ContextMenuItem
								key={p.tipo}
								onSelect={() =>
									perform({
										que: "contadorClave",
										cartas: actionTargets(c.id),
										palabra: p.tipo,
										si: !c.palabrasClave.includes(p.tipo),
									})
								}
							>
								{c.palabrasClave.includes(p.tipo) ? "✓ " : ""}
								{t(p.nombre)}
							</ContextMenuItem>
						))}
						<ContextMenuSeparator />
						<ContextMenuSub>
							<ContextMenuSubTrigger>
								<Icon icon="lucide:clock" />
								{t("Hasta el final del turno")}
							</ContextMenuSubTrigger>
							<ContextMenuSubContent className="max-h-80 overflow-y-auto text-xs">
								{KEYWORDS.map((p) => {
									const temporary = withTemporary(p.tipo, true);
									return (
										<ContextMenuItem
											key={temporary}
											onSelect={() =>
												perform({
													que: "contadorClave",
													cartas: actionTargets(c.id),
													palabra: temporary,
													si: !c.palabrasClave.includes(temporary),
												})
											}
										>
											{c.palabrasClave.includes(temporary) ? "✓ " : ""}
											{t(p.nombre)}
										</ContextMenuItem>
									);
								})}
							</ContextMenuSubContent>
						</ContextMenuSub>
					</ContextMenuSubContent>
				</ContextMenuSub>
				{Object.keys(c.contadores).length > 0 && (
					<>
						<ContextMenuSeparator />
						{Object.keys(c.contadores).map((kind) => (
							<ContextMenuItem
								key={kind}
								onSelect={() =>
									perform({ que: "fijarContador", carta: c.id, tipo: kind, valor: 0 })
								}
							>
								<Icon icon="lucide:trash-2" />
								{t("Quitar los de {tipo}", { tipo: counterName(kind, t) })}
							</ContextMenuItem>
						))}
					</>
				)}
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function HighlightSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:highlighter" />
				{t("Resaltar")}
				<ContextMenuShortcut>{prettyKey("p")}</ContextMenuShortcut>
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="text-xs">
				<div className="grid grid-cols-8 gap-1 p-1.5">
					{COLORS.map((color, i) => (
						<button
							key={color}
							type="button"
							aria-label={color}
							onClick={() => void op.highlight(c.id, i)}
							className="size-5 rounded-full ring-1 ring-white/20"
							style={{ background: color }}
						/>
					))}
				</div>
				<ContextMenuItem onSelect={() => op.highlight(c.id, null)} disabled={c.resaltada === null}>
					<Icon icon="lucide:trash-2" />
					{t("Quitar el resaltado")}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function PileSubmenu({ c, varias: several }: { c: CardView; varias: boolean }) {
	const { t } = useLang();
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:square-stack" />
				{t("Montón")}
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="w-52 text-xs">
				{several && (
					<ContextMenuItem onSelect={() => op.pileUp(c.id)}>
						<Icon icon="lucide:square-stack" />
						{t("Amontonar las elegidas")}
					</ContextMenuItem>
				)}
				{c.cantidad > 1 && (
					<>
						<ContextMenuItem onSelect={() => op.takeFromPile(c.id)}>
							<Icon icon="lucide:move-right" />
							{t("Sacar una")}
							<ShortcutHint nombre="Sacar una del montón" />
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() => askNumber(t("Sacar cuántas"), 1, (n) => op.takeFromPile(c.id, n))}
						>
							<Icon icon="lucide:move-right" />
							{t("Sacar varias…")}
						</ContextMenuItem>
						<ContextMenuItem
							onSelect={() =>
								askNumber(t("Añadir cuántas (negativo: quitar)"), 1, (n) =>
									perform({ que: "cambiarMonton", monton: c.id, delta: n }),
								)
							}
						>
							<Icon icon="lucide:plus" />
							{t("Añadir o quitar fichas…")}
						</ContextMenuItem>
						<ContextMenuItem onSelect={() => perform({ que: "separar", monton: c.id })}>
							<Icon icon="lucide:layers" />
							{t("Separar")}
						</ContextMenuItem>
					</>
				)}
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

/**
 * Enseñar una carta que solo ves tú (de la mano o boca abajo en el campo) a
 * todos —también a quien solo mira— o a un jugador, y volver a taparla.
 */
function ShowSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo);
	// El selector devuelve el objeto del store (estable); el filtro va fuera: un array
	// nuevo en cada lectura haría saltar «Maximum update depth exceeded».
	const players = useTable((s) => s.jugadores);
	if (me === null) return null;
	const others = Object.values(players).filter((j) => j.id !== me);
	return (
		<ContextMenuSub>
			<ContextMenuSubTrigger>
				<Icon icon="lucide:eye" />
				{t("Mostrar…")}
				<ShortcutHint nombre="Mostrar a todos / dejar de mostrar" />
			</ContextMenuSubTrigger>
			<ContextMenuSubContent className="text-xs">
				<ContextMenuItem onSelect={() => op.show(c.id)}>{t("A todos")}</ContextMenuItem>
				{others.map((j) => (
					<ContextMenuItem key={j.id} onSelect={() => op.show(c.id, j.id)}>
						<span className="size-2.5 rounded-full" style={{ background: j.color }} />
						{j.nombre}
					</ContextMenuItem>
				))}
				<ContextMenuSeparator />
				<ContextMenuItem onSelect={() => op.stopShowing(c.id)}>
					<Icon icon="lucide:eye-off" />
					{t("Dejar de mostrar")}
				</ContextMenuItem>
			</ContextMenuSubContent>
		</ContextMenuSub>
	);
}

function HandCardItems({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<>
			<ShowSubmenu c={c} />
			<ContextMenuItem onSelect={() => op.putOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Lanzar (a la pila)")}
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.turnFaceDown(c.id)}>
				<Icon icon="lucide:eye-off" />
				{t("Jugar boca abajo")}
				<ShortcutHint nombre="Boca abajo" />
			</ContextMenuItem>
			<ContextMenuItem onSelect={() => op.abilityOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Habilidad a la pila…")}
			</ContextMenuItem>
		</>
	);
}

const RESOLVE_OPTIONS: { como: ResolveMode; nombre: string }[] = [
	{ como: "permanente", nombre: markForTranslation("Al campo") },
	{ como: "hechizo", nombre: markForTranslation("Al cementerio") },
	{ como: "mitadAventura", nombre: markForTranslation("Al exilio (aventura)") },
	{ como: "mitadOmen", nombre: markForTranslation("Barajarla (omen)") },
];

function StackCardItems({ c }: { c: CardView }) {
	const { t } = useLang();
	return (
		<>
			<ContextMenuItem onSelect={() => perform({ que: "resolver", carta: c.id, como: "auto" })}>
				<Icon icon="lucide:undo-2" />
				{t("Resolver")}
			</ContextMenuItem>
			{!c.habilidad && (
				<ContextMenuSub>
					<ContextMenuSubTrigger>{t("Resolver de otra forma")}</ContextMenuSubTrigger>
					<ContextMenuSubContent className="text-xs">
						{RESOLVE_OPTIONS.map((r) => (
							<ContextMenuItem
								key={r.como}
								onSelect={() => perform({ que: "resolver", carta: c.id, como: r.como })}
							>
								{t(r.nombre)}
							</ContextMenuItem>
						))}
					</ContextMenuSubContent>
				</ContextMenuSub>
			)}
		</>
	);
}

function CommandZoneItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const castCount = useTable((s) => s.jugadores[c.dueno]?.lanzamientos[c.id] ?? 0);
	const noCost = useTable((s) => s.jugadores[c.dueno]?.sinCosteExtra.includes(c.id) ?? false);
	const tax = noCost ? 0 : castCount * 2;
	return (
		<>
			<ContextMenuItem onSelect={() => moveCards([c.id], sharedDestination("pila"), "lanzar")}>
				<Icon icon="game-icons:crown" />
				{t("Lanzar (cuenta para el impuesto)")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => moveCards([c.id], destination("campo", positions.arriba, me), "poner")}
			>
				<Icon icon="game-icons:crown" />
				{t("Ponerlo en el campo (no cuenta)")}
			</ContextMenuItem>
			<ContextMenuSeparator />
			<div className="px-2 py-1 text-[11px] text-muted-foreground">
				{t("Veces lanzado: {n} · impuesto {coste}", { n: castCount, coste: tax })}
			</div>
			<ContextMenuItem
				onSelect={() => perform({ que: "lanzamientos", comandante: c.id, delta: 1 })}
			>
				<Icon icon="lucide:plus" />
				{t("Una vez más")}
			</ContextMenuItem>
			<ContextMenuItem
				disabled={castCount === 0}
				onSelect={() => perform({ que: "lanzamientos", comandante: c.id, delta: -1 })}
			>
				<Icon icon="lucide:minus" />
				{t("Una vez menos")}
			</ContextMenuItem>
			<ContextMenuItem
				onSelect={() => perform({ que: "sinCosteExtra", comandante: c.id, si: !noCost })}
			>
				{noCost ? "✓ " : ""}
				{t("Sin coste extra")}
			</ContextMenuItem>
		</>
	);
}

function OtherZoneItems({ c }: { c: CardView }) {
	const { t } = useLang();
	const zone = c.zona.tipo === "de" ? c.zona.zona : null;
	const player = c.zona.tipo === "de" ? c.zona.jugador : null;
	const name =
		zone === "cementerio"
			? t("Cementerio")
			: zone === "exilio"
				? t("Exilio")
				: zone === "banquillo"
					? t("Banquillo")
					: "";
	return (
		<>
			<ContextMenuItem onSelect={() => op.putOnStack(c.id)}>
				<Icon icon="lucide:sparkles" />
				{t("Lanzar (a la pila)")}
			</ContextMenuItem>
			{zone !== null && player !== null && (
				<ContextMenuItem
					onSelect={() => useScreen.getState().abrir({ tipo: "zona", jugador: player, zona: zone })}
				>
					<Icon icon="lucide:grid-3x3" />
					{t("Ver todas las cartas ({zona})", { zona: name })}
				</ContextMenuItem>
			)}
		</>
	);
}

/** «Mover a…»: todas las zonas, con las teclas de Playgroup. */
function MoveToSubmenu({ c }: { c: CardView }) {
	const { t } = useLang();
	const me = useTable((s) => s.yo ?? 0);
	const ids = () => actionTargets(c.id);
	const zone = c.zona.tipo === "de" ? c.zona.zona : null;
	return (
		<>
			{zone !== "mano" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "mano")}>
					<Icon icon="lucide:hand" />
					{t("A la mano")}
					<ShortcutHint nombre="A la mano" />
				</ContextMenuItem>
			)}
			{zone !== "campo" && (
				<ContextMenuItem
					onSelect={() => moveCards(ids(), destination("campo", positions.arriba, me))}
				>
					<Icon icon="lucide:arrow-up-to-line" />
					{t("Al campo")}
				</ContextMenuItem>
			)}
			{zone !== "cementerio" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "cementerio")}>
					<Icon icon="game-icons:tombstone" />
					{t("Al cementerio")}
					<ShortcutHint nombre="Al cementerio" />
				</ContextMenuItem>
			)}
			{zone !== "exilio" && (
				<ContextMenuItem onSelect={() => op.moveToZone(c.id, "exilio")}>
					<Icon icon="lucide:trash-2" />
					{t("Al exilio")}
					<ShortcutHint nombre="Al exilio" />
				</ContextMenuItem>
			)}
			<ContextMenuSub>
				<ContextMenuSubTrigger>
					<Icon icon="lucide:move-right" />
					{t("Mover a…")}
				</ContextMenuSubTrigger>
				<ContextMenuSubContent className="w-60 text-xs">
					<ContextMenuItem onSelect={() => op.exileFaceDown(c.id)}>
						<Icon icon="lucide:eye-off" />
						{t("Al exilio boca abajo")}
						<ShortcutHint nombre="Al exilio boca abajo" />
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToZone(c.id, "biblioteca", positions.arriba)}>
						<Icon icon="lucide:arrow-up-to-line" />
						{t("Arriba de la biblioteca")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToZone(c.id, "biblioteca", positions.abajo)}>
						<Icon icon="lucide:arrow-down-to-line" />
						{t("Abajo de la biblioteca")}
						<ShortcutHint nombre="Abajo de la biblioteca" />
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToPosition(c.id)}>
						<Icon icon="lucide:hash" />
						{t("En la biblioteca, en la posición…")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.shuffleIn(c.id)}>
						<Icon icon="lucide:shuffle" />
						{t("Barajar en la biblioteca")}
						<ShortcutHint nombre="Barajar en la biblioteca" />
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.moveToZone(c.id, "mando")}>
						<Icon icon="game-icons:crown" />
						{t("Al mando")}
					</ContextMenuItem>
					<ContextMenuItem onSelect={() => op.putOnStack(c.id)}>
						<Icon icon="lucide:link-2" />
						{t("A la pila")}
					</ContextMenuItem>
				</ContextMenuSubContent>
			</ContextMenuSub>
		</>
	);
}

export type { CardId as IdCarta };

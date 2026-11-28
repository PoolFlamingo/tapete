import { createContext, useContext, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { PlayerId } from "@/bindings/PlayerId";
import { Icon } from "@/components/icon";
import { useLang } from "@/components/language-provider";
import { boardOf, NONE, type Table, useTable } from "@/stores/table-store";
import { arrowheadId, endpointOwner, entryFrom } from "./arrow-logic";
import { type BoardLayout, posToPx } from "./board-layout";
import { GHOST_ATTRIBUTE } from "./ghost-life";
import { useScreen } from "./screen";

/** Un color de reserva para una flecha de alguien que ya no está. */
const ARROW_COLOR = "#e11d48";

/**
 * Dónde está la mesa de cada jugador (su centro) visto desde el tablero
 * grande, en sus coordenadas. Lo pone `mesas.tsx` con varios tableros; sin
 * él (un solo tablero), lo de fuera entra por arriba en el centro.
 */
export const SurroundingBoards = createContext<Partial<Record<PlayerId, { x: number; y: number }>>>(
	{},
);

/**
 * El jugador cuyo marcador de vida está en pantalla: yo y, si no hay «yo» (la
 * repetición con todo a la vista), el del tablero que se mira.
 */
export function controlsOwner(m: Pick<Table, "yo"> & { mirando: PlayerId | null }): PlayerId {
	return m.yo ?? boardOf(m);
}

/** Atributo del marcador de vida del que juega (`vida-jugador.tsx`): ahí apuntan las flechas que le llegan. */
const LIFE_ATTRIBUTE = "data-vida-de";

/**
 * **Las flechas de ataque y objetivo** entre cartas (y hacia los jugadores),
 * en un SVG sobre el campo. Cada una va del color de quien la puso, con la
 * **punta del mismo color** (un marcador por color: `context-stroke` no lo
 * entiende todo WebKit y salía negra) y, en una partida de varios, una
 * etiqueta con **a quién va**, del color de ese jugador: así se ve claro a
 * quién ataca cada criatura aunque el objetivo esté en otra mesa.
 */
export function Arrows({ disp: layout }: { disp: BoardLayout }) {
	const { t } = useLang();
	const arrows = useTable((s) => s.general?.flechas ?? NONE);
	const cards = useTable((s) => s.cartas);
	const players = useTable((s) => s.jugadores);
	const viewing = useTable(boardOf);
	// Quién soy para las flechas (`Controles`): yo o, en una repetición con todo
	// a la vista (sin «yo»), el del tablero que se mira.
	const me = useTable(controlsOwner);
	const several = useTable((s) => s.asientos.length > 1);
	// La que se señala en «Mis flechas»: más gruesa, y las demás se apagan.
	const highlighted = useScreen((s) => s.flechaResaltada);
	const surrounding = useContext(SurroundingBoards);
	const svg = useRef<SVGSVGElement>(null);
	// Dónde está mi marcador de vida (abajo a la derecha del tablero grande): se
	// mide, porque crece con los contadores y el botón de pasar turno.
	const [life, setLife] = useState<{ x: number; y: number } | null>(null);
	// O el del jugador del tablero, si es otro (`Controles` pone el suyo y no el mío).
	const [viewedLife, setViewedLife] = useState<{ x: number; y: number } | null>(null);
	// Y el del fantasma (arriba a la derecha): ahí llegan las flechas que le apuntan.
	// Por el valor de su atributo: uno por fantasma.
	const [ghosts, setGhosts] = useState<Record<string, { x: number; y: number }>>({});
	useLayoutEffect(() => {
		const stage = svg.current?.getBoundingClientRect();
		const measured: Record<string, { x: number; y: number }> = {};
		if (stage) {
			for (const ghostNode of document.querySelectorAll(`[${GHOST_ATTRIBUTE}]`)) {
				const r = ghostNode.getBoundingClientRect();
				// Al borde de abajo, en el centro.
				measured[ghostNode.getAttribute(GHOST_ATTRIBUTE) ?? ""] = {
					x: r.left + r.width / 2 - stage.left,
					y: r.bottom - stage.top + 4,
				};
			}
		}
		setGhosts(measured);
		// Al borde de arriba, en el centro: la punta no tapa el número.
		const top = (j: PlayerId) => {
			const el = document.querySelector(`[${LIFE_ATTRIBUTE}="${j}"]`);
			if (!stage || !el) return null;
			const r = el.getBoundingClientRect();
			return { x: r.left + r.width / 2 - stage.left, y: r.top - stage.top - 4 };
		};
		setLife(top(me));
		setViewedLife(viewing !== me ? top(viewing) : null);
	}, [me, viewing, layout, arrows]);
	const colors = useMemo(
		() => [...new Set(arrows.map((f) => players[f.deJugador]?.color ?? ARROW_COLOR))],
		[arrows, players],
	);
	if (arrows.length === 0) return null;
	// Lo que entra de fuera, por el borde del campo que se ve (con zoom, `campo`
	// es el ampliado y sus bordes quedan fuera de la pantalla). Sin zoom es `campo`.
	const frame = layout.visible ?? layout.campo;
	const start = (j: PlayerId) => {
		const p = entryFrom(frame.w, frame.h, surrounding[j]);
		return { x: frame.x + p.x, y: frame.y + p.y };
	};
	/** El punto de un extremo y si está en este tablero (o es mi vida) o fuera. */
	const point = (
		e: (typeof arrows)[number]["de"],
	): { x: number; y: number; aqui: boolean } | null => {
		if (e.tipo === "carta") {
			const c = cards[e.id];
			if (!c?.pos) return null;
			// Una carta de la mesa de otro: la flecha entra por el lado de esa mesa.
			if (c.controlador === viewing) return { ...posToPx(layout.campo, c.pos), aqui: true };
			return { ...start(c.controlador), aqui: false };
		}
		// El fantasma: su marcador (o arriba, donde se pone, si está oculto).
		if (e.tipo === "fantasma" || e.tipo === "otroFantasma") {
			const f = ghosts[e.tipo === "fantasma" ? "" : String(e.id)];
			return f
				? { ...f, aqui: true }
				: { x: frame.x + frame.w - 80, y: frame.y + Math.min(30, frame.h / 2), aqui: true };
		}
		// Yo: mi marcador de vida. El de este tablero (si miro el de otro): su
		// marcador o, sin él, arriba en el centro. Otro: por el lado de su mesa.
		if (e.id === me && life) return { ...life, aqui: true };
		if (e.id === viewing && viewedLife) return { ...viewedLife, aqui: true };
		if (e.id === viewing)
			return { x: frame.x + frame.w / 2, y: frame.y + Math.min(30, frame.h / 2), aqui: true };
		return { ...start(e.id), aqui: false };
	};
	const drawn = arrows.flatMap((f, i) => {
		const a = point(f.de);
		const b = point(f.a);
		if (!a || !b) return [];
		// Entre dos mesas que no son esta: se ve en sus miniaturas, no aquí (y sería
		// una flecha de un borde a sí mismo).
		if (!a.aqui && !b.aqui) return [];
		if (Math.hypot(b.x - a.x, b.y - a.y) < 12) return [];
		const color = players[f.deJugador]?.color ?? ARROW_COLOR;
		return [{ f, i, a, b, color }];
	});
	return (
		<>
			<svg
				ref={svg}
				className="pointer-events-none absolute inset-0 size-full"
				style={{ zIndex: 6000 }}
			>
				<defs>
					{colors.map((color) => (
						<marker
							key={color}
							id={arrowheadId(color)}
							viewBox="0 0 10 10"
							refX="8"
							refY="5"
							markerWidth="6"
							markerHeight="6"
							orient="auto-start-reverse"
						>
							<path d="M 0 0 L 10 5 L 0 10 z" fill={color} />
						</marker>
					))}
				</defs>
				{drawn.map(({ f, i, a, b, color }) => (
					<line
						key={i}
						x1={a.x}
						y1={a.y}
						x2={b.x}
						y2={b.y}
						stroke={color}
						strokeWidth={(f.tipo === "ataque" ? 4 : 2.5) + (highlighted === i ? 3 : 0)}
						strokeDasharray={f.tipo === "objetivo" ? "8 5" : undefined}
						markerEnd={`url(#${arrowheadId(color)})`}
						opacity={highlighted === null ? 0.9 : highlighted === i ? 1 : 0.2}
					/>
				))}
			</svg>
			{several &&
				drawn.map(({ f, i, a, b }) => {
					const owner = endpointOwner(f.a, cards);
					const target = owner === null ? undefined : players[owner];
					if (!target) return null;
					const card = f.a.tipo === "carta" ? cards[f.a.id]?.origen?.nombre : undefined;
					// Cerca de la punta, no de la mitad: ahí es donde se mira a qué llega.
					const x = a.x + (b.x - a.x) * 0.72;
					const y = a.y + (b.y - a.y) * 0.72;
					const icon = f.tipo === "ataque" ? "game-icons:crossed-swords" : "game-icons:on-target";
					return (
						<div
							key={`e${i}`}
							className="pointer-events-none absolute flex max-w-48 items-center gap-1 rounded-full border border-white/40 px-1.5 py-0.5 text-[10px] leading-none font-semibold text-white shadow-md [text-shadow:0_1px_2px_rgba(0,0,0,0.6)]"
							style={{
								left: x,
								top: y,
								transform: "translate(-50%, -50%)",
								background: target.color,
								zIndex: 6001,
							}}
							role="img"
							aria-label={t("{tipo} a {nombre}", {
								tipo: f.tipo === "ataque" ? t("Ataque") : t("Objetivo"),
								nombre: target.nombre,
							})}
						>
							<Icon icon={icon} className="size-3 shrink-0" />
							<span className="truncate">
								{card ? `${target.nombre} · ${card}` : target.nombre}
							</span>
						</div>
					);
				})}
		</>
	);
}

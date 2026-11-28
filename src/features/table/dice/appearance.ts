import { useSyncExternalStore } from "react";
import { create } from "zustand";
import type { DiceFinish } from "@/bindings/DiceFinish";
import type { DiceLook } from "@/bindings/DiceLook";
import type { DiceLookView } from "@/bindings/DiceLookView";
import type { Metal } from "@/bindings/Metal";
import { call } from "@/lib/ipc";
import { useNet } from "@/stores/net-store";
import { useTable } from "@/stores/table-store";

/**
 * **El aspecto de los dados y la moneda** de quien juega (Ajustes > Mesa).
 * Lo guarda Rust (`mesa/dados.rs`, con la imagen propia en el almacén de
 * blobs); aquí se lee una vez y se convierte en el `Estilo` que pintan los
 * tres niveles. Solo es pintura: el resultado lo decide el motor.
 */

export const FACTORY_APPEARANCE: DiceLook = {
	color: null,
	numeros: "#ffffff",
	acabado: "liso",
	imagen: null,
	moneda: "oro",
};

type State = {
	vista: DiceLookView | null;
	cargar: () => Promise<void>;
	poner: (a: DiceLook) => Promise<void>;
	/** Una imagen del equipo (o ninguna, con `null`). */
	ponerImagen: (path: string | null) => Promise<void>;
};

let loading: Promise<void> | null = null;

export const useDiceAppearance = create<State>((set) => ({
	vista: null,
	cargar: () => {
		loading ??= call("table_dice_get", {})
			.then((view) => set({ vista: view }))
			.catch(() => {
				loading = null;
			});
		return loading;
	},
	poner: async (appearance) => set({ vista: await call("table_dice_set", { look: appearance }) }),
	ponerImagen: async (path) => set({ vista: await call("table_dice_image", { path: path }) }),
}));

/** Lo que necesita cada nivel para pintar una tirada. */
export type DiceStyle = {
	color: string;
	numeros: string;
	/** El trazo que rodea los números para que se lean sobre cualquier fondo. */
	contorno: string;
	acabado: DiceFinish;
	/** La imagen propia (`data:` URL), que tapa el color y el acabado. */
	imagen: string | null;
	moneda: Metal;
};

/** Claro u oscuro (luminancia relativa aproximada de un `#rrggbb`). */
export function isLight(hex: string): boolean {
	const n = Number.parseInt(hex.slice(1, 7), 16);
	if (Number.isNaN(n)) return true;
	const r = (n >> 16) & 255;
	const g = (n >> 8) & 255;
	const b = n & 255;
	return 0.2126 * r + 0.7152 * g + 0.0722 * b > 140;
}

/** Si no se puede leer el color del tema (sin lienzo), este violeta. */
const FALLBACK_COLOR = "#7c3aed";

/** El `--primary` del tema de ahora como `#rrggbb` (a través de un lienzo: vale `oklch(…)`). */
function readAppColor(): string {
	if (typeof document === "undefined") return FALLBACK_COLOR;
	const ctx = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
	if (!ctx) return FALLBACK_COLOR;
	const probe = document.createElement("span");
	probe.style.display = "none";
	probe.style.color = "var(--primary)";
	document.body.append(probe);
	const css = getComputedStyle(probe).color;
	probe.remove();
	ctx.fillStyle = "#010203";
	ctx.fillStyle = css;
	if (ctx.fillStyle === "#010203") return FALLBACK_COLOR;
	ctx.fillRect(0, 0, 1, 1);
	const [r = 0, g = 0, b = 0, a = 0] = ctx.getImageData(0, 0, 1, 1).data;
	if (!a) return FALLBACK_COLOR;
	return `#${[r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("")}`;
}

let cachedAppColor: string | null = null;

/** El tema se cambia en `<html>` (`data-theme`, la clase `dark`, variables en `style`). */
function followTheme(notice: () => void): () => void {
	const o = new MutationObserver(() => {
		cachedAppColor = null;
		notice();
	});
	o.observe(document.documentElement, {
		attributes: true,
		attributeFilter: ["class", "data-theme", "style"],
	});
	return () => o.disconnect();
}

/**
 * **Tu color** para los dados con «Del color del jugador»: el de la app (el
 * primario del tema). Es el que enseña la muestra de Ajustes y el de tus
 * tiradas en solitario y en red, sea cual sea tu asiento.
 */
export function useAppColor(): string {
	return useSyncExternalStore(followTheme, () => {
		cachedAppColor ??= readAppColor();
		return cachedAppColor;
	});
}

/**
 * Con qué color y si con mi aspecto se pintan las piezas que tiró `actor`.
 * Las mías llevan lo de Ajustes (y, «del color del jugador», el de la app)
 * en solitario y en red; en una partida local de varios no, porque todos
 * juegan en esta pantalla: cada uno tira con el aspecto de fábrica y el color
 * de su asiento, para que se vea quién tiró.
 */
export function useRoller(actor: number | null): { color: string; mia: boolean } {
	const fromSeat = useTable((s) =>
		actor != null ? (s.jugadores[actor]?.color ?? FALLBACK_COLOR) : FALLBACK_COLOR,
	);
	const me = useTable((s) => s.yo);
	const several = useTable((s) => s.asientos.length > 1);
	const offline = useNet((s) => s.papel === null);
	const app = useAppColor();
	const mine = !(several && offline) && actor !== null && actor === me;
	return { color: mine ? app : fromSeat, mia: mine };
}

/**
 * El estilo de una tirada: con el aspecto de quien juega si es suya
 * (`useQuienTira`), y si no, el de fábrica con el color de quien tiró.
 * (En línea, cada jugador mandará el suyo.)
 */
export function styleFor(
	view: DiceLookView | null,
	playerColor: string,
	isMine: boolean,
): DiceStyle {
	const a = isMine && view ? view.aspecto : FACTORY_APPEARANCE;
	return {
		color: a.color ?? playerColor,
		numeros: a.numeros,
		contorno: isLight(a.numeros) ? "rgba(0,0,0,.55)" : "rgba(255,255,255,.6)",
		acabado: a.acabado,
		imagen: isMine && view ? view.imagen : null,
		moneda: a.moneda,
	};
}

/** La clave de un estilo (para no repintar su fondo). */
export function styleKey(e: DiceStyle): string {
	return `${e.color}|${e.acabado}|${e.imagen ? e.imagen.length + e.imagen.slice(-32) : ""}`;
}

/** Los colores de cada metal de la moneda. */
export const METALS: Record<
	Metal,
	{ claro: string; oscuro: string; borde: string; canto: string; simbolo: string; trazo: string }
> = {
	oro: {
		claro: "#f8d77a",
		oscuro: "#b8862b",
		borde: "#9a6f1f",
		canto: "#c9992f",
		simbolo: "#ffffff",
		trazo: "rgba(80,50,0,.55)",
	},
	plata: {
		claro: "#f4f6f8",
		oscuro: "#99a2ac",
		borde: "#7b838c",
		canto: "#b9c0c8",
		simbolo: "#5d656e",
		trazo: "rgba(255,255,255,.7)",
	},
	cobre: {
		claro: "#f2b48a",
		oscuro: "#a4532c",
		borde: "#87411f",
		canto: "#b8653a",
		simbolo: "#fff1e6",
		trazo: "rgba(70,25,0,.55)",
	},
};

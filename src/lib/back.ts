/**
 * El botón (o gesto) «atrás» de Android. Orden:
 *
 * 1. Si hay una capa de Radix abierta (diálogo, menú, lista), se cierra la de
 *    arriba con un `Escape`: es lo que Radix ya entiende.
 * 2. Si no, el último manejador registrado que lo atienda (los paneles de la
 *    mesa, Diseñar…): `registrarAtras`, el último registrado va primero. Uno
 *    que no pueda hacer nada devuelve `false` y pasa al siguiente.
 * 3. Si ninguno, el de por defecto (`fijarAtrasPorDefecto`): en la biblioteca,
 *    «pulsa otra vez para salir».
 */
export type BackHandler = () => boolean | undefined;

export interface Environment {
	capaAbierta(): boolean;
	cerrarCapa(): void;
}

export function createBack(environment: Environment) {
	const stack: BackHandler[] = [];
	let fallbackAction: (() => void) | null = null;
	return {
		registrar(m: BackHandler) {
			stack.push(m);
			return () => {
				const i = stack.lastIndexOf(m);
				if (i >= 0) stack.splice(i, 1);
			};
		},
		fijarPorDefecto(f: (() => void) | null) {
			fallbackAction = f;
		},
		/** Atiende un «atrás». Devuelve quién lo atendió. */
		atras(): "capa" | "manejador" | "defecto" | "nadie" {
			if (environment.capaAbierta()) {
				environment.cerrarCapa();
				return "capa";
			}
			for (let i = stack.length - 1; i >= 0; i--) {
				if (stack[i]?.() !== false) return "manejador";
			}
			if (fallbackAction) {
				fallbackAction();
				return "defecto";
			}
			return "nadie";
		},
	};
}

/** Las capas de Radix abiertas (llevan `data-state="open"`); un `role="dialog"`
 *  propio que no sea de Radix —p. ej. la reacción del sparring, donde `Escape`
 *  decide— no cuenta: el «atrás» nunca toma una decisión de juego. */
const LAYERS = ["dialog", "alertdialog", "menu", "listbox"]
	.map((r) => `[role="${r}"][data-state="open"]`)
	.join(", ");

const global = createBack({
	capaAbierta: () => typeof document !== "undefined" && !!document.querySelector(LAYERS),
	cerrarCapa: () => {
		// Sobre el foco (Radix lo deja dentro de la capa): así los atajos de la
		// pantalla, que miran si la tecla viene de un diálogo o un menú, no hacen
		// además lo suyo con el `Escape` (soltar la selección).
		const destination = document.activeElement ?? document;
		destination.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }),
		);
	},
});

export const registerBack = global.registrar;
export const setDefaultBack = global.fijarPorDefecto;
export const goBack = global.atras;

/** Engancha el botón «atrás» de Android a `atras()`. Devuelve cómo soltarlo. */
export async function bindBack(): Promise<() => void> {
	const { onBackButtonPress } = await import("@tauri-apps/api/app");
	const listener = await onBackButtonPress(() => {
		goBack();
	});
	return () => {
		void listener.unregister();
	};
}

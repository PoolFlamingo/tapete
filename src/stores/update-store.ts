import { create } from "zustand";
import type { UpdateInfo } from "@/bindings/UpdateInfo";
import { call, on } from "@/lib/ipc";
import { saveNow } from "@/stores/deck-store";
import { useTable } from "@/stores/table-store";

/**
 * **La actualización de la app**: en qué paso va. Rust hace el trabajo
 * (`src-tauri/src/actualizar.rs`); esto solo lo recuerda para Ajustes, el
 * aviso del arranque y el botón de la barra superior.
 */
type Step = "inactiva" | "buscando" | "al-dia" | "disponible" | "bajando" | "lista" | "instalando";

type UpdateStore = {
	/** `null` hasta preguntarlo a Rust; `false` en desarrollo. */
	soportada: boolean | null;
	actual: string | null;
	/**
	 * Android: la instala el instalador del sistema, que pide confirmar y
	 * relanza la app (no hay «reiniciar»): cambian los textos.
	 */
	instalaElSistema: boolean;
	paso: Step;
	info: UpdateInfo | null;
	/** 0–100 mientras se baja; `null` si no se sabe el tamaño. */
	progreso: number | null;
	/** El último error (un `AppError`), hasta el siguiente intento. */
	error: unknown;
	/**
	 * Se pidió instalar con la mesa abierta: se instalará al salir de ella
	 * (`useAvisosActualizacion` lo lanza). Reiniciar a media partida la
	 * cortaría, y en red, para todos.
	 */
	alSalirDeLaMesa: boolean;
	/** Pregunta a Rust si se puede actualizar en este equipo (una vez). */
	iniciar: () => Promise<boolean>;
	/** Busca una versión nueva; devuelve la encontrada. */
	buscar: () => Promise<UpdateInfo | null>;
	/** Baja la encontrada; `true` si queda lista para instalar. */
	bajar: () => Promise<boolean>;
	/**
	 * Guarda el deck, instala y reinicia (en Android, abre el instalador del
	 * sistema y el paso vuelve a «lista» por si se cancela). Lanza el error si
	 * falla. Con la mesa abierta no instala: lo deja para cuando se salga de ella.
	 */
	instalar: () => Promise<void>;
};

const BUSY_STEPS: Step[] = ["buscando", "bajando", "instalando"];

export const useUpdate = create<UpdateStore>((set, get) => ({
	soportada: null,
	actual: null,
	instalaElSistema: false,
	paso: "inactiva",
	info: null,
	progreso: null,
	error: null,
	alSalirDeLaMesa: false,

	iniciar: async () => {
		const { soportada: supported } = get();
		if (supported !== null) return supported;
		try {
			const e = await call("update_status", {});
			set({
				soportada: e.soportada,
				actual: e.actual,
				instalaElSistema: e.instalaElSistema,
			});
			return e.soportada;
		} catch {
			set({ soportada: false });
			return false;
		}
	},

	buscar: async () => {
		const { paso: step, info } = get();
		if (BUSY_STEPS.includes(step)) return null;
		// Ya bajada: no se vuelve a bajar hasta reiniciar.
		if (step === "lista") return info;
		set({ paso: "buscando", error: null });
		try {
			const next = await call("update_check", {});
			set({ paso: next ? "disponible" : "al-dia", info: next });
			return next;
		} catch (e) {
			set({ paso: info ? "disponible" : "inactiva", error: e });
			return null;
		}
	},

	bajar: async () => {
		const { paso: step, info } = get();
		if (step !== "disponible" || !info) return step === "lista";
		set({ paso: "bajando", progreso: null, error: null });
		const unlisten = await on("update://progress", (p) => {
			if (p.total > 0) set({ progreso: Math.min(100, Math.round((p.hecho / p.total) * 100)) });
		});
		try {
			await call("update_download", { version: info.version });
			set({ paso: "lista" });
			return true;
		} catch (e) {
			set({ paso: "disponible", error: e });
			return false;
		} finally {
			unlisten();
			set({ progreso: null });
		}
	},

	instalar: async () => {
		const { paso: step, info } = get();
		if (step !== "lista" || !info) return;
		if (useTable.getState().activa) {
			set({ alSalirDeLaMesa: true });
			return;
		}
		set({ paso: "instalando", error: null, alSalirDeLaMesa: false });
		try {
			await saveNow();
			// Si va bien, la app se reinicia y esto no vuelve.
			await call("update_install", { version: info.version });
			// Android: el instalador del sistema está abierto; si la persona lo
			// cancela, se puede volver a pulsar.
			if (get().instalaElSistema) set({ paso: "lista" });
		} catch (e) {
			// Rust también lo vigila: una partida que la pantalla no conocía.
			if (waitsForGame(e)) {
				set({ paso: "lista", alSalirDeLaMesa: true });
				return;
			}
			set({ paso: "lista", error: e });
			throw e;
		}
	},
}));

function waitsForGame(e: unknown): boolean {
	const x = e as { code?: string; params?: { motivo?: string } } | null;
	return x?.code === "Busy" && x.params?.motivo === "partida";
}

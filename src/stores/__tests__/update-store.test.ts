import { beforeEach, describe, expect, it, vi } from "vitest";
import type { UpdateInfo } from "@/bindings/UpdateInfo";

const calls: { cmd: string; args: Record<string, unknown> }[] = [];
let next: UpdateInfo | null = null;
let failure: string | null = null;
let busyWithGame = false;
let onAndroid = false;
let onProgress: ((p: { hecho: number; total: number }) => void) | null = null;
vi.mock("@/lib/ipc", () => ({
	call: vi.fn(async (cmd: string, args: Record<string, unknown>) => {
		calls.push({ cmd, args });
		if (cmd === failure) throw { code: "Network", params: {} };
		if (cmd === "update_install" && busyWithGame)
			throw { code: "Busy", params: { motivo: "partida" } };
		switch (cmd) {
			case "update_status":
				return { soportada: true, actual: "2.3.0", instalaElSistema: onAndroid };
			case "update_check":
				return next;
			case "update_download":
				onProgress?.({ hecho: 50, total: 200 });
				return null;
			case "update_install":
				return null;
		}
		throw new Error(`orden inesperada ${cmd}`);
	}),
	on: vi.fn(async (_eventName: string, f: (p: { hecho: number; total: number }) => void) => {
		onProgress = f;
		return () => {
			onProgress = null;
		};
	}),
}));
vi.mock("@/stores/deck-store", () => ({
	saveNow: vi.fn(async () => {
		calls.push({ cmd: "guardarAhora", args: {} });
	}),
}));

import { useTable } from "@/stores/table-store";
import { useUpdate } from "@/stores/update-store";

const info = (version: string): UpdateInfo => ({
	version,
	actual: "2.3.0",
	notas: null,
	fecha: null,
	pidePermiso: false,
});
const orders = () => calls.map((l) => l.cmd);

describe("actualización de la app", () => {
	beforeEach(() => {
		calls.length = 0;
		next = null;
		failure = null;
		busyWithGame = false;
		onAndroid = false;
		useTable.setState({ activa: false });
		useUpdate.setState({
			alSalirDeLaMesa: false,
			instalaElSistema: false,
			soportada: null,
			actual: null,
			paso: "inactiva",
			info: null,
			progreso: null,
			error: null,
		});
	});

	it("pregunta a Rust una sola vez si se puede", async () => {
		expect(await useUpdate.getState().iniciar()).toBe(true);
		expect(await useUpdate.getState().iniciar()).toBe(true);
		expect(orders()).toEqual(["update_status"]);
		expect(useUpdate.getState().actual).toBe("2.3.0");
	});

	it("en Android sabe que lo instala el sistema", async () => {
		onAndroid = true;
		await useUpdate.getState().iniciar();
		expect(useUpdate.getState().instalaElSistema).toBe(true);
	});

	it("en Android, tras abrir el instalador vuelve a «lista» (por si se cancela)", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0"), instalaElSistema: true });
		await useUpdate.getState().instalar();
		expect(orders()).toEqual(["guardarAhora", "update_install"]);
		expect(useUpdate.getState().paso).toBe("lista");
	});

	it("sin sistema de por medio (escritorio) sigue «instalando» hasta que reinicia", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		await useUpdate.getState().instalar();
		expect(useUpdate.getState().paso).toBe("instalando");
	});

	it("sin versión nueva queda al día", async () => {
		expect(await useUpdate.getState().buscar()).toBeNull();
		expect(useUpdate.getState().paso).toBe("al-dia");
	});

	it("busca, baja la versión encontrada e instala tras guardar el deck", async () => {
		next = info("2.4.0");
		const a = useUpdate.getState();
		expect(await a.buscar()).toEqual(next);
		expect(useUpdate.getState().paso).toBe("disponible");
		expect(await useUpdate.getState().bajar()).toBe(true);
		expect(useUpdate.getState().paso).toBe("lista");
		expect(useUpdate.getState().progreso).toBeNull();
		await useUpdate.getState().instalar();
		expect(orders()).toEqual(["update_check", "update_download", "guardarAhora", "update_install"]);
		expect(calls[1].args).toEqual({ version: "2.4.0" });
		expect(calls[3].args).toEqual({ version: "2.4.0" });
	});

	it("ya bajada no vuelve a buscar", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		expect((await useUpdate.getState().buscar())?.version).toBe("2.4.0");
		expect(orders()).toEqual([]);
	});

	it("un fallo al bajar deja reintentarlo", async () => {
		next = info("2.4.0");
		failure = "update_download";
		await useUpdate.getState().buscar();
		expect(await useUpdate.getState().bajar()).toBe(false);
		const s = useUpdate.getState();
		expect(s.paso).toBe("disponible");
		expect(s.error).toEqual({ code: "Network", params: {} });
	});

	it("un fallo al instalar vuelve a «lista» y se lanza", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		failure = "update_install";
		await expect(useUpdate.getState().instalar()).rejects.toEqual({
			code: "Network",
			params: {},
		});
		expect(useUpdate.getState().paso).toBe("lista");
	});

	it("sin red al buscar no inventa una versión", async () => {
		failure = "update_check";
		expect(await useUpdate.getState().buscar()).toBeNull();
		expect(useUpdate.getState().paso).toBe("inactiva");
	});

	it("con la mesa abierta no instala: espera a salir de ella", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		useTable.setState({ activa: true });
		await useUpdate.getState().instalar();
		const s = useUpdate.getState();
		expect(s.alSalirDeLaMesa).toBe(true);
		expect(s.paso).toBe("lista");
		expect(orders()).toEqual([]);
	});

	it("si Rust dice que hay una partida abierta, también espera y no falla", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		busyWithGame = true;
		await useUpdate.getState().instalar();
		const s = useUpdate.getState();
		expect(s.alSalirDeLaMesa).toBe(true);
		expect(s.paso).toBe("lista");
		expect(s.error).toBeNull();
	});
});

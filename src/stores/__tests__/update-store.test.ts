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
		throw new Error(`unexpected command ${cmd}`);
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

describe("app update", () => {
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

	it("asks Rust only once whether it can", async () => {
		expect(await useUpdate.getState().iniciar()).toBe(true);
		expect(await useUpdate.getState().iniciar()).toBe(true);
		expect(orders()).toEqual(["update_status"]);
		expect(useUpdate.getState().actual).toBe("2.3.0");
	});

	it("on Android it knows the system installs it", async () => {
		onAndroid = true;
		await useUpdate.getState().iniciar();
		expect(useUpdate.getState().instalaElSistema).toBe(true);
	});

	it("on Android, after opening the installer it goes back to «ready» (in case it is cancelled)", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0"), instalaElSistema: true });
		await useUpdate.getState().instalar();
		expect(orders()).toEqual(["guardarAhora", "update_install"]);
		expect(useUpdate.getState().paso).toBe("lista");
	});

	it("without a system in between (desktop) it stays «installing» until it restarts", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		await useUpdate.getState().instalar();
		expect(useUpdate.getState().paso).toBe("instalando");
	});

	it("without a new version it is up to date", async () => {
		expect(await useUpdate.getState().buscar()).toBeNull();
		expect(useUpdate.getState().paso).toBe("al-dia");
	});

	it("checks, downloads the version found and installs after saving the deck", async () => {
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

	it("already downloaded, does not check again", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		expect((await useUpdate.getState().buscar())?.version).toBe("2.4.0");
		expect(orders()).toEqual([]);
	});

	it("a download failure allows retrying", async () => {
		next = info("2.4.0");
		failure = "update_download";
		await useUpdate.getState().buscar();
		expect(await useUpdate.getState().bajar()).toBe(false);
		const s = useUpdate.getState();
		expect(s.paso).toBe("disponible");
		expect(s.error).toEqual({ code: "Network", params: {} });
	});

	it("an install failure goes back to «ready» and is thrown", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		failure = "update_install";
		await expect(useUpdate.getState().instalar()).rejects.toEqual({
			code: "Network",
			params: {},
		});
		expect(useUpdate.getState().paso).toBe("lista");
	});

	it("without network when checking it does not invent a version", async () => {
		failure = "update_check";
		expect(await useUpdate.getState().buscar()).toBeNull();
		expect(useUpdate.getState().paso).toBe("inactiva");
	});

	it("with the table open it does not install: it waits until you leave it", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		useTable.setState({ activa: true });
		await useUpdate.getState().instalar();
		const s = useUpdate.getState();
		expect(s.alSalirDeLaMesa).toBe(true);
		expect(s.paso).toBe("lista");
		expect(orders()).toEqual([]);
	});

	it("if Rust says there is an open game, it also waits and does not fail", async () => {
		useUpdate.setState({ paso: "lista", info: info("2.4.0") });
		busyWithGame = true;
		await useUpdate.getState().instalar();
		const s = useUpdate.getState();
		expect(s.alSalirDeLaMesa).toBe(true);
		expect(s.paso).toBe("lista");
		expect(s.error).toBeNull();
	});
});

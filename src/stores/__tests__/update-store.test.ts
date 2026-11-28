import { beforeEach, describe, expect, it, vi } from "vitest";
import type { UpdateInfo } from "@/bindings/UpdateInfo";

const calls: { cmd: string; args: Record<string, unknown> }[] = [];
let next: UpdateInfo | null = null;
let failure: string | null = null;
let busyWithGame = false;
let onAndroid = false;
let onProgress: ((p: { done: number; total: number }) => void) | null = null;
vi.mock("@/lib/ipc", () => ({
	call: vi.fn(async (cmd: string, args: Record<string, unknown>) => {
		calls.push({ cmd, args });
		if (cmd === failure) throw { code: "Network", params: {} };
		if (cmd === "update_install" && busyWithGame)
			throw { code: "Busy", params: { reason: "game_open" } };
		switch (cmd) {
			case "update_status":
				return { supported: true, current: "2.3.0", systemInstalls: onAndroid };
			case "update_check":
				return next;
			case "update_download":
				onProgress?.({ done: 50, total: 200 });
				return null;
			case "update_install":
				return null;
		}
		throw new Error(`unexpected command ${cmd}`);
	}),
	on: vi.fn(async (_eventName: string, f: (p: { done: number; total: number }) => void) => {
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
	current: "2.3.0",
	notes: null,
	date: null,
	needsPermission: false,
});
const orders = () => calls.map((l) => l.cmd);

describe("app update", () => {
	beforeEach(() => {
		calls.length = 0;
		next = null;
		failure = null;
		busyWithGame = false;
		onAndroid = false;
		useTable.setState({ isActive: false });
		useUpdate.setState({
			onLeaveTable: false,
			systemInstalls: false,
			supported: null,
			actual: null,
			step: "inactiva",
			info: null,
			progress: null,
			error: null,
		});
	});

	it("asks Rust only once whether it can", async () => {
		expect(await useUpdate.getState().start()).toBe(true);
		expect(await useUpdate.getState().start()).toBe(true);
		expect(orders()).toEqual(["update_status"]);
		expect(useUpdate.getState().actual).toBe("2.3.0");
	});

	it("on Android it knows the system installs it", async () => {
		onAndroid = true;
		await useUpdate.getState().start();
		expect(useUpdate.getState().systemInstalls).toBe(true);
	});

	it("on Android, after opening the installer it goes back to «ready» (in case it is cancelled)", async () => {
		useUpdate.setState({ step: "lista", info: info("2.4.0"), systemInstalls: true });
		await useUpdate.getState().install();
		expect(orders()).toEqual(["guardarAhora", "update_install"]);
		expect(useUpdate.getState().step).toBe("lista");
	});

	it("without a system in between (desktop) it stays «installing» until it restarts", async () => {
		useUpdate.setState({ step: "lista", info: info("2.4.0") });
		await useUpdate.getState().install();
		expect(useUpdate.getState().step).toBe("instalando");
	});

	it("without a new version it is up to date", async () => {
		expect(await useUpdate.getState().search()).toBeNull();
		expect(useUpdate.getState().step).toBe("al-dia");
	});

	it("checks, downloads the version found and installs after saving the deck", async () => {
		next = info("2.4.0");
		const a = useUpdate.getState();
		expect(await a.search()).toEqual(next);
		expect(useUpdate.getState().step).toBe("disponible");
		expect(await useUpdate.getState().download()).toBe(true);
		expect(useUpdate.getState().step).toBe("lista");
		expect(useUpdate.getState().progress).toBeNull();
		await useUpdate.getState().install();
		expect(orders()).toEqual(["update_check", "update_download", "guardarAhora", "update_install"]);
		expect(calls[1].args).toEqual({ version: "2.4.0" });
		expect(calls[3].args).toEqual({ version: "2.4.0" });
	});

	it("already downloaded, does not check again", async () => {
		useUpdate.setState({ step: "lista", info: info("2.4.0") });
		expect((await useUpdate.getState().search())?.version).toBe("2.4.0");
		expect(orders()).toEqual([]);
	});

	it("a download failure allows retrying", async () => {
		next = info("2.4.0");
		failure = "update_download";
		await useUpdate.getState().search();
		expect(await useUpdate.getState().download()).toBe(false);
		const s = useUpdate.getState();
		expect(s.step).toBe("disponible");
		expect(s.error).toEqual({ code: "Network", params: {} });
	});

	it("an install failure goes back to «ready» and is thrown", async () => {
		useUpdate.setState({ step: "lista", info: info("2.4.0") });
		failure = "update_install";
		await expect(useUpdate.getState().install()).rejects.toEqual({
			code: "Network",
			params: {},
		});
		expect(useUpdate.getState().step).toBe("lista");
	});

	it("without network when checking it does not invent a version", async () => {
		failure = "update_check";
		expect(await useUpdate.getState().search()).toBeNull();
		expect(useUpdate.getState().step).toBe("inactiva");
	});

	it("with the table open it does not install: it waits until you leave it", async () => {
		useUpdate.setState({ step: "lista", info: info("2.4.0") });
		useTable.setState({ isActive: true });
		await useUpdate.getState().install();
		const s = useUpdate.getState();
		expect(s.onLeaveTable).toBe(true);
		expect(s.step).toBe("lista");
		expect(orders()).toEqual([]);
	});

	it("if Rust says there is an open game, it also waits and does not fail", async () => {
		useUpdate.setState({ step: "lista", info: info("2.4.0") });
		busyWithGame = true;
		await useUpdate.getState().install();
		const s = useUpdate.getState();
		expect(s.onLeaveTable).toBe(true);
		expect(s.step).toBe("lista");
		expect(s.error).toBeNull();
	});
});

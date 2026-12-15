import { describe, expect, it } from "vitest";
import { moveStorageKeys } from "../storage-keys";

function storage(initial: Record<string, string>) {
	const data = new Map(Object.entries(initial));
	const s = {
		get length() {
			return data.size;
		},
		key: (i: number) => [...data.keys()][i] ?? null,
		getItem: (k: string) => data.get(k) ?? null,
		setItem: (k: string, v: string) => void data.set(k, v),
		removeItem: (k: string) => void data.delete(k),
		clear: () => data.clear(),
	} as Storage;
	return { s, all: () => Object.fromEntries(data) };
}

describe("the localStorage keys of earlier versions", () => {
	it("move to the current prefix, panel sizes included", () => {
		const { s, all } = storage({
			"proxybuilder.preferencias": "{}",
			"proxybuilder.lang": "ja",
			"react-resizable-panels:proxybuilder.paneles": "[1]",
			other: "x",
		});
		moveStorageKeys(s);
		const moved = {
			"tapete.preferencias": "{}",
			"tapete.lang": "ja",
			"react-resizable-panels:tapete.paneles": "[1]",
			other: "x",
		};
		expect(all()).toEqual(moved);
		moveStorageKeys(s);
		expect(all()).toEqual(moved);
	});

	it("never overwrite a current one", () => {
		const { s, all } = storage({ "proxybuilder.lang": "ja", "tapete.lang": "es" });
		moveStorageKeys(s);
		expect(all()).toEqual({ "tapete.lang": "es" });
	});

	it("keep the theme each person had", () => {
		const { s, all } = storage({
			"proxybuilder.theme": "claude",
			"proxybuilder.heraFiligree": "1",
		});
		moveStorageKeys(s);
		expect(all()).toEqual({ "tapete.theme": "claude", "tapete.heraFiligree": "1" });
	});
});

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { addMacBuilds } from "../release-macos.mjs";
import { ANDROID_TARGET, withMac } from "../release-notes.mjs";

const SIGNATURE = "QUJDREVGR0hJSktMTU5PUA==";
const REPO = "o/r";
const latest = () => ({
	version: "4.4.0",
	notes: "My notes",
	pub_date: "2026-12-24T00:00:00Z",
	platforms: { "linux-x86_64": { signature: "a", url: "u" }, [ANDROID_TARGET]: { signature: "b" } },
});

/** A release in memory that answers like `gh`. `onUpload` lets another writer get in the way. */
function release({ isDraft = false, mac = ["aarch64", "x64"], onUpload } = {}) {
	const state = { json: latest(), uploads: 0, isDraft };
	const files = ["latest.json", ...mac.flatMap((m) => [m, `${m}.sig`])].map((n) =>
		n === "latest.json" ? n : n.replace(/^(aarch64|x64)/, "Tapete_$1.app.tar.gz"),
	);
	const gh = (_, what, ...args) => {
		if (what === "view") {
			return JSON.stringify({ isDraft: state.isDraft, assets: files.map((name) => ({ name })) });
		}
		if (what === "download") {
			const folder = args[args.indexOf("--dir") + 1];
			args.forEach((a, i) => {
				if (args[i - 1] !== "--pattern") return;
				writeFileSync(
					join(folder, a),
					a === "latest.json" ? JSON.stringify(state.json) : SIGNATURE,
				);
			});
			return "";
		}
		if (what === "upload") {
			state.uploads++;
			state.json = JSON.parse(readFileSync(args[1], "utf8"));
			onUpload?.(state);
			return "";
		}
		throw new Error(`gh ${what}?`);
	};
	return { state, gh };
}
const add = (gh, more) => addMacBuilds({ gh, version: "4.4.0", repo: REPO, wait: 0, ...more });

describe("addMacBuilds", () => {
	it("adds both architectures and keeps the notes, the date and the other systems", async () => {
		const { state, gh } = release();
		expect(await add(gh)).toEqual(["aarch64", "x86_64"]);
		const { platforms, ...rest } = state.json;
		expect(rest).toEqual({ version: "4.4.0", notes: "My notes", pub_date: "2026-12-24T00:00:00Z" });
		expect(Object.keys(platforms).sort()).toEqual(
			[
				ANDROID_TARGET,
				"darwin-aarch64",
				"darwin-aarch64-app",
				"darwin-x86_64",
				"darwin-x86_64-app",
				"linux-x86_64",
			].sort(),
		);
		expect(platforms["darwin-x86_64"]).toEqual({
			signature: SIGNATURE,
			url: "https://github.com/o/r/releases/download/v4.4.0/Tapete_x64.app.tar.gz",
		});
	});

	it("a second time it writes nothing", async () => {
		const { state, gh } = release();
		await add(gh);
		const { uploads } = state;
		await add(gh);
		expect(state.uploads).toBe(uploads);
	});

	it("only the architecture that is ready; without any, it touches nothing", async () => {
		const one = release({ mac: ["aarch64"] });
		expect(await add(one.gh)).toEqual(["aarch64"]);
		expect(one.state.json.platforms["darwin-x86_64"]).toBeUndefined();
		const none = release({ mac: [] });
		expect(await add(none.gh)).toEqual([]);
		expect(none.state.uploads).toBe(0);
	});

	it("GitHub does not touch a draft: publishing it does", async () => {
		const { state, gh } = release({ isDraft: true });
		expect(await add(gh, { onlyPublished: true })).toBeNull();
		expect(state.uploads).toBe(0);
		expect(await add(gh)).toEqual(["aarch64", "x86_64"]);
	});

	it("if another writer steps on it, it puts them back", async () => {
		const { state, gh } = release({
			onUpload: (s) => {
				if (s.uploads === 1) s.json = latest();
			},
		});
		expect(await add(gh)).toEqual(["aarch64", "x86_64"]);
		expect(state.uploads).toBe(2);
		expect(state.json.platforms["darwin-aarch64"]).toBeDefined();
	});

	it("a passing failure is tried again; one that stays is told", async () => {
		const { state, gh } = release();
		let failures = 2;
		const flaky = (...p) => {
			if (failures-- > 0) throw new Error("no assets match the file pattern");
			return gh(...p);
		};
		expect(await add(flaky)).toEqual(["aarch64", "x86_64"]);
		expect(state.uploads).toBe(1);
		await expect(
			add(() => {
				throw new Error("HTTP 500");
			}),
		).rejects.toThrow("HTTP 500");
	});
});

describe("withMac", () => {
	it("fails with another version or an empty signature", () => {
		const json = JSON.stringify(latest());
		expect(() => withMac(json, "4.4.1", REPO, { aarch64: SIGNATURE })).toThrow("4.4.1");
		expect(() => withMac(json, "4.4.0", REPO, { aarch64: " " })).toThrow("Tapete_aarch64");
	});
});

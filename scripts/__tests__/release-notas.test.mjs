import { describe, expect, it } from "vitest";
import {
	componer,
	conAndroid,
	ErrorDeUso,
	fallosDeRelease,
	leerArgs,
	limpiarNotas,
	nombreApk,
	notasDelActualizador,
	plantilla,
	TEXTO_FIJO,
} from "../release-notas.mjs";

describe("leerArgs", () => {
	it("reads the bump type and the options without a value", () => {
		expect(leerArgs(["patch", "--dry", "--publicar"])).toMatchObject({
			tipo: "patch",
			dry: true,
			publicarYa: true,
			sinNotas: false,
		});
	});

	it("the value of --notas is not taken for the bump type", () => {
		const r = leerArgs(["--notas", "Fixes", "minor"]);
		expect(r.tipo).toBe("minor");
		expect(r.notas).toBe("Fixes");
		expect(leerArgs(["1.4.0", "--notas-fichero", "notes.md"]).notasFichero).toBe("notes.md");
	});

	it("fails on unknown, valueless or incompatible options", () => {
		expect(() => leerArgs(["patch", "--nota", "x"])).toThrow(ErrorDeUso);
		expect(() => leerArgs(["patch", "--notas"])).toThrow(ErrorDeUso);
		expect(() => leerArgs(["patch", "--notas", "--dry"])).toThrow(ErrorDeUso);
		expect(() => leerArgs(["patch", "--notas", "x", "--sin-notas"])).toThrow(ErrorDeUso);
		expect(() => leerArgs(["patch", "minor"])).toThrow(ErrorDeUso);
	});
});

describe("notes", () => {
	it("the whole template is a comment: once cleaned it is empty", () => {
		const p = plantilla("2.3.0", ["abc123 A fix", "def456 Something else"]);
		expect(p).toContain("abc123 A fix");
		expect(limpiarNotas(p)).toBe("");
		expect(limpiarNotas(`${p}## News\n\n- Better OCR\n`)).toBe("## News\n\n- Better OCR");
	});

	it("the fixed text goes below the notes", () => {
		expect(componer("Hello")).toBe(`Hello\n\n${TEXTO_FIJO}\n`);
		expect(componer("<!-- nothing -->")).toBe(`${TEXTO_FIJO}\n`);
	});
});

describe("latest.json", () => {
	const json = JSON.stringify({
		version: "2.4.0",
		notes: TEXTO_FIJO,
		pub_date: "2026-10-20T10:00:00Z",
		platforms: { "linux-x86_64-deb": { signature: "x", url: "u" } },
	});

	it("changes only the notes", () => {
		const r = JSON.parse(notasDelActualizador(json, "2.4.0", "<!-- c -->\n- Better OCR\n"));
		expect(r.notes).toBe("- Better OCR");
		expect(r.platforms["linux-x86_64-deb"]).toEqual({ signature: "x", url: "u" });
		expect(r.pub_date).toBe("2026-10-20T10:00:00Z");
	});

	it("without notes leaves them empty", () => {
		expect(JSON.parse(notasDelActualizador(json, "2.4.0", null)).notes).toBe("");
	});

	it("does not touch the one of another version", () => {
		expect(() => notasDelActualizador(json, "2.5.0", "x")).toThrow();
	});
});

describe("Android entry in latest.json", () => {
	const json = JSON.stringify({
		version: "2.4.0",
		notes: "x",
		pub_date: "2026-10-20T10:00:00Z",
		platforms: { "linux-x86_64-deb": { signature: "x", url: "u" } },
	});
	const signature = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQ==\n";

	it("adds android-aarch64 with the APK URL and the signature, leaving the rest alone", () => {
		const r = JSON.parse(conAndroid(json, "2.4.0", "PoolFlamingo/proxy-builder", signature));
		expect(r.platforms["android-aarch64"]).toEqual({
			signature: "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQ==",
			url: "https://github.com/PoolFlamingo/proxy-builder/releases/download/v2.4.0/Tapete_2.4.0_android-arm64.apk",
		});
		expect(r.platforms["linux-x86_64-deb"]).toEqual({ signature: "x", url: "u" });
		expect(r.notes).toBe("x");
		expect(r.pub_date).toBe("2026-10-20T10:00:00Z");
	});

	it("doing it again duplicates nothing", () => {
		const once = conAndroid(json, "2.4.0", "a/b", signature);
		expect(conAndroid(once, "2.4.0", "a/b", signature)).toBe(once);
	});

	it("fails with another version or without a signature", () => {
		expect(() => conAndroid(json, "2.5.0", "a/b", signature)).toThrow();
		expect(() => conAndroid(json, "2.4.0", "a/b", "")).toThrow();
		expect(() => conAndroid(json, "2.4.0", "a/b", "this is not base64!")).toThrow();
	});

	it("the APK name carries the version and arm64", () => {
		expect(nombreApk("3.2.4")).toBe("Tapete_3.2.4_android-arm64.apk");
	});
});

describe("what has failed in release.yml", () => {
	const build = (n, conclusion) => ({ name: `build (${n})`, conclusion });

	it("only Android: the desktop goes on", () => {
		expect(
			fallosDeRelease([
				build("ubuntu-22.04, ", "success"),
				build("windows-latest, ", "success"),
				{ name: "android", conclusion: "failure" },
			]),
		).toEqual({ escritorio: [], android: true });
	});

	it("a desktop job: it says which one, and the skipped Android does not count", () => {
		expect(
			fallosDeRelease([
				build("ubuntu-22.04, ", "success"),
				build("windows-latest, ", "failure"),
				build("macos-latest, --target x86_64-apple-darwin", "cancelled"),
				{ name: "android", conclusion: "skipped" },
			]),
		).toEqual({
			escritorio: [
				"build (windows-latest, )",
				"build (macos-latest, --target x86_64-apple-darwin)",
			],
			android: false,
		});
	});

	it("all fine or no data: nothing", () => {
		expect(
			fallosDeRelease([build("a", "success"), { name: "android", conclusion: "success" }]),
		).toEqual({ escritorio: [], android: false });
		expect(fallosDeRelease(undefined)).toEqual({ escritorio: [], android: false });
	});
});

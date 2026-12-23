import { describe, expect, it } from "vitest";
import {
	apkName,
	cleanNotes,
	compose,
	FIXED_TEXT,
	failedJobs,
	hadNoRunner,
	readArgs,
	releaseFailures,
	template,
	UsageError,
	updaterNotes,
	withAndroid,
} from "../release-notes.mjs";

describe("readArgs", () => {
	it("reads the bump type and the options without a value", () => {
		expect(readArgs(["patch", "--dry", "--publish"])).toMatchObject({
			bump: "patch",
			dry: true,
			publishNow: true,
			noNotes: false,
		});
	});

	it("the value of --notes is not taken for the bump type", () => {
		const r = readArgs(["--notes", "Fixes", "minor"]);
		expect(r.bump).toBe("minor");
		expect(r.notes).toBe("Fixes");
		expect(readArgs(["1.4.0", "--notes-file", "notes.md"]).notesFile).toBe("notes.md");
	});

	it("fails on unknown, valueless or incompatible options", () => {
		expect(() => readArgs(["patch", "--nota", "x"])).toThrow(UsageError);
		expect(() => readArgs(["patch", "--notes"])).toThrow(UsageError);
		expect(() => readArgs(["patch", "--notes", "--dry"])).toThrow(UsageError);
		expect(() => readArgs(["patch", "--notes", "x", "--no-notes"])).toThrow(UsageError);
		expect(() => readArgs(["patch", "minor"])).toThrow(UsageError);
	});
});

describe("notes", () => {
	it("the whole template is a comment: once cleaned it is empty", () => {
		const p = template("2.3.0", ["abc123 A fix", "def456 Something else"]);
		expect(p).toContain("abc123 A fix");
		expect(cleanNotes(p)).toBe("");
		expect(cleanNotes(`${p}## News\n\n- Better OCR\n`)).toBe("## News\n\n- Better OCR");
	});

	it("the fixed text goes below the notes", () => {
		expect(compose("Hello")).toBe(`Hello\n\n${FIXED_TEXT}\n`);
		expect(compose("<!-- nothing -->")).toBe(`${FIXED_TEXT}\n`);
	});
});

describe("latest.json", () => {
	const json = JSON.stringify({
		version: "2.4.0",
		notes: FIXED_TEXT,
		pub_date: "2026-10-20T10:00:00Z",
		platforms: { "linux-x86_64-deb": { signature: "x", url: "u" } },
	});

	it("changes only the notes", () => {
		const r = JSON.parse(updaterNotes(json, "2.4.0", "<!-- c -->\n- Better OCR\n"));
		expect(r.notes).toBe("- Better OCR");
		expect(r.platforms["linux-x86_64-deb"]).toEqual({ signature: "x", url: "u" });
		expect(r.pub_date).toBe("2026-10-20T10:00:00Z");
	});

	it("without notes leaves them empty", () => {
		expect(JSON.parse(updaterNotes(json, "2.4.0", null)).notes).toBe("");
	});

	it("does not touch the one of another version", () => {
		expect(() => updaterNotes(json, "2.5.0", "x")).toThrow();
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
		const r = JSON.parse(withAndroid(json, "2.4.0", "PoolFlamingo/tapete", signature));
		expect(r.platforms["android-aarch64"]).toEqual({
			signature: "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQ==",
			url: "https://github.com/PoolFlamingo/tapete/releases/download/v2.4.0/Tapete_2.4.0_android-arm64.apk",
		});
		expect(r.platforms["linux-x86_64-deb"]).toEqual({ signature: "x", url: "u" });
		expect(r.notes).toBe("x");
		expect(r.pub_date).toBe("2026-10-20T10:00:00Z");
	});

	it("doing it again duplicates nothing", () => {
		const once = withAndroid(json, "2.4.0", "a/b", signature);
		expect(withAndroid(once, "2.4.0", "a/b", signature)).toBe(once);
	});

	it("fails with another version or without a signature", () => {
		expect(() => withAndroid(json, "2.5.0", "a/b", signature)).toThrow();
		expect(() => withAndroid(json, "2.4.0", "a/b", "")).toThrow();
		expect(() => withAndroid(json, "2.4.0", "a/b", "this is not base64!")).toThrow();
	});

	it("the APK name carries the version and arm64", () => {
		expect(apkName("3.2.4")).toBe("Tapete_3.2.4_android-arm64.apk");
	});
});

describe("what has failed in release.yml", () => {
	const build = (n, conclusion) => ({ name: `build (${n})`, conclusion });

	it("only Android: the desktop goes on", () => {
		expect(
			releaseFailures([
				build("ubuntu-22.04, ", "success"),
				build("windows-latest, ", "success"),
				{ name: "android", conclusion: "failure" },
			]),
		).toEqual({ desktop: [], android: true });
	});

	it("a desktop job: it says which one, and the skipped Android does not count", () => {
		expect(
			releaseFailures([
				build("ubuntu-22.04, ", "success"),
				build("windows-latest, ", "failure"),
				build("macos-latest, --target x86_64-apple-darwin", "cancelled"),
				{ name: "android", conclusion: "skipped" },
			]),
		).toEqual({
			desktop: ["build (windows-latest, )", "build (macos-latest, --target x86_64-apple-darwin)"],
			android: false,
		});
	});

	it("all fine or no data: nothing", () => {
		expect(
			releaseFailures([build("a", "success"), { name: "android", conclusion: "success" }]),
		).toEqual({ desktop: [], android: false });
		expect(releaseFailures(undefined)).toEqual({ desktop: [], android: false });
	});
});

describe("hadNoRunner", () => {
	it("GitHub had no machine: its message among the annotations", () => {
		expect(
			hadNoRunner([
				"The job was not acquired by Runner of type hosted even after multiple attempts",
				"Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.",
			]),
		).toBe(true);
	});

	it("cancelled by hand, a real failure or no data: no", () => {
		expect(hadNoRunner(["The run was canceled by @someone."])).toBe(false);
		expect(hadNoRunner(["Process completed with exit code 1."])).toBe(false);
		// The capacity notice alone also comes with jobs that did get a machine.
		expect(
			hadNoRunner(["Due to capacity constraints, jobs may experience longer queue times."]),
		).toBe(false);
		expect(hadNoRunner([])).toBe(false);
		expect(hadNoRunner(undefined)).toBe(false);
	});
});

describe("failedJobs", () => {
	it("keeps the whole job, and leaves out the good, skipped and unfinished ones", () => {
		const cancelled = { name: "a", conclusion: "cancelled", databaseId: 7 };
		expect(
			failedJobs([
				cancelled,
				{ name: "b", conclusion: "success" },
				{ name: "c", conclusion: "skipped" },
				{ name: "d", conclusion: "" },
			]),
		).toEqual([cancelled]);
		expect(failedJobs(undefined)).toEqual([]);
	});
});

import { describe, expect, it } from "vitest";
import { unmarkedLines } from "../sin-hover-solo.mjs";

describe("unmarkedLines", () => {
	it("catches an onPointerEnter without a comment", () => {
		expect(unmarkedLines("<div\n  onPointerEnter={f}\n/>")).toEqual([2]);
	});
	it("lets it through with the comment on the lines before", () => {
		expect(
			unmarkedLines("<div\n  // touch: one tap\n  onPointerEnter={f}\n  onPointerLeave={g}\n/>"),
		).toEqual([]);
	});
	it("catches a contextmenu addEventListener", () => {
		expect(unmarkedLines('window.addEventListener("contextmenu", f);')).toEqual([1]);
		expect(
			unmarkedLines('// touch: not needed\nwindow.addEventListener("contextmenu", f);'),
		).toEqual([]);
	});
	it("ignores comments and onPointerDown", () => {
		expect(unmarkedLines("// onPointerEnter = thing\n<div onPointerDown={f} />")).toEqual([]);
	});
});

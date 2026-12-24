// @vitest-environment happy-dom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CardView } from "@/bindings/CardView";
import { LanguageProvider } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import { EditablePtRow, PtDialog } from "../dialogs/pt-dialog";

const perform = vi.hoisted(() => vi.fn(async () => true));
vi.mock("../actions", async (original) => ({
	...(await original<typeof import("../actions")>()),
	perform,
}));

let root: Root;
let host: HTMLDivElement;
const onChange = vi.fn();

function render(value: [number, number] | null | "mixed") {
	act(() =>
		root.render(
			<LanguageProvider>
				<EditablePtRow name="Set" value={value} removable onChange={onChange} />
				<button type="button" id="outside">
					x
				</button>
			</LanguageProvider>,
		),
	);
	const [power, toughness] = [...host.querySelectorAll("input")];
	return { power, toughness } as { power: HTMLInputElement; toughness: HTMLInputElement };
}

function write(field: HTMLInputElement, text: string) {
	act(() => {
		field.focus();
		Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(field, text);
		field.dispatchEvent(new Event("input", { bubbles: true }));
	});
}
const goTo = (el: HTMLElement) => act(() => el.focus());
const outside = () => host.querySelector("#outside") as HTMLButtonElement;

beforeEach(() => {
	onChange.mockClear();
	host = document.createElement("div");
	document.body.append(host);
	root = createRoot(host);
});
afterEach(() => {
	act(() => root.unmount());
	host.remove();
});

describe("EditablePtRow", () => {
	it("is sent once, on leaving the row and not between its two fields", () => {
		const { power, toughness } = render(null);
		write(power, "4");
		goTo(toughness);
		expect(onChange).not.toHaveBeenCalled();
		write(toughness, "4");
		goTo(outside());
		expect(onChange.mock.calls).toEqual([[[4, 4]]]);
	});

	it("passing over a row where the cards differ changes nothing", () => {
		const { power, toughness } = render("mixed");
		expect([power.value, toughness.value]).toEqual(["", ""]);
		goTo(power);
		goTo(toughness);
		goTo(outside());
		expect(onChange).not.toHaveBeenCalled();
	});

	it("with only one number it is not sent: the other is marked", () => {
		const { power, toughness } = render("mixed");
		write(power, "4");
		goTo(outside());
		expect(onChange).not.toHaveBeenCalled();
		expect(toughness.getAttribute("aria-invalid")).toBe("true");
	});
});

describe("PtDialog", () => {
	it("sets the same on all the chosen cards, in one action, without those that are gone", () => {
		const card = (id: number, fixed: [number, number] | null) =>
			({ id, origin: null, pt: { others: [0, 0], untilEndOfTurn: [0, 0], fixed } }) as unknown;
		useTable.setState({
			cards: { 1: card(1, null), 2: card(2, [2, 2]) } as Record<number, CardView>,
		});
		act(() =>
			root.render(
				<LanguageProvider>
					<PtDialog cards={[1, 2, 3]} />
				</LanguageProvider>,
			),
		);
		const inputs = [...document.querySelectorAll<HTMLInputElement>('[role="dialog"] input')];
		expect(inputs.map((x) => x.value)).toEqual(["0", "0", "0", "0", "", ""]);
		const [power, toughness] = inputs.slice(4) as [HTMLInputElement, HTMLInputElement];
		write(power, "4");
		write(toughness, "4");
		act(() => {
			toughness.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
		});
		expect(perform.mock.calls).toEqual([
			[{ type: "setPt", cards: [1, 2], row: "fixed", value: [4, 4] }],
		]);
	});
});

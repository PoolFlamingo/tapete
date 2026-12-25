// @vitest-environment happy-dom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AdaptiveDialog } from "@/components/adaptive-dialog";
import { ContextualContent } from "@/components/contextual-content";
import { LanguageProvider } from "@/components/language-provider";
import { ContextMenu, ContextMenuItem, ContextMenuTrigger } from "@/components/ui/context-menu";
import { Dialog, DialogTitle } from "@/components/ui/dialog";
import { selectOnFocus } from "@/lib/select-on-focus";

vi.mock("@/lib/form-factor", () => ({
	useFormFactor: () => ({ size: "phone", touch: true, horizontal: false }),
}));

let root: Root;
let host: HTMLDivElement;
beforeEach(() => {
	host = document.createElement("div");
	document.body.append(host);
	root = createRoot(host);
});
afterEach(() => {
	act(() => root.unmount());
	host.remove();
});
const byId = (id: string) => document.getElementById(id) as HTMLElement;
/** Longer than the timer with which Radix gives the focus back. */
const settle = () => act(() => new Promise((r) => setTimeout(r, 30)));

describe("the focus after a context menu", () => {
	const menu = (open: () => void) => (
		<>
			<button type="button" id="before">
				b
			</button>
			<input id="field" />
			<ContextMenu>
				<ContextMenuTrigger id="trigger">x</ContextMenuTrigger>
				<ContextualContent>
					<ContextMenuItem id="item" onSelect={open}>
						i
					</ContextMenuItem>
				</ContextualContent>
			</ContextMenu>
		</>
	);
	const choose = async () => {
		byId("before").focus();
		act(() => {
			byId("trigger").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true }));
		});
		await act(() => new Promise((r) => setTimeout(r, 300)));
		act(() => byId("item").click());
	};
	it("goes back to what had it", async () => {
		act(() => root.render(menu(() => {})));
		await choose();
		await settle();
		expect(document.activeElement?.id).toBe("before");
	});
	it("is not taken from the field that an option gave it to", async () => {
		act(() => root.render(menu(() => {})));
		await choose();
		byId("field").focus();
		await settle();
		expect(document.activeElement?.id).toBe("field");
	});
});

describe("AdaptiveDialog", () => {
	const dialog = (autoFocus: boolean) => (
		<LanguageProvider>
			<Dialog open>
				<AdaptiveDialog aria-describedby={undefined}>
					<DialogTitle>t</DialogTitle>
					<button type="button">first</button>
					<input id="field" autoFocus={autoFocus} />
				</AdaptiveDialog>
			</Dialog>
		</LanguageProvider>
	);
	it("with a finger the focus is the dialog's, unless a field asks for it", async () => {
		act(() => root.render(dialog(false)));
		await settle();
		expect(document.activeElement?.getAttribute("role")).toBe("dialog");
		act(() => root.render(null));
		act(() => root.render(dialog(true)));
		await settle();
		expect(document.activeElement?.id).toBe("field");
	});
});

describe("selectOnFocus", () => {
	it("selects again what the input method undoes, until something is typed", () => {
		act(() => root.render(<input id="field" defaultValue="12" onFocus={selectOnFocus} />));
		const field = byId("field") as HTMLInputElement;
		act(() => field.focus());
		const undo = () => {
			field.setSelectionRange(2, 2);
			document.dispatchEvent(new Event("selectionchange"));
			return field.selectionStart;
		};
		expect(undo()).toBe(0);
		field.dispatchEvent(new KeyboardEvent("keydown", { key: "5" }));
		expect(undo()).toBe(2);
	});
});

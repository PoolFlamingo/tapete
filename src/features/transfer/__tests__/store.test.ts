import { beforeEach, describe, expect, it } from "vitest";
import { useTransferUi } from "../store";

describe("the deck transfer dialog", () => {
	beforeEach(() => useTransferUi.getState().close());

	it("opens on “Send” by default, with the decks it is given", () => {
		useTransferUi.getState().openTransfer();
		expect(useTransferUi.getState().dialog).toEqual({ kind: "transfer", tab: "send", ids: [] });
		useTransferUi.getState().openTransfer({ tab: "receive", ids: ["a"] });
		expect(useTransferUi.getState().dialog).toEqual({
			kind: "transfer",
			tab: "receive",
			ids: ["a"],
		});
	});

	it("only one is open: importing a file closes the previous one", () => {
		useTransferUi.getState().openShare(["a", "b"]);
		expect(useTransferUi.getState().dialog?.kind).toBe("share");
		useTransferUi.getState().openImport("content://docs/1");
		expect(useTransferUi.getState().dialog).toEqual({
			kind: "import",
			path: "content://docs/1",
		});
		useTransferUi.getState().close();
		expect(useTransferUi.getState().dialog).toBeNull();
	});
});

import { create } from "zustand";
import type { PlayerId } from "@/bindings/PlayerId";

/**
 * **The order of the boards, chosen by hand** (split, grid, thumbnails): screen
 * only, for this table (by its seats) and as long as the app lasts. Without
 * one, `boardOrder` (one's own first online, the seats at a local table).
 */

/** `order` (the factory one) following `custom`: what `custom` does not name goes at the end. */
export function withCustomOrder(
	order: readonly PlayerId[],
	custom: readonly PlayerId[] | undefined,
): PlayerId[] {
	if (!custom || custom.length === 0) return [...order];
	const known = custom.filter((id) => order.includes(id));
	return [...known, ...order.filter((id) => !known.includes(id))];
}

/** `order` with `id` moved `delta` places (−1 earlier, +1 later), without leaving the list. */
export function moveBoard(order: readonly PlayerId[], id: PlayerId, delta: -1 | 1): PlayerId[] {
	const i = order.indexOf(id);
	const j = i + delta;
	if (i < 0 || j < 0 || j >= order.length) return [...order];
	const out = [...order];
	[out[i], out[j]] = [out[j] as PlayerId, out[i] as PlayerId];
	return out;
}

/** The key of a table: its seats. */
export const tableKey = (seats: readonly PlayerId[]) => seats.join(",");

type BoardOrders = {
	orders: Record<string, PlayerId[]>;
	set: (key: string, order: PlayerId[] | null) => void;
};

export const useBoardOrder = create<BoardOrders>((set) => ({
	orders: {},
	set: (key, order) =>
		set((s) => {
			const orders = { ...s.orders };
			if (order === null) delete orders[key];
			else orders[key] = order;
			return { orders };
		}),
}));

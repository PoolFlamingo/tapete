import { create } from "zustand";
import type { Currency } from "./texts";

/**
 * The currency of the prices (statistics and game lists): one choice for all of them,
 * remembered.
 */
const KEY = "proxybuilder.currency";

function stored(): Currency {
	try {
		return localStorage.getItem(KEY) === "usd" ? "usd" : "eur";
	} catch {
		return "eur";
	}
}

export const useCurrency = create<{ currency: Currency; setCurrency: (c: Currency) => void }>(
	(set) => ({
		currency: stored(),
		setCurrency: (currency) => {
			try {
				localStorage.setItem(KEY, currency);
			} catch {
				// Without storage it lasts as long as the app.
			}
			set({ currency });
		},
	}),
);

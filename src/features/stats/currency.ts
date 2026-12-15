import "@/lib/storage-keys";
import { create } from "zustand";
import type { PriceBasis } from "@/bindings/PriceBasis";
import type { Currency } from "./texts";

/**
 * The currency of the prices (statistics and game lists): one choice for all of them,
 * remembered.
 */
const KEY = "tapete.currency";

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

/**
 * Which printing each card is priced on (statistics, game lists and library): by default the
 * cheapest one, since the printing a deck has is often a promo or a foil-only one. Remembered.
 */
const BASIS_KEY = "tapete.priceBasis";

function storedBasis(): PriceBasis {
	try {
		const v = localStorage.getItem(BASIS_KEY);
		return v === "chosen" || v === "highest" ? v : "cheapest";
	} catch {
		return "cheapest";
	}
}

export const usePriceBasis = create<{ basis: PriceBasis; setBasis: (b: PriceBasis) => void }>(
	(set) => ({
		basis: storedBasis(),
		setBasis: (basis) => {
			try {
				localStorage.setItem(BASIS_KEY, basis);
			} catch {
				// Without storage it lasts as long as the app.
			}
			set({ basis });
		},
	}),
);

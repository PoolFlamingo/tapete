import { useEffect, useState } from "react";
import { call } from "@/lib/ipc";

/** Las sugerencias de nombres mientras se escribe (a los 200 ms de parar). */
export function useSuggestions(q: string) {
	const [suggestions, setSuggestions] = useState<string[]>([]);
	useEffect(() => {
		const text = q.trim();
		if (text.length < 2) return setSuggestions([]);
		let isCurrent = true;
		const id = setTimeout(() => {
			call("card_autocomplete", { q: text })
				.then((s) => isCurrent && setSuggestions(s.slice(0, 8)))
				.catch(() => isCurrent && setSuggestions([]));
		}, 200);
		return () => {
			isCurrent = false;
			clearTimeout(id);
		};
	}, [q]);
	return [suggestions, setSuggestions] as const;
}

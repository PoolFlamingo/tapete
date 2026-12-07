import { useEffect, useState } from "react";
import { useLang } from "@/components/language-provider";
import { useTable } from "@/stores/table-store";
import { useNoAnimations } from "./fps";
import { missedSince } from "./recent";
import { useScreen } from "./screen";

const SHOWN_MS = 10_000;

/**
 * «N things happened»: when the window loses focus and comes back, whoever was away sees at once
 * how many things others did meanwhile, and tapping the pill opens the log at the first of them.
 * Screen only, from the log (not the effects bus), so it also works with "Reduce animations".
 */
export function MissedPill() {
	const { t } = useLang();
	const calm = useNoAnimations();
	const [missed, setMissed] = useState<{ count: number; first: number } | null>(null);
	useEffect(() => {
		let since: number | null = null;
		const lastSeq = () => {
			const log = useTable.getState().log;
			return Number(log[log.length - 1]?.seq ?? 0);
		};
		const left = () => {
			since ??= lastSeq();
		};
		const back = () => {
			if (since === null) return;
			const { count, first } = missedSince(useTable.getState().log, since, useTable.getState().me);
			since = null;
			setMissed(count > 0 && first !== null ? { count, first } : null);
		};
		const visibility = () => (document.hidden ? left() : back());
		window.addEventListener("blur", left);
		window.addEventListener("focus", back);
		document.addEventListener("visibilitychange", visibility);
		return () => {
			window.removeEventListener("blur", left);
			window.removeEventListener("focus", back);
			document.removeEventListener("visibilitychange", visibility);
		};
	}, []);
	useEffect(() => {
		if (!missed) return;
		const id = setTimeout(() => setMissed(null), SHOWN_MS);
		return () => clearTimeout(id);
	}, [missed]);
	if (!missed) return null;
	return (
		<button
			type="button"
			onClick={() => {
				useScreen.getState().openLog({ player: null, seq: missed.first });
				setMissed(null);
			}}
			className={`absolute inset-x-0 top-16 z-[7000] mx-auto w-fit rounded-full border border-primary/60 bg-card px-3 py-1.5 text-xs font-medium shadow-lg ${calm ? "" : "animate-in fade-in slide-in-from-top-2"}`}
		>
			{t("{n} things happened", { n: missed.count })}
		</button>
	);
}

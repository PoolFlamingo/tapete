import { useEffect, useState } from "react";
import type { NearbyDevice } from "@/bindings/NearbyDevice";
import type { ReceiverState } from "@/bindings/ReceiverState";
import type { SenderState } from "@/bindings/SenderState";
import { type Events, on } from "@/lib/ipc";

/**
 * The state Rust holds for deck transfer, to paint it: the screen follows the events from the
 * moment it is mounted (Rust emits the state on opening “Receive” and on starting a send, and
 * closing the screen cancels it, so there is nothing earlier to read). It never decides it.
 */
function useRustEvent<E extends keyof Events, T extends Events[E]>(eventName: E): T | null {
	const [value, setValue] = useState<T | null>(null);
	useEffect(() => {
		let alive = true;
		let unlisten: (() => void) | undefined;
		void on(eventName, (v) => alive && setValue(v as T)).then((f) => {
			if (alive) unlisten = f;
			else f();
		});
		return () => {
			alive = false;
			unlisten?.();
		};
	}, [eventName]);
	return value;
}

/** How “Receive” is going. */
export function useReceiver(): ReceiverState | null {
	return useRustEvent("transfer://receiver");
}

/** How the send in progress is going. */
export function useSender(): SenderState | null {
	return useRustEvent("transfer://sender");
}

/** The devices on the local network waiting for a deck. */
export function useNearbyDevices(): NearbyDevice[] {
	return useRustEvent<"transfer://nearby", NearbyDevice[]>("transfer://nearby") ?? [];
}

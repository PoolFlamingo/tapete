import { useEffect, useState } from "react";
import type { EquipoCerca } from "@/bindings/EquipoCerca";
import type { ReceiverState } from "@/bindings/ReceiverState";
import type { SenderState } from "@/bindings/SenderState";
import { type Events, on } from "@/lib/ipc";

/**
 * El estado que Rust tiene de pasar decks, para pintarlo: la pantalla sigue
 * los eventos desde que se monta (Rust emite el estado al abrir «Recibir» y al
 * lanzar un envío, y cerrar la pantalla lo cancela, así que no hay nada
 * anterior que leer). Nunca lo decide ella.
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

/** Lo que va de «Recibir». */
export function useReceiver(): ReceiverState | null {
	return useRustEvent("pasar://receptor");
}

/** Lo que va del envío en marcha. */
export function useSender(): SenderState | null {
	return useRustEvent("pasar://emisor");
}

/** Los equipos de la red local que esperan un deck. */
export function useNearbyDevices(): EquipoCerca[] {
	return useRustEvent<"pasar://cerca", EquipoCerca[]>("pasar://cerca") ?? [];
}

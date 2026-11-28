import type { CardView } from "@/bindings/CardView";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Table } from "@/stores/table-store";

/**
 * La carta de arriba de la biblioteca de `jugador`, **si se pinta boca arriba**:
 * cuando se juega con la de arriba revelada, o cuando se acaba de revelar
 * («Revelar la de arriba», que la deja vista por todos hasta que se mueva o
 * se baraje). Mirarla (mirar, escrutar) no la enseña en la mesa.
 */
export function revealedTopCard(
	m: Pick<Table, "jugadores" | "zonas" | "cartas">,
	player: PlayerId,
): CardView | null {
	const id = m.zonas[`${player}:biblioteca`]?.visibles?.find(([i]) => i === 0)?.[1];
	const c = id === undefined ? undefined : m.cartas[id];
	if (!c) return null;
	return m.jugadores[player]?.deArribaRevelada || c.revelada ? c : null;
}

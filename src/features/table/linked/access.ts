import type { CardId } from "@/bindings/CardId";
import type { PlayerId } from "@/bindings/PlayerId";
import type { Table } from "@/stores/table-store";
import { actingSeat } from "../turn-control-logic";

/**
 * Who manages an effect or a hold (pausing it, ending it): whoever made it or controls its source;
 * at a local table, anyone. The same rule as the engine's (`resolve.rs::rules_over`): the screen
 * only avoids offering what would be refused.
 */
export function mayManage(m: Table, author: PlayerId, source: CardId | null): boolean {
	const me = actingSeat(m);
	if (me === null) return false;
	const closed =
		m.options?.othersBattlefieldProtected === true && m.options.everyoneTouchesEverything !== true;
	if (!closed || author === me) return true;
	return source !== null && m.cards[source]?.controller === me;
}

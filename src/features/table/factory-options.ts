import type { DeckKind } from "@/bindings/DeckKind";
import type { Format } from "@/bindings/Format";
import type { GameList } from "@/bindings/GameList";
import type { Options } from "@/bindings/Options";
import type { TeamMode } from "@/bindings/TeamMode";

/** Los valores de fábrica de un formato (lo mismo que `Opciones::de_fabrica` de Rust). */
export function factoryOptions(format: Format, players: number, teams?: TeamMode): Options {
	return {
		vidaInicial: teams?.tipo === "dosCabezas" ? 30 : format === "commander" ? 40 : 20,
		manoInicial: 7,
		mulligan: format === "commander" ? "londresPrimeroGratis" : "londres",
		primeroNoRoba: players <= 2,
		ayudas: {
			robarAlEmpezar: true,
			enderezarAlEmpezar: true,
			impuestoAutomatico: true,
			contadoresAlEntrar: true,
			avisarVidaCero: true,
		},
		limiteVeneno: 10,
		limiteComandante: 21,
		todosTocanTodo: false,
		campoAjenoProtegido: false,
	};
}

/**
 * El formato de fábrica para un deck: el elegido a mano (`manual`, que ya
 * trae también `DeckDetails.kind`) manda; si no, Commander si tiene una lista
 * para jugar con comandante, que lo dice sin dudas aunque el deck pase de largo
 * de 100 con alternativas; si no, el que deduce Rust de sus cartas.
 */
export function deckFormat(
	kind: DeckKind,
	lists: GameList[] | null,
	manual: DeckKind | null = null,
): Format {
	if (manual) kind = manual;
	else if (lists?.some((l) => l.comandantes.length > 0)) return "commander";
	return kind === "commander" ? "commander" : kind === "limited" ? "limited" : "constructed";
}

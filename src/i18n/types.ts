/**
 * Un plural: una forma por cada categoría de `Intl.PluralRules` del idioma
 * (`pnpm idiomas` comprueba que estén todas). Se elige con la variable `n`.
 */
export type Plural = {
	zero?: string;
	one?: string;
	two?: string;
	few?: string;
	many?: string;
	other: string;
};

export type Translation = string | Plural;

/** A dictionary, indexed by the English source string. */
export type Dictionary = Record<string, Translation>;

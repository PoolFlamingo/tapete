/**
 * A plural: one form for each `Intl.PluralRules` category of the language (`pnpm idiomas`
 * checks that they are all there). Chosen with the variable `n`.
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

// Saved positions use a match handle. Puzzles use the copy's opening
// location until the engine assigns handles.
export type AbilityUse = { copy: string; mode?: string | number; count: number }
export const abilityPrefix = 'ability:'
export const abilityKind = (copy: string, mode?: string | number) =>
  abilityPrefix + JSON.stringify([copy, mode])

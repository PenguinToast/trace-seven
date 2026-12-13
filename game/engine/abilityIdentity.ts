// Saved positions use a match handle. Puzzles use the copy's opening
// location until the engine assigns handles.
export type AbilityUse = { copy: string; mode?: string | number; count: number }
export const abilityPrefix = 'ability:'
export const abilityKind = (copy: string, mode?: string | number) =>
  abilityPrefix + JSON.stringify([copy, mode])

export function recordAbilityUses(flags: Record<string, number>, uses: AbilityUse[]) {
  for (const { copy, mode, count } of uses) {
    const key = 'action:' + abilityKind(copy, mode)
    if (!copy || count <= 0 || Object.hasOwn(flags, key)) throw Error('Invalid saved action count')
    flags[key] = count
  }
}

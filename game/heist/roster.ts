import type { Collection } from './model.ts'

// The original three Runner keys also identify their factions in saved records.
export const factions = ['criminal', 'anarch', 'shaper'] as const
export type Faction = typeof factions[number]
export const teams = {
  criminal: ['criminal', 'sable', 'mercury', 'muslihat'],
  anarch: ['anarch', 'loup', 'hoshiko', 'topan'],
  shaper: ['shaper', 'tao', 'arissana', 'lat'],
} as const
export type RunnerKey = typeof teams[Faction][number]
export const runnerIds: RunnerKey[] = factions.flatMap(f => [...teams[f]])
export const factionOf = (id: RunnerKey) => factions.find(f => teams[f].some(r => r === id))!

export type RaidWins = Partial<Record<Faction, number>>
export const earlyGoal = 4, finalGoal = 18
export const raidWins = (c: Collection, f: Faction) => c.raids?.[f] ?? 0
export const defeated = (c: Collection, runner: RunnerKey) =>
  Object.keys(c.records ?? {}).filter(key => key.startsWith(runner + '/')).length

// These are starting kits, outside the shared loot bag and contact pairs.
// A rematch at higher security upgrades a record, never counts as a new Corp.
export const mastery = {
  criminal: 'pan_weave', sable: 'masterwork_v37', mercury: 'malandragem', muslihat: 'prognostic_q_loop',
  anarch: 'stargate', loup: 'carnivore', hoshiko: 'the_twinning', topan: 'bling',
  shaper: 'endurance', tao: 'sipa', arissana: 'muse', lat: 'world_tree',
} satisfies Record<RunnerKey, string>
export const masteryGoal = 2
export const masteryKits = (c: Collection, f: Faction) =>
  teams[f].filter(id => defeated(c, id) >= masteryGoal).map(id => mastery[id])
export const signaturesFor = (c: Collection, runner: RunnerKey) =>
  [...c.unlocked, ...masteryKits(c, factionOf(runner))]

// Keep the gate and the progress shown on each dossier tied to the same facts.
export function requirement(id: RunnerKey) {
  const faction = factionOf(id)
  const [starter, second, third] = teams[faction]
  return {
    faction, attempts: factions.indexOf(faction),
    raids: id === starter ? 0 : id === second || id === third ? earlyGoal : finalGoal,
    win: id === starter || id === second ? undefined : id === third ? second : third,
  }
}

export function availableRunners(c: Collection) {
  return runnerIds.filter(id => {
    const { faction, attempts, raids, win } = requirement(id)
    return c.attempts >= attempts && raidWins(c, faction) >= raids && (!win || defeated(c, win) > 0)
  })
}

export function creditRaids(c: Collection, runner: RunnerKey, count: number) {
  if (!count) return c.raids
  const f = factionOf(runner)
  return { ...c.raids, [f]: Math.min(finalGoal, raidWins(c, f) + count) }
}
export function validRaidWins(raids: RaidWins, attempts: number) {
  return !!raids && typeof raids === 'object' && !Array.isArray(raids) &&
    Object.entries(raids).every(([f, n]) => factions.some(id => id === f) &&
      Number.isInteger(n) && n >= 1 && n <= finalGoal) &&
    Object.values(raids).reduce((sum, n) => sum + n, 0) <= attempts * 3
}

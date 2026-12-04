import type { Collection } from './model.ts'

// The original three Runner keys also identify their factions in saved records.
// Each row starts with an easy trigger and ends with timing or risk management.
export const factions = ['criminal', 'anarch', 'shaper'] as const
export type Faction = typeof factions[number]
export const teams = {
  criminal: ['criminal', 'sable', 'muslihat', 'mercury'],
  anarch: ['loup', 'hoshiko', 'anarch', 'topan'],
  shaper: ['shaper', 'lat', 'tao', 'arissana'],
} as const
export type RunnerKey = typeof teams[Faction][number]
export const runnerIds: RunnerKey[] = factions.flatMap(f => [...teams[f]])
export const factionOf = (id: RunnerKey) => factions.find(f => teams[f].some(r => r === id))!

export type RaidWins = Partial<Record<Faction, number>>
export const earlyGoal = 4, middleGoal = 10, finalGoal = 18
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
export const guestGoals = { faction: 12, all: 14, pair: 16 } as const
export const mastered = (c: Collection) => runnerIds.filter(id => defeated(c, id) >= masteryGoal)
export const kitCount = (c: Collection) => c.unlocked.length + mastered(c).length
export const masteryKits = (c: Collection, f: Faction) =>
  teams[f].filter(id => defeated(c, id) >= masteryGoal).map(id => mastery[id])

// Keep the player's preferred/default card independent of the learning order
// in the picker. Free accesses come before setup, damage and alternate wins.
const kitOrder = ['docklands_pass', 'swift', 'conduit', 'chisel', 'pichacao',
  'wake_implant_v2a_jrj', 'tsakhia_bankhar_gantulga', 'jeitinho']
export const signaturesFor = (c: Collection, runner: RunnerKey) =>
  [...c.unlocked].sort((a, b) => kitOrder.indexOf(a) - kitOrder.indexOf(b)).concat(masteryKits(c, factionOf(runner)))

// Keep the gate and the progress shown on each dossier tied to the same facts.
export function requirement(id: RunnerKey) {
  const faction = factionOf(id)
  const [starter, second, third] = teams[faction]
  return {
    faction, attempts: factions.indexOf(faction),
    raids: id === starter ? 0 : id === second ? earlyGoal : id === third ? middleGoal : finalGoal,
    win: id === starter || id === second ? undefined : id === third ? second : third,
  }
}

// Freeze the old recruits once. Wins with the former roster must not keep
// unlocking out-of-order recruits once the player starts the new ladder.
const previousTeams: Record<Faction, RunnerKey[]> = {
  criminal: ['criminal', 'sable', 'mercury', 'muslihat'],
  anarch: ['anarch', 'loup', 'hoshiko', 'topan'],
  shaper: ['shaper', 'tao', 'arissana', 'lat'],
}
function previousUnlocks(c: Collection) {
  const crew = runnerIds.filter(id => {
    const f = factionOf(id), row = previousTeams[f]
    const i = row.indexOf(id)
    return c.attempts >= factions.indexOf(f) && raidWins(c, f) >= [0, 4, 4, 18][i] &&
      (i < 2 || defeated(c, row[i - 1]) > 0)
  })
  // Old bundles 2–5 already supplied Deny through personal tactics.
  const stock = c.unlocked.length < 2 ? 1 : 2 * Math.min(c.unlocked.length, 5)
  return { crew, stock }
}
export const legacyUnlocks = (c: Collection) =>
  c.edition === 3 || !c.attempts ? c.legacy : previousUnlocks(c)

export function validLegacy(c: Collection) {
  if (c.legacy === undefined) return true
  if (!c.legacy || c.edition !== 3 || !c.attempts || Object.keys(c.legacy).length !== 2) return false
  const { crew, stock } = c.legacy
  const allowed = previousUnlocks(c)
  return Number.isInteger(stock) && stock >= 1 && stock <= allowed.stock &&
    Array.isArray(crew) && crew.length > 0 && crew.length <= allowed.crew.length &&
    new Set(crew).size === crew.length && crew.every(id => allowed.crew.includes(id))
}

export const stockLevel = (c: Collection) => Math.max(kitCount(c), legacyUnlocks(c)?.stock ?? 0)

export function availableRunners(c: Collection) {
  const legacy = legacyUnlocks(c)?.crew
  return runnerIds.filter(id => {
    const { faction, attempts, raids, win } = requirement(id)
    return legacy?.includes(id) || (c.attempts >= attempts && raidWins(c, faction) >= raids && (!win || defeated(c, win) > 0))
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

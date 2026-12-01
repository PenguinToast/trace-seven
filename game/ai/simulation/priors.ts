/** Public card pools only. A Corp has no access to the Runner's pinned
 * card, chosen signature, spare six or private scouting report. */
import type { Face, View } from '../../types.ts'
import { sparringPool } from '../../lists.ts'
import { corpDeal } from '../../heist/corp.ts'
import { bossFor, corps, type CorpKey, type Profile } from '../../heist/plans.ts'
import { heistEdition, planHeist, runnerIds, signatures } from '../../heist/model.ts'
import { equipmentFor, kitCards, presets, runnerFor, validGear, type Loadout } from '../../heist/kits.ts'
import { heistCardIds } from '../../heist/physical.ts'

export function sparLists(v: View, side: 'runner' | 'corp') {
  const identity = v[side].identity.id
  return ['faction', 'advanced'].flatMap(family =>
    Object.values(sparringPool(family)).filter(d => d.side === side && d.identity === identity).map(d => d.cards))
}

// Equipment legality depends on public identity and edition only. Generate
// a neutral template once so this code never needs a real campaign state.
const equipmentTemplate = planHeist('docklands_pass', 1, 2)

export function visibleGear(v: View) {
  const runner = runnerIds.find(r => runnerFor({ runner: r, edition: heistEdition }).identity === v.runner.identity.id)
  if (!runner) return
  const kit = { ...equipmentTemplate, runner }
  const allowed = equipmentFor(kit)
  const gear = v.rig.flatMap(f => f.id && allowed.includes(f.id) ? [f.id] : [])
  return validGear(gear, kit) ? gear : undefined
}

const cache = new Map<string, Record<string, number>[]>()
export function runnerLists(v: View, gear?: string[]) {
  if (!v.heist) return sparLists(v, 'runner')
  const runner = runnerIds.find(r => runnerFor({ runner: r, edition: heistEdition }).identity === v.runner.identity.id)
  if (!runner || !gear || !validGear(gear, { ...equipmentTemplate, runner })) return []
  const key = [runner, ...gear].join('/')
  const saved = cache.get(key)
  if (saved) return saved
  const lists: Record<string, number>[] = []
  for (const signature of signatures) {
    const other = signatures.filter(s => s !== signature)
    const loot = [[], ...other.map(s => [s]), ...other.flatMap((a, i) => other.slice(i + 1).map(b => [a, b]))]
    for (const items of loot) {
      const kit: Loadout = { edition: heistEdition, job: 'hq', runner, gear, signature, loot: items }
      for (const sideboard of Object.values(presets(kit))) lists.push(kitCards({ ...kit, sideboard }))
    }
  }
  cache.set(key, lists)
  return lists
}

// Only enumerate against observed cards and the total size of the hidden
// zones. Inconsistent or custom decks fall back to the regular pilot.
export function runnerPools(lists: Record<string, number>[], visible: Face[], hidden: number) {
  const known: Record<string, number> = {}
  for (const f of visible) if (f.id && !heistCardIds.has(f.id)) known[f.id] = (known[f.id] ?? 0) + 1
  const need = Object.entries(known)
  return lists.filter(deck => need.every(([id, n]) => (deck[id] ?? 0) >= n)).flatMap(deck => {
    const pool = Object.entries(deck).flatMap(([id, n]) => Array<string>(n - (known[id] ?? 0)).fill(id))
    return pool.length === hidden ? [pool] : []
  })
}

// A repeat player can learn the fixed opening placement from previous
// games. Only bind slots present at setup, and only when earned intel pins
// down the card. A later replacement never inherits the inferred identity.
export function openingSlots(v: View, dossier?: Partial<Profile>, response?: 'hq' | 'rd') {
  if (v.side !== 'runner' || v.turn !== 0 || v.heist?.edition !== heistEdition || v.heist.job !== 'hq') return {}
  const faction = (Object.keys(corps) as CorpKey[]).find(k => corps[k].identity === v.corp.identity.id ||
    bossFor({ corp: k, security: 4, edition: heistEdition })?.identity === v.corp.identity.id)
  if (!faction) return {}
  const remote = v.servers.find(s => s.id === 'remote1')
  const root = remote?.root.length === 1 ? remote.root[0] : undefined
  const plan = dossier?.plan ?? v.heist.plan, ice = dossier?.ice ?? v.heist.ice
  // These two choices are independent in the public generator. Only read
  // a slot when its own draw byte is determined by the corresponding report.
  const draw = Buffer.alloc(7)
  const planIndex = plan ? corps[faction].plans.indexOf(plan) : -1
  const iceIndex = ice ? ['barrier', 'code gate', 'sentry'].indexOf(ice) : -1
  if (planIndex >= 0) draw[6] = planIndex
  if (iceIndex >= 0) draw[0] = iceIndex
  const opening = corpDeal({ ...equipmentTemplate, job: 'hq', corp: faction }, draw).remote
  const lane = response ? v.servers.find(s => s.id === response) : remote
  const guard = response ? lane?.ice.at(-1) : lane?.ice[0]
  return {
    root: root && !root.id && planIndex >= 0 ? { uid: root.uid, id: opening.root[0] } : undefined,
    guard: guard && !guard.id && iceIndex >= 0 ? { uid: guard.uid, id: opening.ice[0] } : undefined,
  }
}

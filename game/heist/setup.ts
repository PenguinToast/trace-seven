import { createHash } from 'node:crypto'
import type { Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import type { MissionSetup } from '../types.ts'
import { corpDeal, corpIce, fromDraw, profile } from './corp.ts'
import { archiveGuard } from './plans.ts'
import { bonusProgram, rigFor } from './kits.ts'
import { usesEquipment, type Central, type Heist } from './model.ts'
import { headquartersCredits, heistDeck, openingGrip, prepKit } from './rules.ts'

// Original defense packages for saved games from editions one and two.
const packages = [
  ['diviner', 'karuna', 'palisade'],
  ['whitespace', 'anemone', 'boto'],
  ['n_pot', 'anemone', 'palisade'],
]

// Use the same private draw for the briefing and the actual installation.
// Only the entries earned by breaching a central may cross the wire.
function defenses(h: Heist, draw: Buffer): Record<Central, string | null> & { archives?: string } {
  const [gate, sentry, barrier] = packages[draw[0] % packages.length]
  if (h.security === 1) return { hq: null, rd: null }
  if (!h.edition) return { hq: barrier, rd: h.security === 3 ? gate : null }
  const pool = usesEquipment(h) ? corpIce(draw, h.corp ?? 'jinteki') : [gate, sentry, barrier, 'afshar', 'flyswatter']
  const first = pool.splice(draw[3] % pool.length, 1)[0]
  const second = h.security === 3 ? pool[draw[4] % pool.length] : null
  const placement = draw[5] % 2 ? { hq: first, rd: second } : { hq: second, rd: first }
  const archives = archiveGuard(h, fromDraw(draw, h.corp ?? 'jinteki'))?.ice
  return archives ? { hq: null, rd: placement.rd, archives } : placement
}

export function scout(h: Heist, seed: string, sites: Central[]) {
  const placement = defenses(h, createHash('sha256').update(seed).digest())
  const scouts = { ...h.scouts }
  for (const site of sites) scouts[site] = placement[site]
  return scouts
}

export function report(h: Heist, seed: string, sites: Central[]) {
  const scouts = scout(h, seed, sites)
  if (!usesEquipment(h)) return { scouts }
  const { plan, ice } = profile(seed, h.corp)
  const dossier = { ...h.dossier }
  if (sites.includes('hq')) dossier.plan = plan
  if (sites.includes('rd')) dossier.ice = ice
  return { scouts, dossier }
}

function originalDeal(h: Heist, draw: Buffer) {
  const [gate, sentry, barrier] = packages[draw[0] % packages.length]
  const base = library['spar-jinteki']
  const cards = { ...base.cards }
  for (const old of ['diviner', 'karuna', 'palisade', 'semak_samun', 'n_pot']) delete cards[old]
  const corp: Deck = {
    name: 'Jinteki', side: 'corp', format: 'open', identity: base.identity,
    cards: { ...cards, [gate]: 3, [sentry]: 3, [barrier]: 3, flyswatter: 3, afshar: 3 },
  }
  const remote = { id: 'remote1', ice: [sentry], root: [draw[h.stage] % 2 ? 'urtica_cipher' : 'regolith_mining_license'] }
  return { corp, remote, guards: { barrier, 'code gate': gate, sentry } }
}

export function heistDeal(h: Heist, seed: string) {
  const draw = createHash('sha256').update(seed).digest()
  const { corp, remote, guards } = usesEquipment(h) ? corpDeal(h, draw) : originalDeal(h, draw)
  const program = bonusProgram(h)
  const { rig, ...prep } = prepKit(h)
  const setup: MissionSetup = h.job === 'hq' ? {
    runner: { hand: openingGrip(h), ...(h.edition && { credits: headquartersCredits(h) }) },
    ...(usesEquipment(h) && { rig: rigFor(h) }),
    ...(program && { rigPower: { [program]: 2 } }),
    servers: [
      ...Object.entries(defenses(h, draw)).flatMap(([id, ice]) => ice ? [{ id, ice: [ice] }] : []),
      ...(usesEquipment(h) ? [remote] : []),
    ],
  } : {
    runner: prep, rig,
    ...(h.edition === 5 && { heistIntel: {
      profile: fromDraw(draw, h.corp ?? 'jinteki'), guards: defenses(h, draw),
      known: Object.keys(h.scouts ?? {}) as Central[],
    } }),
    corp: { credits: 9 },
    servers: [
      { id: 'hq', ice: [guards.barrier] },
      { id: 'rd', ice: [guards['code gate']] },
      { id: 'archives', ice: [guards.sentry] },
      remote,
    ],
  }
  return { corp, runner: heistDeck(h), setup }
}

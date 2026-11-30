import { createHash } from 'node:crypto'
import type { Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import type { MissionSetup } from '../types.ts'
import type { Central, Heist } from './model.ts'
import { headquartersCredits, heistDeck, openingGrip, prepKit } from './rules.ts'

// All three sites run the same defenses. The private heist seed picks
// the package. Each match is shuffled separately with its own deal seed.
const packages = [
  ['diviner', 'karuna', 'palisade'],
  ['whitespace', 'anemone', 'boto'],
  ['n_pot', 'anemone', 'palisade'],
]

// Use the same private draw for the briefing and the actual installation.
// Only the entries earned by breaching a central may cross the wire.
function defenses(h: Heist, draw: Buffer): Record<Central, string | null> {
  const [gate, sentry, barrier] = packages[draw[0] % packages.length]
  if (h.security === 1) return { hq: null, rd: null }
  if (!h.edition) return { hq: barrier, rd: h.security === 3 ? gate : null }
  const pool = [gate, sentry, barrier, 'afshar', 'flyswatter']
  const first = pool.splice(draw[3] % pool.length, 1)[0]
  const second = h.security === 3 ? pool[draw[4] % pool.length] : null
  return draw[5] % 2 ? { hq: first, rd: second } : { hq: second, rd: first }
}

export function scout(h: Heist, seed: string, sites: Central[]) {
  const placement = defenses(h, createHash('sha256').update(seed).digest())
  const scouts = { ...h.scouts }
  for (const site of sites) scouts[site] = placement[site]
  return scouts
}

export function heistDeal(h: Heist, seed: string) {
  const draw = createHash('sha256').update(seed).digest()
  const [gate, sentry, barrier] = packages[draw[0] % packages.length]
  const runner = heistDeck(h)
  const base = library['spar-jinteki']
  const cards = { ...base.cards }
  for (const old of ['diviner', 'karuna', 'palisade', 'semak_samun', 'n_pot']) delete cards[old]
  const corp: Deck = {
    name: 'Jinteki', side: 'corp', format: 'open', identity: base.identity,
    cards: { ...cards, [gate]: 3, [sentry]: 3, [barrier]: 3, flyswatter: 3, afshar: 3 },
  }
  const { rig, ...prep } = prepKit(h)
  const central = [{ id: 'hq', ice: [barrier] }, { id: 'rd', ice: [gate] }]
  const setup: MissionSetup = h.job === 'hq' ? {
    runner: { hand: openingGrip(h), ...(h.edition && { credits: headquartersCredits(h) }) },
    servers: Object.entries(defenses(h, draw)).flatMap(([id, ice]) => ice ? [{ id, ice: [ice] }] : []),
  } : {
    runner: prep, rig,
    corp: { credits: 9 },
    servers: [
      ...central,
      { id: 'archives', ice: [sentry] },
      { id: 'remote1', ice: [sentry], root: [draw[h.stage] % 2 ? 'urtica_cipher' : 'regolith_mining_license'] },
    ],
  }
  return { corp, runner, setup }
}

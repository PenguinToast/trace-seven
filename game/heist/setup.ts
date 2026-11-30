import { createHash } from 'node:crypto'
import type { Deck } from '../catalog.ts'
import { library } from '../lists.ts'
import type { MissionSetup } from '../types.ts'
import type { Heist } from './model.ts'
import { heistDeck, openingGrip, prepKit } from './rules.ts'

// All three sites run the same defenses. The private heist seed picks
// the package. Each match is shuffled separately with its own deal seed.
const packages = [
  ['diviner', 'karuna', 'palisade'],
  ['whitespace', 'anemone', 'boto'],
  ['n_pot', 'anemone', 'palisade'],
]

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
    runner: { hand: openingGrip(h) },
    servers: central.slice(0, h.security - 1),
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

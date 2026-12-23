import { createHash } from 'node:crypto'
import corpLists from './corpLists.json' with { type: 'json' }
import type { Deck } from '../catalog.ts'
import type { Collection, Heist } from './model.ts'
import { commonIce } from './reinforcement.ts'
import { corps, divisionFor, divisions, factionKeys, lineups, nightmareArchives, pairedCentrals, type Division, type CorpKey, type CorpPlan, type IceClass, type Profile } from './plans.ts'

const classes: IceClass[] = ['barrier', 'code gate', 'sentry']
// Preserve the original draw order even when a guard table is reordered.
export const guardPool = (guards: Record<IceClass, string>) => classes.map(kind => guards[kind])

// Every list has 44 cards and 18 points. Only the 15 ice slots depend
// on the second draw. Two copies of each common defense plus nine
// specialist slots put 11 of 15 in the class reported by R&D.
const defenses = {
  jinteki: {
    common: commonIce.jinteki,
    specialist: {
      barrier: ['boto', 'semak_samun', 'ivik'],
      'code gate': ['mestnichestvo', 'afshar', 'whitespace'],
      sentry: ['ballista', 'anemone', 'saisentan'],
    },
  },
  nbn: {
    common: commonIce.nbn,
    specialist: {
      barrier: ['ping', 'capacitor', 'paywall'],
      'code gate': ['funhouse', 'virtual_service_agent', 'mestnichestvo'],
      sentry: ['doomscroll', 'f2p', 'starlit_knight'],
    },
  },
  weyland: {
    common: commonIce.weyland,
    specialist: {
      barrier: ['akhet', 'tree_line', 'logjam'],
      'code gate': ['syailendra', 'afshar', 'tocsin'],
      sentry: ['colossus', 'stavka', 'hammer'],
    },
  },
  hb: {
    common: commonIce.hb,
    specialist: {
      barrier: ['hakarl_1_0', 'reverb', 'bran_1_0'],
      'code gate': ['m_i_c', 'pulse', 'sleipnir'],
      sentry: ['ansel_1_0', 'bumi_1_0', 'jaguarundi'],
    },
  },
}
const lists: Record<CorpPlan, { prep: string; finale: string; cards: Deck['cards']; original?: Deck['cards'] }> = corpLists

// Both possible plans for a division reserve the same three slots. That
// leaves every agenda, starting root and scouted ice count intact.
const specialties: Partial<Record<Division, [string, string]>> = {
  au: ['petty_cash', 'cohort_guidance_program'],
  untaian: ['hedge_fund', 'greasing_the_palm'],
  epiphany: ['nonequivalent_exchange', 'federal_fundraising'],
  synapse: ['nonequivalent_exchange', 'daily_quest'],
  bangun: ['government_subsidy', 'hostile_architecture'],
  zwicky: ['government_subsidy', 'red_level_clearance'],
  leo: ['sprint', 'calvin_b4l3y'],
  thule: ['sprint', 'refuge_campaign'],
}

// Draw the faction independently of the plan and ice. A new heist
// always faces a different faction, including after an abandonment.
export function drawCorp(seed: string, last?: CorpKey): CorpKey {
  const pool = factionKeys.filter(id => id !== last)
  const draw = createHash('sha256').update('heist-corp/' + seed).digest().readUInt32BE()
  return pool[draw % pool.length]
}

// First contact teaches the original identity. On return visits, sample
// unseen divisions first. This draw is independent of the hidden plan and ice.
export function drawOpponent(seed: string, c: Collection, last?: CorpKey) {
  const corp = drawCorp(seed, last)
  const team = lineups[corp]
  const fresh = team.filter(id => c.opposition?.[id] === undefined)
  const pool = fresh.length ? fresh : team
  const draw = createHash('sha256').update('heist-division/' + seed).digest().readUInt32BE()
  const division = fresh.includes(corp) ? corp : pool[draw % pool.length]
  return { corp, division }
}

export function fromDraw(draw: Buffer, division: Division): Profile {
  const { plans } = divisions[division]
  return { plan: plans[draw[6] % plans.length], ice: classes[draw[0] % classes.length] }
}

export function profile(seed: string, division: Division = 'jinteki') {
  return fromDraw(createHash('sha256').update(seed).digest(), division)
}

// These plans spend both copies of a secondary class on the centrals.
// The scoring remote still starts behind specialist ice.
export function pairedGuard(h: Heist, { plan, ice }: Profile) {
  if (!pairedCentrals(h, plan)) return
  return defenses[h.corp ?? 'jinteki'].common[ice === 'barrier' ? 'code gate' : 'barrier']
}

export function corpIce(draw: Buffer, faction: CorpKey) {
  const { ice } = fromDraw(draw, faction)
  const { common, specialist } = defenses[faction]
  return [...guardPool(common), ...specialist[ice]]
}

export function corpDeal(h: Heist, draw: Buffer) {
  const faction = h.corp ?? 'jinteki'
  const division = divisionFor(h)
  const { plan, ice } = fromDraw(draw, division)
  const { common, specialist } = defenses[faction]
  const list = lists[plan]
  // All jobs in an existing heist must keep the deck that was scouted.
  const cards = { ...(h.edition === 3 ? list.original : list.cards) }
  if (plan === 'overwrite' && nightmareArchives(h)) {
    delete cards.nico_campaign
    cards.nightmare_archive = 3
  }
  const swap = specialties[division]
  if (swap) {
    const [out, incoming] = swap
    cards[incoming] = cards[out]
    delete cards[out]
  }
  for (const id of guardPool(common)) cards[id] = 2
  for (const id of specialist[ice]) cards[id] = 3
  const corp: Deck = {
    name: corps[faction].name, side: 'corp', format: 'open',
    identity: divisions[division].identity, cards,
  }
  const remote = {
    id: 'remote1',
    ice: [specialist[ice][0]],
    root: [h.job === 'hq' ? list.finale : list.prep],
  }
  // Archives and HQ don't require a decoder. Make the optional Warehouse
  // breach demand another route past the ice on these easier approaches.
  if (h.attempt > 1 && h.job === 'warehouse' && (faction === 'nbn' || faction === 'weyland'))
    remote.ice.unshift(common['code gate'])
  // Keep the intro predictable. Later, one prep central previews the
  // specialist ice, so even a failed breach can give the Runner a clue.
  const guards = h.attempt === 1 ? common : { ...common, [ice]: specialist[ice][1] }
  return { corp, remote, guards }
}

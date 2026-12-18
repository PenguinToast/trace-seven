/** Order competing replacements on a successful run, including optional
 * declines and a final ordinary breach. Keep the first priority afterward
 * to detect a stale listener or a second breach. */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const seed = 'replacement-window', cat = 'cataloguer', gate = 'stargate'
const pin = 'pinhole_threading', kh = 'khusyuk', sabotage = 'chastushka'
const corp: Deck = {
  name: 'Breach', format: 'open', side: 'corp', identity: 'nbn_reality_plus',
  cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    flyswatter: 3, hedge_fund: 3, csr_campaign: 3, palisade: 3, lamplighter: 3, tithe: 3, whitespace: 3,
    regolith_mining_license: 3, mahkota_langit_grid: 3, b_1001: 3, napd_cordon: 3, petty_cash: 2,
  },
}
const runner: Deck = {
  name: 'Replacement', format: 'open', side: 'runner', identity: 'tao_salonga_telepresence_magician',
  cards: { ...Object.fromEntries(['euler', 'gamedragon_pro', 'aircheck', 'aniccam', 'azimat', 'basilar_synthgland_2kvj',
    'beatriz_friere_gonzalez', 'beta_build', 'burner', cat, 'chromatophores', 'coalescence', kh, pin].map(id => [id, 3])),
    [gate]: 2, [sabotage]: 1 },
}

if (!canPair(corp, runner) || validate(corp).length || validate(runner).length) throw Error('Invalid breach decks')

const gateRun = { index: 9, plays: [cat, 'credit', gate, 'ability'] }
const eventRun = { index: 7, plays: [cat, kh] }
const triple = { index: 301, plays: [cat, cat, pin] }
const normal = { index: 301, plays: [cat, cat, 'rd'] }
type Plan = { index: number; plays: string[]; order: string[]; offers: boolean[] }
const plans: Plan[] = [
  { ...gateRun, order: [gate], offers: [] },
  { ...gateRun, order: [cat], offers: [false] },
  { ...gateRun, order: [cat], offers: [true] },
  { ...eventRun, order: [kh], offers: [] },
  { ...eventRun, order: [cat], offers: [false] },
  { ...eventRun, order: [cat], offers: [true] },
  { ...triple, order: [pin], offers: [] },
  { ...triple, order: [cat, pin], offers: [false] },
  { ...triple, order: [cat, cat], offers: [false, false] },
  { ...triple, order: [cat, cat], offers: [false, true] },
  { ...normal, order: [cat], offers: [false, false] },
  { index: 2, plays: ['burner'], order: [], offers: [] },
  { index: 12, plays: [sabotage], order: [], offers: [] },
]

function probe({ index, plays, order, offers }: Plan) {
  let click = 0, ordered = 0, offered = 0
  const options = { seed, index, mode: 'policy' as const, limit: 100, tensors: true, liveIce: true, subroutines: true,
    captions: true, runHistory: true, corpText: true }
  const picks: number[] = []
  const game = trace([corp, runner], { ...options, tensors: false }, ({ actions, phase, side, focus }) => {
    const find = (kind: string, id?: string) => actions.findIndex(a => a.kind === kind && (!id || a.id === id))
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action' && side === 'corp') return find('credit')
    if (phase === 'action') {
      const play = plays[click++]
      if (play === 'credit') return find('credit')
      if (play === 'ability') return find('ability', gate)
      if (play === 'rd') return actions.findIndex(a => a.kind === 'run' && a.server === 'rd')
      return find('play', play)
    }
    if (phase === 'access') return actions.findIndex(a => a.access === 'leave' || a.access === 'steal')
    if (phase !== 'choice') return find('continue')
    if (actions[0].trigger === 'replaceBreach') {
      const next = order[ordered++]
      return actions.findIndex(a => a.id === next)
    }
    if (focus?.id === cat && actions[0].answer !== undefined) {
      const next = offers[offered++]
      return actions.findIndex(a => a.answer === next)
    }
    const rd = actions.findIndex(a => a.mode === 'rd' || a.server === 'rd')
    if (rd >= 0) return rd
    const decline = actions.findIndex(a => a.mode === 'decline')
    return decline >= 0 ? decline : 0
  })
  for (const row of game) {
    if (row.type === 'step') picks.push(row.choice)
    if (row.type === 'step' && row.phase === 'response' && click === plays.length) {
      if (ordered !== order.length || offered !== offers.length) throw Error('Wrong replacement sequence')
      let i = 0
      return Array.from(trace([corp, runner], { ...options, limit: picks.length }, () => picks[i++]))
    }
  }
  throw Error('Unfinished replacement')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

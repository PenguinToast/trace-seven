/**
 * Legal Open prefixes ending at the first priority window after a rez group.
 * Default stdout is private referee JSONL with compact-7 observations.
 * node --experimental-strip-types bench/rust/rez_window_probe.ts [--case N] [--verify EXE]
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const lab = 'lightning_laboratory', grid = 'brasilia_government_grid', barry = 'barry_baz_wong_tri_maf_veteran'
const proto = 'working_prototype', message = 'send_a_message'
const pair: [Deck, Deck] = [
  { name: 'Harmonic laboratory', identity: 'thule_subsea_safety_below', side: 'corp', format: 'open', cards: {
    send_a_message: 3, lightning_laboratory: 3, orbital_superiority: 1, superconducting_hub: 3,
    wave: 3, echo: 3, brasilia_government_grid: 3, hedge_fund: 3, palisade: 3, petty_cash: 3,
    regolith_mining_license: 3, tithe: 3, working_prototype: 3, lamplighter: 3, b_1001: 3, ablative_barrier: 3,
  } },
  { name: 'Install window', identity: barry, side: 'runner', format: 'open', cards: {
    the_twinning: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
    blueberry_diesel: 3, borrowed_goods: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
    cats_cradle: 3, cezve: 3, clean_getaway: 3, concerto: 3,
  } },
]

type Plan = {
  name: 'lab' | 'approach' | 'score'
  waveFirst?: boolean
  lastBarry?: boolean
  install?: boolean
  first: number
  derez?: 'echo' | 'wave' | 'both'
  search?: boolean
}

// First picks from the initial Corp rez order, then resolve in menu order.
// Vary Laboratory's selection order separately from the Runner's choice.
export const plans: Plan[] = [
  { name: 'lab', install: true, first: 2, search: true },
  { name: 'lab', waveFirst: true, lastBarry: true, install: true, first: 4, derez: 'wave' },
  { name: 'lab', lastBarry: true, first: 4, derez: 'echo', search: true },
  { name: 'lab', first: 1, derez: 'both' },
  { name: 'lab', waveFirst: true, first: 1, derez: 'echo' },
  { name: 'approach', install: true, first: 0, search: true },
  { name: 'approach', first: 1, derez: 'echo' },
  { name: 'approach', first: 2, derez: 'echo', search: true },
  { name: 'score', install: true, first: 2 },
  { name: 'score', first: 0 },
]

export function probe(plan: Plan) {
  if (!canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Invalid rez window registration')
  const score = plan.name === 'score', direct = plan.name === 'approach'
  const installs = score ? [proto, proto, 'echo', message] : direct ? ['echo', grid, 'wave'] : ['echo', grid, 'wave', lab]
  const spec = { seed: 'rez-window', index: score ? 313 : 675, limit: 180, mode: 'policy' as const }
  const picks: number[] = []
  let placed = 0, runs = 0, orders = 0, resolving = false
  const game = trace(pair, spec, ({ actions, phase, side, focus, corp, runner }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    const decline = () => actions.findIndex(a => a.mode === 'decline')
    const card = (id: string) => actions.findIndex(a => a.id === id)
    let i = -1
    if (phase === 'choice') {
      const id = focus?.id
      if (actions[0].pickPurpose === 'order') {
        if (side === 'runner') i = Number(!!plan.lastBarry)
        else if (resolving) i = orders++ === 0 ? plan.first : 0
        else i = 0
      } else if (actions[0].pickPurpose === 'replace') i = decline()
      else if (id === lab || id === message) {
        if (actions[0].answer !== undefined) i = actions.findIndex(a => a.answer)
        else i = plan.waveFirst && card('wave') >= 0 ? card('wave') : 0
      } else if (id === barry) i = resolving && plan.install ? 0 : decline()
      else if (id === grid) i = plan.derez === 'both' || actions[0].id === plan.derez ? 0 : decline()
      else if (id === 'wave') i = actions[0].answer !== undefined
        ? actions.findIndex(a => a.answer === !!plan.search) : card('palisade')
    } else if (side === 'corp') {
      const rez = actions.findIndex(a => a.kind === 'rez' && (direct || a.id === grid || a.id === proto))
      if (rez >= 0) {
        i = rez
        if (actions[i].id === 'wave') resolving = true
      } else if (find('score') >= 0) {
        i = find('score')
        resolving = score
      } else if (phase === 'action' && corp.clicks) {
        // In the approach case, first rez Echo alone on an earlier run.
        if (placed < installs.length && (!direct || placed === 0 || runs > 0)) {
          const id = installs[placed]
          i = find('play', id, id === grid || id === 'echo' || id === 'wave' ? 'hq' : 'new')
          if (i >= 0) placed++
        }
        if (i < 0) i = find('advance', score ? message : lab)
      }
    } else if (phase === 'action' && runner.clicks &&
        (direct ? runs === 0 || runs === 1 && placed === 3 : !runs && corp.scored.some(p => p.id === lab))) {
      i = find('run', undefined, 'hq')
      runs++
      resolving = !direct
    }
    if (i < 0 && phase !== 'choice')
      for (const k of ['keep', 'credit', 'continue', 'pass', 'end-turn']) if ((i = find(k)) >= 0) break
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (!orders || row.type !== 'step' || !row.window) continue
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true,
      liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Missing priority after rez order for ' + plan.name)
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

/**
 * First grip loss from Tithe in two legal Open openings. Install the same
 * hardware in both orders, then resolve through Tithe's second subroutine.
 * node --experimental-strip-types bench/rust/damage_window_probe.ts [--case N] [--verify EXE]
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const ob = 'ob_superheavy_logistics_extract_export_excel'
const excavator = 'svyatogor_excavator', hostile = 'hostile_architecture', prototype = 'working_prototype'
const yakov = 'yakov_erikovich_avdakov', plaza = 'public_access_plaza', stavka = 'stavka'
const pair: [Deck, Deck] = [
  { name: 'Collection', identity: ob, side: 'corp', format: 'open', cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    [excavator]: 3, [hostile]: 3, [prototype]: 3, [yakov]: 3, [plaza]: 3, [stavka]: 3,
    hedge_fund: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  } },
  { name: 'Recovery', identity: 'zahya_sadeghi_versatile_smuggler', side: 'runner', format: 'open', cards: {
    aniccam: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
    blueberry_diesel: 3, buffer_drive: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
    cats_cradle: 3, strike_fund: 3, clean_getaway: 3, concerto: 3,
  } },
]

const buffer = 'buffer_drive', draw = 'aniccam', fund = 'strike_fund'
type Plan = { opening: 162 | 428, bufferFirst: boolean, order: string[], recover: boolean, payout?: boolean }
export const plans: Plan[] = []
for (const bufferFirst of [true, false]) for (const recover of [false, true]) {
  for (const first of [buffer, draw]) plans.push({ opening: 162, bufferFirst, recover, order: [first] })
  // On the second opening, recovering an unpaid Strike Fund cancels
  // that exact occurrence. Do not multiply branches by unreachable picks.
  for (const first of [buffer, draw, fund]) {
    if (first === buffer && recover) {
      plans.push({ opening: 428, bufferFirst, recover, order: [first] })
      continue
    }
    for (const second of [buffer, draw, fund]) if (first !== second) {
      const order = [first, second]
      if (recover && first === draw && second === buffer) {
        plans.push({ opening: 428, bufferFirst, recover, order })
      } else for (const payout of [false, true]) plans.push({ opening: 428, bufferFirst, recover, order, payout })
    }
  }
}

export function probe(plan: Plan) {
  if (!canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Invalid damage registration')
  const spec = { seed: 'turn-grip', index: plan.opening, mode: 'policy' as const, limit: 48 }
  const setup = plan.bufferFirst ? [buffer, draw] : [draw, buffer]
  const picks: number[] = []
  let ordered = 0
  const prefix = trace(pair, spec, ({ actions, phase, focus, side, corp, runner }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    let i = -1
    if (phase === 'choice') {
      if (actions[0].trigger === 'trash') {
        const id = plan.order[ordered++]
        i = actions.findIndex(a => a.id === id)
      } else if (focus?.id === buffer) i = plan.recover ? find('select') : actions.findIndex(a => a.mode === 'decline')
      else if (focus?.id === fund) i = actions.findIndex(a => a.answer === plan.payout)
    } else if (side === 'corp' && find('rez') >= 0) i = find('rez')
    else if (phase === 'action' && side === 'corp' && corp.clicks === 3) i = find('play', 'tithe', 'hq')
    else if (phase === 'action' && side === 'runner' && runner.clicks === 4) i = find('play', setup[0])
    else if (phase === 'action' && side === 'runner' && runner.clicks === 2) i = find('play', setup[1])
    else if (phase === 'action' && side === 'runner' && runner.clicks === 1) i = find('run', undefined, 'hq')
    else for (const kind of ['keep', 'credit', 'continue', 'pass', 'end-turn']) if ((i = find(kind)) >= 0) break
    picks.push(i)
    return i
  })
  for (const row of prefix) {
    if (row.type !== 'step' || row.phase !== 'movement') continue
    if (ordered !== plan.order.length) throw Error('Missing trash order')
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No return to movement')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

/**
 * Ob inside Excavator, with a pending sibling at each of turn start, trash
 * and rez. All branches use the same legal Open registration and opening.
 * Default stdout is private compact-7 JSONL through the next Corp action.
 * node --experimental-strip-types bench/rust/ob_window_probe.ts [--case N] [--verify EXE]
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const ob = 'ob_superheavy_logistics_extract_export_excel', barry = 'barry_baz_wong_tri_maf_veteran'
const excavator = 'svyatogor_excavator', hostile = 'hostile_architecture', prototype = 'working_prototype'
const yakov = 'yakov_erikovich_avdakov', plaza = 'public_access_plaza', stavka = 'stavka'
const pair: [Deck, Deck] = [
  { name: 'Excavation', identity: ob, side: 'corp', format: 'open', cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    [excavator]: 3, [hostile]: 3, [prototype]: 3, [yakov]: 3, [plaza]: 3, [stavka]: 3,
    hedge_fund: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  } },
  { name: 'Rez installation', identity: barry, side: 'runner', format: 'open', cards: {
    the_twinning: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
    blueberry_diesel: 3, borrowed_goods: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
    cats_cradle: 3, cezve: 3, clean_getaway: 3, concerto: 3,
  } },
]

type Plan = {
  plazaFirst: boolean
  yakovFirst?: boolean
  stop?: 'excavator' | 'search' | 'pick'
  prototypeFirst?: boolean
  target?: string
  install?: boolean
}

// The nested trash can remove a waiting listener, its own parent, or neither.
// Do not multiply early declines by choices not reached.
export const plans: Plan[] = []
for (const plazaFirst of [false, true]) {
  plans.push({ plazaFirst, stop: 'excavator' })
  for (const yakovFirst of [false, true]) {
    const start = { plazaFirst, yakovFirst }
    plans.push({ ...start, stop: 'search' }, { ...start, stop: 'pick' })
    for (const prototypeFirst of [false, true])
      for (const target of [undefined, yakov, prototype, excavator, plaza])
        for (const install of [false, true]) plans.push({ ...start, prototypeFirst, target, install })
  }
}

export function probe(plan: Plan) {
  if (!canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Invalid Ob registration')
  const spec = { seed: 'ob-window', index: 9161, limit: 110, mode: 'policy' as const }
  const setup = ['hedge_fund', hostile, yakov, prototype, excavator, plaza]
  const picks: number[] = []
  let played = 0, started = false
  const prefix = trace(pair, spec, ({ actions, side, phase, focus, corp }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    const choose = (id?: string) => actions.findIndex(a => id ? a.id === id : a.mode === 'decline')
    const first = actions[0]
    let i = -1
    if (phase === 'choice') {
      if (first.pickPurpose === 'order') {
        if (first.trigger === 'turnStart') {
          started = true
          i = choose(plan.plazaFirst ? plaza : excavator)
        } else if (first.trigger === 'trash') i = choose(plan.yakovFirst ? yakov : ob)
        else if (first.trigger === 'rez') i = choose(plan.prototypeFirst ? prototype : stavka)
      } else if (first.pickPurpose === 'replace') i = choose()
      else if (focus?.id === excavator) i = choose(plan.stop === 'excavator' ? undefined : hostile)
      else if (focus?.id === ob) i = first.answer !== undefined
        ? actions.findIndex(a => a.answer === (plan.stop !== 'search'))
        : choose(plan.stop === 'pick' ? undefined : stavka)
      else if (focus?.id === stavka) i = first.server
        ? actions.findIndex(a => a.server === 'hq') : choose(plan.target)
      else if (focus?.id === barry) i = choose(plan.install ? 'the_twinning' : undefined)
    } else if (side === 'corp' && find('rez') >= 0) i = find('rez')
    else if (phase === 'action' && side === 'corp' && corp.clicks && played < setup.length) {
      const id = setup[played++]
      i = find('play', id, id === yakov ? 'remote1' : id === 'hedge_fund' ? undefined : 'new')
    } else {
      for (const k of ['keep', 'credit', 'continue', 'pass', 'end-turn']) if ((i = find(k)) >= 0) break
    }
    picks.push(i)
    return i
  })
  for (const row of prefix) {
    if (!started || row.type !== 'step' || row.side !== 'corp' || row.phase !== 'action') continue
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('No return from Excavator')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

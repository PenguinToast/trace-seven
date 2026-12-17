/** Access a root after passing the same ice. The encounter inside
 * the access may itself suspend on damage, an optional draw or a trash.
 * node --experimental-strip-types bench/rust/access_encounter_probe.ts [--case N] [--verify EXE]
 */
import { reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const unsmiling = 'unsmiling_tsarevna', grid = 'zato_city_grid', fly = 'flywheel'
const pair: [Deck, Deck] = [
  { name: 'Access', identity: 'weyland_consortium_built_to_last', side: 'corp', format: 'open', cards: {
    send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    ganked: 3, [unsmiling]: 3, [grid]: 3, [fly]: 3, envelopment: 3, event_horizon: 3,
    hedge_fund: 3, palisade: 3, petty_cash: 3, regolith_mining_license: 3, tithe: 3, whitespace: 3,
  } },
  { name: 'Grip', identity: 'zahya_sadeghi_versatile_smuggler', side: 'runner', format: 'open', cards: {
    the_twinning: 3, afterimage: 3, always_have_a_backup_plan: 3, backstitching: 3, baker: 3,
    blueberry_diesel: 3, borrowed_goods: 3, bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
    cats_cradle: 3, cezve: 3, clean_getaway: 3, concerto: 3,
  } },
]
const seed = 'access-encounter'

type Plan = { ice: string, draw: boolean, trash?: number }
export const plans: Plan[] = [false, true].flatMap(draw => [
  { ice: unsmiling, draw }, { ice: fly, draw }, { ice: fly, draw, trash: 0 }, { ice: fly, draw, trash: 1 },
])

export function probe({ ice, draw, trash }: Plan) {
  if (!canPair(...pair) || pair.some(deck => validate(deck).length)) throw Error('Invalid encounter registration')
  const spec = { seed, index: ice === unsmiling ? 4 : 69, mode: 'policy' as const, limit: 90 }
  const setup = ice === fly ? ['ganked', grid, ice] : ['ganked', ice]
  const picks: number[] = []
  let installed = 0, running = false, forced = false, detached = false, asked = 0, returned = false
  const game = trace(pair, spec, ({ actions, phase, side, focus }) => {
    let i = 0
    if (phase === 'access' && focus?.id === grid && forced) returned = true
    if (actions.length > 1) {
      if (phase === 'mulligan') i = actions.findIndex(a => a.kind === 'keep')
      else if (phase === 'action') {
        if (side === 'runner') {
          running = true
          i = actions.findIndex(a => a.kind === 'run' && a.server === 'remote1')
        } else if (installed < setup.length) {
          const server = installed ? 'remote1' : 'new', next = setup[installed++]
          i = actions.findIndex(a => a.kind === 'play' && a.id === next && a.server === server)
        } else i = actions.findIndex(a => a.kind === 'credit')
      } else if (phase === 'choice') {
        if (side === 'runner') i = actions.findIndex(a => a.id === 'ganked')
        else if (focus?.id === 'ganked') {
          forced = true
          i = actions.findIndex(a => a.id === ice)
        } else if (focus?.id === ice) {
          if (forced) asked++
          i = actions.findIndex(a => a.answer === (forced && draw))
        } else if (focus?.id === grid && running) {
          if (actions.some(a => a.answer !== undefined)) {
            detached = forced && trash !== undefined
            i = actions.findIndex(a => a.answer === detached)
          } else i = forced ? trash ?? 0 : 0
        } else i = actions.findIndex(a => a.mode === 'decline')
      } else if (phase === 'access') i = actions.findIndex(a => a.access === 'leave')
      else {
        i = actions.findIndex(a => a.kind === 'rez' && !!a.id && setup.includes(a.id))
        if (i < 0) i = actions.findIndex(a => a.kind === 'continue')
      }
    }
    if (i < 0) throw Error('Unexpected ' + phase + ' during forced encounter setup')
    picks.push(i)
    return i
  })
  for (const row of game) {
    if (!running || row.type !== 'step' || row.phase !== 'response') continue
    if (!forced || detached !== (trash !== undefined) || returned !== (ice === fly) ||
        asked !== (ice === fly && !detached ? 2 : 1)) throw Error('Interrupted access did not resume as expected')
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Missing response after access')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

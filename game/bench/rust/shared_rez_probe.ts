/**
 * One legal Open shuffle covers both owners on a run and the following rez.
 * Run HQ to rez Tithe with Saci, then Archives to offer a Stegodon derez.
 * On the third run either rez Tithe again or retry the declined derez.
 *
 * bun --preload ./bench/rust/listener_preload.ts bench/rust/shared_rez_probe.ts --listeners [--verify EXE]
 */
import { listenerCounts, reactionCases, runCases } from './reaction_check.ts'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'

const harvest = 'cybersand_harvester', tier = 'tiered_subscription', stego = 'stegodon_mk_iv'
const thunder = 'thunderbolt_armaments_peace_through_power', meth = 'methuselah', hustle = 'side_hustle'
const pair: [Deck, Deck] = [
  { name: 'Cold storage', identity: thunder, side: 'corp', format: 'open', cards: {
    stegodon_mk_iv: 3, send_a_message: 3, superconducting_hub: 3, offworld_office: 3,
    tiered_subscription: 3, cybersand_harvester: 3, tithe: 3, hedge_fund: 3, lamplighter: 3, b_1001: 3,
    regolith_mining_license: 3, palisade: 3, flyswatter: 3, whitespace: 3, petty_cash: 3, spin_doctor: 3,
  } },
  { name: 'Host', identity: 'zahya_sadeghi_versatile_smuggler', side: 'runner', format: 'open', cards: {
    saci: 3, methuselah: 3, side_hustle: 3, prognostic_q_loop: 3, the_twinning: 3, afterimage: 3,
    always_have_a_backup_plan: 3, backstitching: 3, baker: 3, blueberry_diesel: 3, borrowed_goods: 3,
    bravado: 3, bukhgalter: 3, carmen: 3, carpe_diem: 3,
  } },
]

// Test both orders for each simultaneous pair. Trash Q-Loop only when
// Methuselah goes first. Stegodon has no target on the first run, then
// can derez Tithe on either of two subsequent runs.
const plans = [meth, hustle].flatMap(runner => [stego, tier].flatMap(corp =>
  [thunder, harvest].map(rez => ({ runner, corp, rez }))))

function probe({ runner, corp, rez }: typeof plans[number]) {
  if (!canPair(...pair) || pair.some(d => validate(d).length)) throw Error('Invalid run and rez registration')
  const direct = corp === stego
  const corpMoves = ['tithe', stego, 'credit', 'advance', 'advance', 'advance', harvest, tier, 'credit']
  const runnerMoves = ['saci', 'credit', 'credit', 'credit', meth, hustle, 'credit', 'credit',
    'hq', 'archives', direct ? 'hq' : 'archives']
  let c = 0, r = 0, runs = 0
  const rows = Array.from(trace(pair, {
    seed: 'shared-rez', index: 1732, mode: 'policy', limit: 132, tensors: true, liveIce: true,
    subroutines: true, captions: true, runHistory: true, corpText: true,
  }, ({ actions, phase, side, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    const pick = (id: string) => actions.findIndex(a => a.id === id)
    const decline = () => actions.findIndex(a => a.mode === 'decline')
    if (actions.length === 1) return 0
    if (phase === 'choice') {
      if (actions[0].pickPurpose === 'order') {
        if (actions[0].trigger === 'rez') return pick(rez)
        return pick(side === 'runner' ? runner : corp)
      }
      if (focus?.id === meth && runner === meth) return pick('prognostic_q_loop')
      if (focus?.id === stego && (direct || runs === 3)) return pick('tithe')
      return decline()
    }
    if (find('score') >= 0) return find('score')
    const iceOrAsset = actions.findIndex(a => a.kind === 'rez' && (a.id === 'tithe' || a.id === harvest || a.id === tier))
    if (iceOrAsset >= 0) return iceOrAsset
    if (phase === 'action') {
      const next = side === 'corp' ? corpMoves[c++] : runnerMoves[r++]
      if (next === 'credit' || next === 'advance') return find(next)
      if (next === 'hq' || next === 'archives') {
        runs++
        return actions.findIndex(a => a.kind === 'run' && a.server === next)
      }
      return actions.findIndex(a => a.kind === 'play' && a.id === next && (!a.server || a.server === (next === 'tithe' ? 'hq' : 'new')))
    }
    return find(phase === 'mulligan' ? 'keep' : 'continue')
  }))
  // Saci earns 3 credits on each rez and on the intermediate derez.
  const end = rows.at(-1)
  if (end?.type !== 'end' || runs !== 3 || end.state.runner.credits !== (direct ? 12 : 9))
    throw Error('Missing Saci payment after the third run starts')
  if (rows[0].listeners) {
    const { fired } = listenerCounts(rows)
    if (fired['runStart:' + meth] !== 3 || fired['runStart:' + stego] !== (direct ? 2 : 3) ||
        [thunder, harvest, 'saci'].some(id => fired['rez:' + id] !== (direct ? 2 : 1)))
      throw Error('Unexpected run or rez listener count')
  }
  return rows
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

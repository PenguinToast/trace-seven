/**
 * Manual encounter listeners from shuffled Open registrations. Matching
 * precedes optional cost checks and uses the first encounter's live target.
 *
 * node --experimental-strip-types bench/rust/encounter_probe.ts [--case N] [--verify EXE]
 */
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const charm = 'devil_charm', bypass = 'malandragem', mark = 'backstitching', ward = 'fransofia_ward'
const pointer = 'laser_pointer', hedge = 'hedge_fund'
const corp: Deck = {
  name: 'Central ice', identity: 'weyland_consortium_built_to_last', side: 'corp', format: 'open',
  cards: triples('send_a_message', 'offworld_office', 'orbital_superiority', hedge, 'rime', 'sandstone',
    'palisade', 'tithe', 'flyswatter', 'csr_campaign', 'petty_cash', 'regolith_mining_license',
    'whitespace', 'lamplighter', 'b_1001'),
}
const runner: Deck = {
  name: 'Encounter listeners', identity: 'zahya_sadeghi_versatile_smuggler', side: 'runner', format: 'open',
  cards: triples('curupira', 'afterimage', bypass, pointer, mark, ward, charm, 'always_have_a_backup_plan',
    'baker', 'blueberry_diesel', 'borrowed_goods', 'bravado', 'bukhgalter', 'carmen', 'carpe_diem'),
}

const fixtures = {
  sandstone: { index: 22, rig: [charm, bypass] },
  tithe: { index: 26, rig: ['credit', 'afterimage', pointer] },
  palisade: { index: 105, rig: ['curupira', charm] },
  rime: { index: 1225, rig: [mark, ward, 'credit', 'credit'] },
}
type Plan = { ice: keyof typeof fixtures, second?: boolean }

export const plans: Plan[] = [
  { ice: 'sandstone' }, { ice: 'sandstone', second: true },
  { ice: 'tithe' }, { ice: 'palisade' },
  { ice: 'rime' }, { ice: 'rime', second: true },
]

export function probe({ ice, second }: Plan) {
  if (!canPair(corp, runner) || validate(corp).length || validate(runner).length)
    throw Error('Invalid encounter registrations')
  const { index, rig } = fixtures[ice]
  // Two Hedge Funds plus three clicks yield 16 credits before Ward's
  // surcharge. Backstitching marks HQ at the start of this second turn.
  const c = ice === 'rime' ? [ice, hedge, hedge] : [ice]
  const r = [...rig, 'hq']
  const game = trace([corp, runner], {
    seed: 'encounters', index, mode: 'policy', limit: ice === 'rime' ? 69 : 43, tensors: true,
    liveIce: true, subroutines: true, captions: true, runHistory: true, corpText: true,
  }, ({ actions, phase, side, focus }) => {
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    if (actions.length === 1) return 0
    if (phase === 'mulligan') return find('keep')
    if (phase === 'action') {
      const next = (side === 'corp' ? c : r).shift() ?? 'credit'
      if (next === 'credit') return find(next)
      if (next === 'hq') return actions.findIndex(a => a.kind === 'run' && a.server === next)
      return actions.findIndex(a => a.kind === 'play' && a.id === next && (next !== ice || a.server === 'hq'))
    }
    if (phase === 'choice') {
      if (actions[0].pickPurpose === 'order') return second ? 1 : 0
      if (focus?.id === bypass) return actions.findIndex(a => a.mode === 'spend')
      return actions.findIndex(a => a.mode === 'decline' || a.answer === (focus?.id !== mark))
    }
    const rez = actions.findIndex(a => a.kind === 'rez' && a.id === ice)
    return rez >= 0 ? rez : find('continue')
  })
  return Array.from(game)
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

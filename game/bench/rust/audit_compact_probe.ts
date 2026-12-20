/** E878. After staging the private benchmark, compare every packed
 * field and the retained compact-8 choice across a changing position.
 * No simulator supplied observations are used as expected values. */
import assert from 'node:assert/strict'
import { realpathSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { decks } from '../../catalog.ts'
import { basics } from '../../engine/actions.ts'
import { decisionView } from '../../tests/ai/pilot.ts'
import { fixture, put } from '../../tests/rulings/rigCases.ts'
import type { Action } from '../../types.ts'

const load = async (filename: string): Promise<typeof import('./tensor.ts')> => {
  const path = resolve('.neural/audit-e878/source/bench/rust', filename)
  assert.equal(realpathSync(path), path)
  return await import(pathToFileURL(path).href)
}
const oracle = await load('tensor.ts'), direct = await load('tensor_direct.ts')
const profile = { live_ice: true, subroutines: true, captions: true, run_history: true,
  access_links: true, current_links: true, forced_passes: true }
assert(oracle.validProfile(profile))
const opponent = decks['starter-corp'].cards
const state = fixture()
put(state, 'spin_doctor', 'new')
const v = decisionView(state, { phase: 'action', side: 'runner', options: basics(state, 'runner', []) })
const option = (a: Partial<Action>): Action => ({ label: 'Ignored', key: 'Ignored', kind: 'choice', ...a })
const history = new oracle.RunHistory()
const pack = direct.auditPacker(opponent, profile, new direct.RunHistory())
let previous: number[] | undefined
function compare(index: number) {
  const expected = oracle.policyObservation(v, opponent, previous, profile, history)
  const actual = pack(v, previous, index)
  assert.deepEqual(actual.packed, oracle.words(expected))
  assert.deepEqual(actual.selected, expected.historyActions![index])
  previous = actual.selected
  return actual
}

assert(v.decklist && Object.isFrozen(v.decklist))
v.actions = [option({ kind: 'credit' })]
compare(0)
v.servers[3].root = [{ uid: 'a', id: 'spin_doctor' }, { uid: 'b', seenId: 'spin_doctor' }]
v.servers[0].ice = [{ uid: 'ice', id: 'palisade', rezzed: true,
  hosted: [{ uid: 'child', id: 'cleaver', hostedState: 'installed' }],
  subs: [{ label: 'Ignored', broken: false, fired: false }] }]
v.phase = 'choice'
v.actions = [option({ card: 'child', target: 'b' }), option({ card: 'child', target: 'b' }),
  option({ triggerSubject: 'a', server: 'rd' }), option({ kind: 'play', runTargets: ['rd'] })]
assert.equal(compare(1).selected[21], 2)
v.prompt = 'Unrelated display wording'
v.actions = v.actions.map(a => ({ ...a, label: 'New wording', key: 'New key' }))
assert.equal(compare(3).selected[3], 0)
v.phase = 'access'
v.accessing = { id: 'spin_doctor', from: 'rd', index: 1 }
v.focus = { uid: 'detached', id: 'spin_doctor' }
v.actions = [option({ access: 'leave' })]
compare(0)
v.focus = undefined
compare(0)
v.accessing = undefined
v.phase = 'action'
v.decklist = Object.freeze({ ...v.decklist, sure_gamble: (v.decklist.sure_gamble ?? 0) + 1 })
v.actions = [option({ card: 'child', server: 'rd' })]
compare(0)
v.rig.push({ uid: 'child', id: 'cleaver' })
assert.throws(() => pack(v, previous, 0), /Duplicate projected handle/)
console.log('Matched direct packing, cached registrations, previous actions and fallback paths')

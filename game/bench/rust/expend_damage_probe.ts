/** A last-click Expend. The Runner steals three points on turn one and a
 * rezzed Prana must not offer prevention for the following meat damage. */
import assert from 'node:assert/strict'
import { validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const clones = 'au_co_the_gold_standard_in_clones', nuvem = 'nuvem_sa_law_of_the_land'
const angelique = 'angelique_garza_correa', steelskin = 'steelskin_scarring'
const message = 'send_a_message', prana = 'prana_condenser'
const triples = (...ids: string[]) => Object.fromEntries(ids.map(id => [id, 3]))
const lists = (identity: string): [Deck, Deck] => [
  { name: 'Expend', identity, side: 'corp', format: 'open', cards: {
    [message]: 3, offworld_office: 3, orbital_superiority: 2, superconducting_hub: 3,
    ...triples(angelique, prana, 'flyswatter', 'hedge_fund', 'palisade', 'tithe', 'whitespace',
      'regolith_mining_license', 'mahkota_langit_grid', 'b_1001', 'petty_cash', 'csr_campaign', 'napd_cordon'),
  } },
  { name: 'Steelskin', identity: 'esa_afontov_eco_insurrectionist', side: 'runner', format: 'open',
    cards: triples(steelskin, 'chisel', 'capybara', 'physarum_entangler', 'sure_gamble', 'daily_casts',
      'fermenter', 'buzzsaw', 'cleaver', 'carnivore', 'devil_charm', 'banner', 'hush', 'demolisher', 'botulus') },
]

function probe({ identity, draw }: { identity: string; draw: boolean }) {
  const pair = lists(identity)
  assert(canPair(...pair) && pair.every(d => !validate(d).length))
  const spec = { seed: 'expend-damage', index: 610, mode: 'policy' as const }
  const sequence = [message, prana, 'credit', 'run', 'credit', 'credit', 'credit', 'credit', 'credit', angelique]
  const picks: number[] = []
  const questions: string[] = []
  let rezzed = false
  const prefix = trace(pair, { ...spec, limit: 65 }, ({ actions, phase, side, focus }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    let i = 0
    if (phase === 'mulligan') i = find('keep')
    else if (find('rez', prana) >= 0) {
      rezzed = true
      i = find('rez', prana)
    } else if (phase === 'action' && actions[0].kind !== 'end-turn') {
      const next = sequence.shift()
      assert(next)
      i = next === angelique ? find('expend', next) : next === 'run' ? find(next, undefined, 'remote1')
        : next === 'credit' ? find(next) : find('play', next, 'new')
    } else if (phase === 'choice') {
      questions.push(side)
      if (side === 'runner') assert.equal(focus?.id, steelskin)
      i = actions.findIndex(a => a.answer === (side === 'corp' || draw))
    } else if (actions.length > 1) i = find('continue')
    assert(i >= 0, 'Missing legal selection at ' + picks.length)
    picks.push(i)
    return i
  })
  for (const row of prefix) {
    if (row.type !== 'step' || sequence.length || row.phase !== 'response') continue
    assert(rezzed)
    assert.deepEqual(questions, identity === clones ? ['runner'] : ['runner', 'corp'])
    assert.equal(row.side, 'corp')
    assert.equal(row.state.corp.clicks, 0)
    assert.equal(row.state.corp.credits, identity === clones ? 6 : 8)
    assert.equal(row.state.runner.hand.length, draw ? 6 : 4)
    let i = 0
    return Array.from(trace(pair, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Missing response after Expend')
}

const plans = [clones, nuvem].flatMap(identity => [true, false].map(draw => ({ identity, draw })))
export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

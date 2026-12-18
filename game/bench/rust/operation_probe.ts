/** A child operation finishes its own play window before its parent continues. */
import assert from 'node:assert/strict'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const mandate = 'sudden_commandment', policing = 'active_policing', oppo = 'oppo_research'
const planogram = 'predictive_planogram', office = 'offworld_office', message = 'send_a_message'
const lists: [Deck, Deck] = [{
  name: 'Mandates', identity: 'nuvem_sa_law_of_the_land', format: 'open', side: 'corp',
  cards: { [message]: 3, [office]: 3, orbital_superiority: 2, superconducting_hub: 3,
    [mandate]: 3, [policing]: 1, [oppo]: 1, [planogram]: 1, hedge_fund: 3, petty_cash: 3,
    napd_cordon: 3, pivot: 3, palisade: 3, tithe: 3, whitespace: 3, regolith_mining_license: 3,
    vulture_fund: 3, flyswatter: 3, b_1001: 3 },
}, { ...decks.docklands, format: 'open' }]

// Each entry in clicks is a separate yes/no prompt. A mandate's optional
// click purchase (after its child's Nuvem, before its own) counts as one.
const plans = [
  { index: 37, plays: [mandate, mandate, planogram], clicks: [2, 2, 2], credits: 8 },
  { index: 336, plays: ['credit', 'credit', mandate, mandate, 'hedge_fund'], clicks: [0, 0, 0], credits: 11 },
  { index: 3, steal: message, plays: [mandate, 'napd_cordon'], clicks: [2, 2, 3], credits: 5 },
  { index: 6, steal: message, plays: ['pivot', 'hedge_fund'], clicks: [1, 1], credits: 12 },
  // The terminal consumes the last click between the child's and parent's prompts.
  { index: 6, steal: message, plays: ['pivot', oppo], clicks: [1, 0], credits: 6, endClicks: 0 },
  // A new click from the outer mandate doesn't reopen the action phase.
  { index: 64, steal: message, plays: [mandate, 'pivot', oppo], clicks: [1, 0, 0, 1], credits: 2, endClicks: 1 },
  { index: 10, steal: office, plays: [oppo], clicks: [2], credits: 5, endClicks: 0, decline: true },
  { index: 169, steal: office, plays: [policing], clicks: [2], credits: 9, endClicks: 0 },
]

function probe({ index, steal, plays, clicks, credits, endClicks, decline }: typeof plans[number]) {
  assert(canPair(...lists) && lists.every(d => !validate(d).length))
  const spec = { seed: 'mandates', index, mode: 'policy' as const }
  const corp = steal ? [steal, 'credit', 'credit', ...plays] : [...plays]
  const runner = ['run', 'credit', 'credit', 'credit']
  const picks: number[] = [], prompts: number[] = []
  const rows = trace(lists, { ...spec, limit: 65 }, ({ side, phase, actions }) => {
    const first = actions[0]
    const find = (kind: string) => actions.findIndex(a => a.kind === kind)
    let i = 0
    if (phase === 'mulligan') i = find('keep')
    else if (phase === 'action' && first.kind !== 'end-turn') {
      const next = (side === 'corp' ? corp : runner).shift()
      assert(next)
      i = next === 'credit' ? find(next) : next === 'run'
        ? actions.findIndex(a => a.kind === 'run' && a.server === 'remote1')
        : actions.findIndex(a => a.kind === 'play' && a.id === next)
    } else if (phase === 'choice' && first.pickPurpose !== 'discard') {
      if (first.answer !== undefined) {
        prompts.push(picks.length)
        i = actions.findIndex(a => a.answer === !decline)
      } else if (first.kind === 'select' && corp.length) {
        // Pivot fetches the same operation it then plays from HQ.
        const child = first.pickPurpose === 'recover' ? corp[0] : corp.shift()
        i = actions.findIndex(a => a.id === child)
      } else i = actions.findIndex(a => a.mode === 'gain' || a.mode === 'decline')
    } else if (actions.length > 1 && phase !== 'choice') i = find('continue')
    assert(i >= 0, 'Missing legal selection at ' + picks.length)
    picks.push(i)
    return i
  })
  const observed: number[] = []
  for (const row of rows) {
    if (row.type !== 'step') continue
    if (prompts.at(-1) === row.step) observed.push(row.state.corp.clicks)
    if (corp.length || row.phase !== (endClicks === undefined ? 'response' : 'end-window')) continue
    assert.deepEqual(observed, clicks)
    assert.equal(row.state.corp.credits, credits)
    if (endClicks !== undefined) assert.equal(row.state.corp.clicks, endClicks)
    let i = 0
    return Array.from(trace(lists, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Incomplete operation probe')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

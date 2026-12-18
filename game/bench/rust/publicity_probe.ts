/** Bad publicity can interrupt a Corp operation or the Runner's success window. */
import assert from 'node:assert/strict'
import { decks, validate, type Deck } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { trace } from './oracle.ts'
import { reactionCases, runCases } from './reaction_check.ts'

const editorial = 'editorial_division_ad_nihilum', zwicky = 'the_zwicky_group_invisible_hands'
const fund = 'vulture_fund', over = 'game_over', dive = 'take_a_dive'
const corp = (identity: string): Deck => ({
  name: 'Publicity', identity, format: 'open', side: 'corp',
  cards: { send_a_message: 3, offworld_office: 3, orbital_superiority: 1, superconducting_hub: 3,
    hedge_fund: 3, palisade: 3, tithe: 3, whitespace: 3, regolith_mining_license: 3, b_1001: 3,
    petty_cash: 3, csr_campaign: 3, lamplighter: 3, flyswatter: 3, [fund]: 3, [over]: 3 },
})
const runner: Deck = { ...decks.docklands, format: 'open', cards: { ...decks.docklands.cards, [dive]: 1 } }

const plans = [
  // Search for a second Fund and play it this turn. Only the first can trigger Editorial.
  { source: fund, identity: editorial }, { source: fund, identity: zwicky },
  { source: over, identity: editorial }, { source: over, identity: editorial, decline: true },
  { source: over, identity: zwicky },
  // Tithe fires. Pennyshaver can resolve either before or after the Corp's search.
  { source: dive, identity: editorial }, { source: dive, identity: editorial, diveFirst: true },
  { source: dive, identity: zwicky },
]

function probe({ source, identity, decline, diveFirst }: typeof plans[number]) {
  const lists: [Deck, Deck] = [corp(identity), runner]
  assert(canPair(...lists) && lists.every(d => !validate(d).length))
  const twice = source === fund && identity === editorial
  const spec = { seed: 'publicity', index: source === fund ? 2 : source === over ? 53 : 66, mode: 'policy' as const }
  const ops = source === fund ? twice ? ['hedge_fund', fund, fund] : ['credit', 'credit', fund]
    : source === over ? ['offworld_office', 'credit', 'credit', over] : ['tithe', 'credit', 'credit']
  const plays = source === over ? ['t400_memory_diamond', 'run', 'credit', 'credit'] : ['pennyshaver', dive]
  const picks: number[] = []
  let offers = 0
  const rows = trace(lists, { ...spec, limit: 70 }, ({ side, phase, actions, focus, run, rig }) => {
    const find = (kind: string, id?: string, server?: string) =>
      actions.findIndex(a => a.kind === kind && (!id || a.id === id) && (!server || a.server === server))
    const first = actions[0]
    let i = 0
    if (phase === 'mulligan') i = find('keep')
    else if (find('rez', 'tithe') >= 0) i = find('rez', 'tithe')
    else if (phase === 'action' && actions.length > 1) {
      const next = (side === 'corp' ? ops : plays).shift()
      assert(next)
      i = next === 'credit' ? find(next) : next === 'run' ? find(next, undefined, 'remote1')
        : find('play', next, next === 'offworld_office' ? 'new' : next === 'tithe' ? 'rd' : undefined)
    } else if (phase === 'choice') {
      if (first.answer !== undefined) {
        if (focus?.id === identity) {
          offers++
          assert.equal(side, 'corp')
          if (source === dive) {
            assert.equal(run?.phase, 'success')
            assert.equal(rig[0].counters?.credit ?? 0, diveFirst ? 0 : 1)
          }
        }
        i = actions.findIndex(a => a.answer === !decline)
      } else if (first.pickPurpose === 'run') i = actions.findIndex(a => a.mode === 'rd')
      else if (first.pickPurpose === 'order') i = find('choice', diveFirst ? dive : 'pennyshaver')
      else if (focus?.id === editorial) i = find('select', fund)
      else i = actions.findIndex(a => a.mode === (side === 'corp' ? 'hardware' : 'decline'))
    } else if (actions.length > 1) i = find('continue')
    assert(i >= 0, 'Missing ' + source + ' choice at ' + picks.length)
    picks.push(i)
    return i
  })
  for (const row of rows) {
    if (row.type !== 'step' || ops.length || row.phase !== 'response' || !row.state.corp.badPub) continue
    assert.equal(row.state.corp.badPub, twice ? 2 : 1)
    assert.equal(offers, Number(identity === editorial || source === fund))
    if (source === dive) {
      const penny = row.state.rig[0]
      assert('counters' in penny)
      assert.deepEqual(penny.counters, { credit: 1 })
    } else assert.equal(row.state.corp.discard.at(-1), source)
    let i = 0
    return Array.from(trace(lists, { ...spec, limit: picks.length, tensors: true, liveIce: true,
      subroutines: true, captions: true, runHistory: true, corpText: true }, () => picks[i++]))
  }
  throw Error('Incomplete publicity probe')
}

export const check = reactionCases(plans, probe)
if (import.meta.main) runCases(check)

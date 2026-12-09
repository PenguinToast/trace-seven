import type { Memory } from '../ai.ts'
import { validate, type Deck } from '../catalog.ts'
import type { Match } from '../engine.ts'
import { library } from '../lists.ts'
import { rival } from '../protocol.ts'
import { cardHints } from '../registry.ts'
import type { Action, View } from '../types.ts'
import { worlds2026 } from './worlds2026.ts'

// Exercise public reveals, private reorders and replacement breaches
// together. Several of these effects never appear in the Worlds field.
export function planningLists() {
  const lat = worlds2026().decks.nrdb99175
  const hiram = structuredClone(lat)
  hiram.format = 'open'
  hiram.identity = 'hiram_0mission_svensson_shadow_of_the_past'
  hiram.cards.transfer_of_wealth -= 2
  hiram.cards.cataloguer += 2
  const auCo = structuredClone(library['worlds26-02-corp'])
  auCo.format = 'open'
  auCo.cards.fujii_asset_retrieval--
  auCo.cards.hybrid_release--
  auCo.cards.flower_sermon = 2
  for (const [from, to] of Object.entries({
    phat_gioan_baotixita: 'public_health_portal', hansei_review: 'cultivate', boto: 'knowledge_seeker',
  })) {
    auCo.cards[to] = auCo.cards[from]
    delete auCo.cards[from]
  }
  const decks: Record<string, Deck> = { nrdb99175: lat, 'hiram-order': hiram, 'au-co-order': auCo }
  for (const [key, deck] of Object.entries(decks)) {
    const errors = validate(deck)
    if (errors.length) throw Error(key + ' · ' + errors.join(', '))
  }
  return decks
}

const counts = () => ({
  firstDraw: 0, turnDraw: 0, late: 0, basic: 0, priority: 0,
  known: 0, wrong: 0, held: 0, wrongHand: 0,
})

// Run *after* a policy chooses but before applying the action. Only
// this diagnostic compares a seat's beliefs with the hidden board.
// Reordering can already have committed the intended order in memory.
export function planReview() {
  const stats = { corp: counts(), runner: counts() }
  const first = { corp: -1, runner: -1 }, drew = { ...first }, priority = { ...first }
  function action(v: View, a: Action, g: Match, m: Memory) {
    const side = v.side, row = stats[side], known = m.revealed
    if (known?.top.some(Boolean) && !v.pickProgress?.orderedPrints && a.pickPurpose !== 'order') {
      row.known++
      if (known.top.some((id, i) => id && id !== g.corp.deck[i]?.id)) row.wrong++
    }
    if (known?.hand?.length) {
      row.held++
      if (known.hand.some(id => !g[rival(side)].hand.some(f => f.id === id))) row.wrongHand++
    }
    if (v.active !== side || v.phase !== 'action' || v.run) return
    if (a.kind === 'draw') {
      row.basic++
      if (drew[side] !== v.turn) {
        row.turnDraw++
        drew[side] = v.turn
        if (first[side] !== v.turn) row.firstDraw++
        else if (v[side].clicks === 1) row.late++
        if (priority[side] === v.turn) row.priority++
      }
    }
    if (first[side] !== v.turn && (a.clickCost || a.singleClick ||
        (a.kind === 'ability' && (cardHints[a.id!]?.clickBreach || cardHints[a.id!]?.clickDraw)) ||
        ['draw', 'credit', 'purge', 'play', 'run', 'advance', 'remove-tag', 'trash-resource'].includes(a.kind))) {
      first[side] = v.turn
      if (a.kind === 'play' && cardHints[a.id!]?.firstAction) priority[side] = v.turn
    }
  }
  return { stats, action }
}

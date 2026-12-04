import { cards } from '../catalog.ts'
import { dealSeed } from './deal.ts'
import { raid, type Heist } from './model.ts'
import { mastery } from './roster.ts'

// First offer self-contained run and access tools. Add engines that need
// particular support, then builds that ask you to plan the whole stack.
const trials = [
  { start: 3, cards: [mastery.mercury, mastery.shaper, mastery.anarch, mastery.criminal, mastery.loup, mastery.muslihat] },
  { start: 6, cards: [mastery.sable, mastery.hoshiko, mastery.tao] },
  { start: 10, cards: [mastery.arissana, mastery.topan, mastery.lat] },
]
export const firstTrial = trials[0].start
export const canDraft = (h: Heist) => (h.edition ?? 0) >= 23 && h.attempt >= firstTrial && h.job !== 'hq'

// Deal once on victory. Save the actual offer, including a declined one,
// so a restart or a later balance change can't reroll a pending choice.
export function offerTrial(h: Heist, matchId: string): Heist {
  const site = raid(h)
  if (!canDraft(h) || !site || site.trial || site.result) return h
  const held = [h.signature, ...h.loot]
  const consoleInDeck = held.some(id => cards[id].subtypes.includes('console'))
  const eligible = trials.filter(t => h.attempt >= t.start).flatMap(t => t.cards)
    .filter(id => !held.includes(id) && !h.sites!.some(s => s.trial === id) &&
      !(consoleInDeck && cards[id].subtypes.includes('console')))
  if (!eligible.length) return h
  const trial = eligible[dealSeed(matchId) % eligible.length]
  return { ...h, sites: h.sites!.map(s => s === site ? { ...site, trial } : s) }
}

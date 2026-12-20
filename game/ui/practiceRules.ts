import { cards, deckIssues, fixedList, formatSpec, type Deck } from '../catalog.ts'
import type { Organization } from '../deckOrganization.ts'
import { editionDecks, historicalMatchups, library, rebootRatings, skirmishOpponents, sparring, sparringSet, sparringSets, type SparringSet } from '../lists.ts'
import { rival, sides } from '../protocol.ts'
import { chosenFormat, defaultChoice, validChoice, type RuleChoice } from '../ruleChoice.ts'
import type { Side } from '../types.ts'

type Lists = Record<string, Deck>

function playable(deck?: Deck) {
  return deck && !deckIssues(deck).length
}

// Archiving hides a saved list from automatic selection. It never clears
// an explicit workshop test or a legal selection on either seat.
function candidates(all: Lists, org: Organization | undefined, ...selected: string[]) {
  if (!org) return all
  return Object.fromEntries(Object.entries(all).filter(([id]) => !org[id]?.archived || selected.includes(id)))
}

// Reboot has its own editions of patched cards. Offer native presets on
// both seats. Saved decks can still be inspected and checked under any rules.
function practiceLists(all: Lists, side: Side, format?: string) {
  const lists = editionDecks(all, side, format)
  if (format && formatSpec(format)?.pool.family === 'reboot') {
    for (const id of Object.keys(lists)) {
      if (library[id] && formatSpec(library[id].format)?.pool.family !== 'reboot') delete lists[id]
    }
  } else if (format) {
    for (const id of Object.keys(rebootRatings)) delete lists[id]
  }
  return lists
}

const byComplexity = Object.keys(rebootRatings).sort((a, b) => rebootRatings[a] - rebootRatings[b])

export function practiceRules(all: Lists, initial: string, saved?: RuleChoice | null, org?: Organization): RuleChoice | null {
  all = candidates(all, org, initial)
  if (initial) {
    // Testing a saved list must never switch the player's deck or its rules.
    const deck = all[initial]
    const exact = { exact: deck?.format }
    if (!deck || !validChoice(exact, 'skirmish')) return null
    return Object.values(practiceLists(all, rival(deck.side), deck.format)).some(playable) ? exact : null
  }
  if (saved !== undefined) return saved
  const format = chosenFormat(defaultChoice)
  return sides.every(side => Object.values(editionDecks(all, side, format)).some(playable)) ? defaultChoice : null
}

type Pair = { side: Side; key: string; enemy: string }
export type PracticeWorkshop = Pair & { choice: RuleChoice; remember: boolean; seat: Side }

// Reconsider selected decks only when the player changes rules. Profile updates
// must make a deleted or edited deck visible, never silently choose another.
export function practicePair(all: Lists, pair: Pair, choice: RuleChoice | null, org?: Organization): Pair {
  const format = choice ? chosenFormat(choice) : undefined
  // Fixed rules temporarily use both presets. Keep the constructed selections.
  if (format && fixedList(format)) return pair
  all = candidates(all, org, pair.key, pair.enemy)
  const pool = format ? formatSpec(format)?.pool : undefined
  const matchup = format && pool && historicalMatchups.find(m => m.pools.includes(pool.id) &&
    sides.every(side => all[m[side]] && playable({ ...all[m[side]], format })))
  // Follow the era while both seats are still an intact tournament pairing.
  // Otherwise keep each legal selection, including the player's saved decks.
  if (matchup && historicalMatchups.some(m => m[pair.side] === pair.key && m[rival(pair.side)] === pair.enemy))
    return { side: pair.side, key: matchup[pair.side], enemy: matchup[rival(pair.side)] }
  function pick(side: Side, id: string, opponent = false) {
    const decks = practiceLists(all, side, format)
    const legal = (key: string) => playable(decks[key]) && !(opponent && fixedList(decks[key].format))
    // The same faction shortcut uses different presets in Eternal. A
    // saved copy has its own key and must never be swapped out this way.
    const set = sparringSet(id)
    const eternal = pool?.family === 'eternal'
    if (pool && pool.family !== 'reboot' && (rebootRatings[id] || set && (set === 'eternal') !== eternal)) {
      const replacement = sparringDeck(side, eternal ? 'eternal' : 'faction', all[id]?.identity)
      if (legal(replacement)) return replacement
      if (matchup) return matchup[side]
    }
    if (legal(id)) return id
    if (matchup) return matchup[side]
    if (pool?.family === 'reboot') {
      const faction = cards[all[id]?.identity]?.faction
      const preset = byComplexity.find(key => cards[decks[key]?.identity]?.faction === faction && legal(key))
        ?? byComplexity.find(legal)
      if (preset) return preset
    }
    if (pool?.family === 'eternal') {
      const spar = Object.keys(sparringSets.eternal).find(legal)
      if (spar) return spar
    }
    return Object.keys(decks).find(k => !fixedList(decks[k].format) && legal(k))
      ?? (decks[id] ? id : Object.keys(decks)[0] ?? id)
  }
  return { side: pair.side, key: pick(pair.side, pair.key), enemy: pick(rival(pair.side), pair.enemy, true) }
}

// Eternal replaces the two modern shortcuts with Beyoken's faction set.
export function practiceSets(format?: string) {
  if (format && formatSpec(format)?.pool.family === 'reboot') return []
  const sets: SparringSet[] = format && formatSpec(format)?.pool.family === 'eternal'
    ? ['eternal'] : ['faction', 'advanced']
  return sets.filter(set =>
    !format || Object.values(sparringSets[set]).every(deck => playable({ ...deck, format })))
}

// Switching sets keeps both factions, even after swapping seats.
export function sparringDeck(side: Side, set: SparringSet = 'faction', identity?: string) {
  const options = Object.entries(sparringSets[set]).filter(([, d]) => d.side === side)
  const faction = identity && cards[identity]?.faction
  return (options.find(([, d]) => cards[d.identity].faction === faction) ?? options[0])[0]
}

export function initialPracticePair(all: Lists, choice: RuleChoice | null, initial = '', org?: Organization) {
  all = candidates(all, org, initial)
  const key = initial || sparringDeck('runner')
  const deck = all[key]
  const side = deck?.side ?? 'runner'
  const options = deck && !fixedList(deck.format) && !sparringSet(key)
    ? skirmishOpponents(all, deck) : {}
  const enemy = Object.keys(options).find(k => options[k].format === deck.format)
    ?? sparringDeck(rival(side), sparringSet(key))
  const pair = practicePair(all, { key, side, enemy }, choice)
  return initial ? { ...pair, key } : pair
}

// Teaching rules temporarily hide the constructed selections. Swapping sides
// must keep those selections so they can be restored after the teaching game.
export function practiceSeats(all: Lists, selection: Pair, format?: string) {
  const { side, enemy } = selection
  const other = rival(side)
  const preset = format && fixedList(format) ? format : undefined
  const key = preset && all[selection.key]?.format !== preset ? preset + '-' + side : selection.key
  const lists = practiceLists(all, side, format)
  const deck = lists[key]
  const fixed = deck && fixedList(deck.format)
  const against = fixed ? deck.format + '-' + other : enemy
  const bots = practiceLists(all, other, format)
  if (!format) for (const id of Object.keys(bots)) if (fixedList(bots[id].format)) delete bots[id]
  const bot = fixed ? all[against] : bots[against]
  // Keep the browser's faction group consistent with the shortcut. Saved
  // copies and an explicit selection from the workshop remain playable.
  if (format && formatSpec(format)?.pool.family === 'eternal') {
    for (const id of Object.keys(sparring)) {
      delete lists[id]
      delete bots[id]
    }
  }
  const swapped = preset ? { side: other, key: enemy, enemy: selection.key }
    : { side: other, key: against, enemy: fixed ? sparringDeck(side) : key }
  // Sending a preset key for a revalidated bot would reload its original edition.
  const request = { side, deck, enemy: bot === library[against] ? against : bot }
  return { preset, key, against, fixed, lists, bots, deck, bot, swapped, request }
}

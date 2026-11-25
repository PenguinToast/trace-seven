import { cardLocations } from './choiceLabels.ts'
import type { Action, Face, Side, View } from '../../types.ts'

// One printed click ability, one legal action for this copy. Check the
// complete decision, even when a lesson shows only its scripted option.
// Other costs, paid windows and cards with more than one mode keep their menu.
export function clickAbility(v: View, a: Action, rules: string): string | undefined {
  if (
    v.phase !== 'action' ||
    a.kind !== 'ability' ||
    !a.card ||
    a.secondary ||
    v.actions.some((other) => other !== a && other.card === a.card)
  )
    return
  const lines = rules.split('\n').filter((line) => line.includes(':'))
  if (lines.length !== 1 || !/(^|→\s*)\[click\]:/.test(lines[0]) || /suffer .*damage/i.test(lines[0])) return

  // Fit the verb and target or amount on a small card. The hover and
  // accessible labels retain the full action and its click cost.
  const label = a.label.replace(/^Spend 1 click to /, '')
  const run = /^Run (R&D|HQ|Archives)\b/i.exec(label)
  if (run) return 'Run ' + run[1]
  const amount = /^(Take|Gain|Place|Draw) (\d+)( credits?)?/.exec(label)
  if (amount) return amount[1] + ' ' + amount[2] + (amount[3] ? '₡' : '')
  if (label.startsWith('Load 1 and take')) return 'Cash out'
  if (label === 'add a power counter') return '+1 power'
  const verb = label.split(' ')[0]
  return verb[0].toUpperCase() + verb.slice(1)
}

// Only these actions can be inferred from pointing at a card. In particular,
// two effects on the same card in a trigger-order prompt aren't interchangeable.
const cardMoves = new Set([
  'play',
  'select',
  'rez',
  'advance',
  'score',
  'ability',
  'dynamic-ability',
  'expend',
  'trash-resource',
])

export function board(v: View, actions: Action[], chosen?: Face) {
  const faces = new Map(
    [...v[v.side].hand, ...v.rig, ...v.servers.flatMap((s) => [...s.root, ...s.ice])].map((f) => [f.uid, f]),
  )
  // Check the *whole* legal menu for ambiguity, even during a guided match.
  const targets = new Map<string, Action>()
  const routed = new Set<Action>()
  for (const s of [...v.servers, { id: 'new', label: 'New remote' }]) {
    const matches = v.actions.filter((a) =>
      chosen
        ? a.kind === 'play' && a.card === chosen.uid && a.server === s.id
        : (a.kind === 'run' && a.server === s.id && s.id !== 'new') ||
          (v.phase === 'choice' && a.kind === 'choice' && !a.card && a.label === s.label),
    )
    if (matches.length !== 1 || !actions.includes(matches[0])) continue
    targets.set(s.id, matches[0])
    routed.add(matches[0])
  }

  // On a highlighted server the cards themselves are buttons for the
  // destination. Keep any *other* decisions about those cards in the panel.
  for (const s of v.servers) if (targets.has(s.id)) for (const f of [...s.root, ...s.ice]) faces.delete(f.uid)
  // Discard cards have their own controls even if Archives is a run target.
  // Never mark a concealed or unknown copy based on a title or list position.
  const discards = new Map<string, Side>()
  const piles = { corp: new Set<Face>(), runner: new Set<Face>() }
  for (const side of ['corp', 'runner'] as const) {
    for (const f of v[side].discard) {
      if (!f.id) continue
      faces.set(f.uid, f)
      discards.set(f.uid, side)
    }
  }
  const cards = new Map<Action, Face>()
  const primary: Action[] = [],
    extra: Action[] = []
  for (const a of actions) {
    if (routed.has(a)) continue
    const face = a.card && faces.get(a.card)
    if (chosen) {
      if (a.card === chosen.uid) primary.push(a)
    } else if (face && v.phase !== 'access' && (cardMoves.has(a.kind) || a.cardPick)) {
      cards.set(a, face)
      const discard = discards.get(face.uid)
      if (discard) piles[discard].add(face)
    } else if (a.secondary) {
      extra.push(a)
    } else {
      // Includes cards in hidden piles, hosted cards and identity abilities.
      primary.push(a)
    }
  }
  return { targets, cards, piles, primary, extra }
}

export const isCardPick = (a: Action) => a.kind === 'select' || !!a.cardPick

export function canKeepAll(a: Action) {
  const plan = a.serverInstall
  return !!plan && !plan.minimum && !plan.required?.length
}

// Only an explicit card selection can open the chooser. An ordinary turn
// with playable cards in Archives or the heap must stay on the board.
export function cardChoices(v: View, actions: Action[]) {
  if (v.phase !== 'choice' || !actions.some(isCardPick)) return
  const locations = cardLocations(v)
  const items = actions.filter(isCardPick).map(a => {
    const spot = a.card ? locations.get(a.card) : undefined
    // Searches can expose eligible cards without revealing deck order.
    // Never look up a hidden choice by its label or by the order of a pile.
    const face = spot?.face ?? { uid: a.card || a.key, id: a.id }
    return { a, face, zone: spot?.zone || '', onBoard: !!spot?.onBoard }
  })
  return {
    items,
    automatic: items.some(item => !item.onBoard),
    alternatives: actions.filter(a => !isCardPick(a)),
  }
}

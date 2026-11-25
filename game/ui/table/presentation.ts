import { board, canKeepAll, isCardPick } from './board.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { title, text } from '../shared.tsx'
import { stops } from '../../engine/timing.ts'

type Menu = ReturnType<typeof board>

export const spec = (p: Face) => {
  const c = cards[p.id || '']
  return p.face ? c?.faces[p.face - 1] : c
}
export const faceArt = (p: Face) => spec(p)?.art
export const capitalize = (s: string) => s[0].toUpperCase() + s.slice(1)
const clean = (v: string) => text(v).replace(/[-_]/g, ' ')
export const discardName = (side: Side) => (side === 'corp' ? 'Archives' : 'Heap')

export type GuidePoint = { card?: string; server?: string; action?: string; back?: boolean; hint?: string }

// Point to the next control in the ordinary play path. Some decisions (e.g.
// selecting a card inside the stack) have no corresponding face on the table.
export function guidePoint(v: View, a: Action, chosen: Face | undefined, site?: string): GuidePoint {
  if (chosen && chosen.uid !== a.card) return { back: true }
  const hasCard = (f: Face) => f.uid === a.card
  if (a.card && !chosen) {
    const hand = v[v.side].hand.find(hasCard)
    const rig = v.rig.find(hasCard)
    const host = v.servers.find((s) => s.ice.some(hasCard) || s.root.some(hasCard))
    const ice = host?.ice.find(hasCard)
    const face = hand || rig || ice || host?.root.find(hasCard)
    if (face) {
      const where = hand ? 'in your hand' : rig ? 'in your rig' : (ice ? 'protecting ' : 'in ') + host!.label
      return { card: face.uid, hint: 'Select ' + title(face) + ' ' + where }
    }
  }
  if (site) {
    const label = v.servers.find((s) => s.id === site)?.label || 'New remote'
    const what = a.kind === 'run' ? ' to run' : a.kind === 'play' ? ' to install' : ''
    return { server: site, hint: 'Select ' + label + what }
  }
  return { action: a.key }
}

export const here = (next: boolean | undefined) =>
  next ? { 'data-guide': true, 'aria-describedby': 'lesson-instruction' } : {}

export function pileOf(menu: Menu, a?: Action) {
  const f = a && menu.cards.get(a)
  return f && sides.find((s) => menu.piles[s].has(f))
}

const runPhases: Record<string, string> = {
  initiation: 'Run begins',
  'approach-ice': 'Approach ice',
  'encounter-ice': 'Encounter ice',
  movement: 'Movement',
  'approach-server': 'Approach server',
  success: 'Successful run',
  breach: 'Breach',
  'run-end': 'Run ends',
}

export function describeBoard(v: View, menu: Menu, chosen?: Face) {
  const priority = v.window && v.phase !== 'action' ? v.window : undefined
  const phase = priority
    ? stops[priority]
    : v.run?.phase === 'movement' && v.phase === 'movement'
    ? 'Continue or jack out'
    : v.run
    ? runPhases[v.run.phase] ?? capitalize(clean(v.run.phase))
    : capitalize(clean(v.phase))
  const stage = v.run
    ? (v.servers.find((s) => s.id === v.run!.server)?.label ?? 'Former remote') + '　/　' + phase
    : phase
  const autoFocus = v.focus?.id ? v.focus : undefined
  const focus = chosen || autoFocus
  // A decision before passing can be easy to miss when the card is offscreen.
  const ready = Array.from(menu.cards.keys()).filter((a) => !a.secondary)
  const attention =
    ready.find((a) => a.kind === 'score') ||
    ready.find((a) => a.kind === 'rez' && a.card === v.run?.ice) ||
    ready.find((a) => isCardPick(a) || a.dynamic === 'auto-pump-and-break') ||
    (priority && ready[0])
  const choosingSite = menu.targets.size > 0 && (chosen || v.phase === 'choice')
  const piles = sides.filter((s) => menu.piles[s].size).map(discardName).join(' or ')
  const onlyPiles = ready.length && ready.every((a) => !!pileOf(menu, a))
  const editZone = choosingSite && [...menu.targets.values()].find(canKeepAll)?.serverInstall?.zone
  const pointer = editZone
    ? `Add keeps every card. To trash installed cards, use Edit ${editZone}…`
    : choosingSite
    ? chosen || !v.prompt
      ? 'Choose a highlighted server'
      : ''
    : attention?.kind === 'score'
    ? 'Ready to score · ' + title(menu.cards.get(attention)!)
    : attention && isCardPick(attention)
    ? onlyPiles
      ? 'Choose a card in ' + piles
      : 'Choose a highlighted card' + (piles ? ' or open ' + piles : '')
    : attention?.kind === 'rez' && attention.card === v.run?.ice
    ? 'Rez available on the ice'
    : attention?.dynamic === 'auto-pump-and-break'
    ? 'Break with ' + title(menu.cards.get(attention)!)
    : piles
    ? 'Card available in ' + piles
    : priority && attention
    ? 'Abilities on highlighted cards'
    : ''

  return { priority, phase, stage, focus, attention, choosingSite, pointer }
}

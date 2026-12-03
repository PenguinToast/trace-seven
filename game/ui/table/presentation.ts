import { board, isCardPick, runDestination } from './board.ts'
import { useCardArt } from '../cards/artwork.ts'
import { cards } from '../../catalog.ts'
import type { Action, BreakQuote, Face, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { title } from '../cards/names.ts'
import { text } from '../symbols.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { runWindow } from './runWindows.ts'
import { priorityStep } from '../../decisionLabels.ts'
import { resolvingCard } from './choiceLabels.ts'
import { discardName } from './piles.ts'

type Menu = ReturnType<typeof board>

export function drawOrder(name: string, ids: string[]) {
  return { title: name + ' · draw order', faces: ids.map((id, i) => ({ id, uid: 'draw-' + i })) }
}

export const spec = (p: Face) => {
  const c = cards[p.id || '']
  return p.face ? c?.faces[p.face - 1] : c
}
export const faceArt = (p: Face) => spec(p)?.art
export function useFaceArt() {
  const art = useCardArt()
  return (p: Face) => {
    const path = faceArt(p)
    return path && art(path)
  }
}
export const capitalize = (s: string) => s[0].toUpperCase() + s.slice(1)
const clean = (v: string) => text(v).replace(/[-_]/g, ' ')
export { discardName }

export function priceLabel(action: Action) {
  const cost = action.installCost ?? action.creditCost
  return cost === undefined ? '' : (cost ?? 'X') + '₡'
}

export function breakPrice(q: BreakQuote, n: number) {
  if (q.otherCost) return q.otherCost.replace(/^trash .+/i, 'Trash').replace(/ counter$/, '')
  const { credits, clicks } = breakCost(q, n)
  return clicks ? clicks + (clicks === 1 ? ' click' : ' clicks') : credits + '₡'
}

export function fullBreakLabel(action: Action) {
  const price = priceLabel(action)
  return price ? 'Break all · ' + price : 'Break all'
}

export function resourceTrashLabel(action: Action, face?: Face) {
  return 'Trash' + (face ? ' ' + title(face) : '') + ' · 1 click · ' + priceLabel(action)
}

export function cardActionLabel(action: Action) {
  if (action.kind === 'play' && action.pickVerb) return action.pickVerb
  const type = action.id && cards[action.id]?.type
  const install = action.kind === 'play' && type !== 'operation' && type !== 'event'
  const verb = install ? 'Install' : action.kind === 'trash-resource' ? 'Trash' : capitalize(action.kind)
  const cost = priceLabel(action)
  return cost ? verb + ' ' + cost : verb
}

// The two-player mat, read from the Corp seat. Keep engine and replay order intact.
export const centrals: Record<string, { position: number; zone: string; icon: 'archives' | 'rd' | 'hq' }> = {
  archives: { icon: 'archives', position: 0, zone: 'Discard' },
  rd: { icon: 'rd', position: 1, zone: 'Deck' },
  hq: { icon: 'hq', position: 2, zone: 'Hand' },
}

export function serverOrder(servers: View['servers'], side: Side) {
  const row = [...servers].sort((a, b) => (centrals[a.id]?.position ?? 3) - (centrals[b.id]?.position ?? 3))
  return side === 'corp' ? row : row.reverse()
}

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
      const where = hand ? 'in your hand' : rig ? (v.side === 'runner' ? 'in your rig' : 'in the Runner’s rig') : (ice ? 'protecting ' : 'in ') + host!.label
      return { card: face.uid, hint: 'Select ' + title(face) + ' ' + where }
    }
  }
  if (site) {
    const label = v.servers.find((s) => s.id === site)?.label || 'New remote'
    const what = runDestination(a) ? ' to run' : a.kind === 'play' ? ' to install' : ''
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
  const priority = priorityStep(v)
  const phase = priority
    ? priority.phase
    : v.run?.phase === 'movement' && v.phase === 'movement'
    ? 'Continue or jack out'
    : v.run
    ? runPhases[v.run.phase] ?? capitalize(clean(v.run.phase))
    : capitalize(clean(v.phase))
  const attacked = v.run && (v.servers.find(s => s.id === v.run!.server)?.label ?? 'Former remote')
  const stage = !v.run ? phase
    : v.run.replacement && ['success', 'breach', 'access'].includes(v.run.phase) ? attacked + ' · Success'
    : attacked + (v.runSource ? ' · ' : '　/　') + phase
  const autoFocus = v.focus?.id ? v.focus : undefined
  const focus = chosen || autoFocus || (v.pickGroup ? resolvingCard(v) : undefined)
  // A decision before passing can be easy to miss when the card is offscreen.
  const ready = Array.from(menu.cards.keys()).filter((a) => !a.secondary)
  const opportunity = !chosen && priority ? runWindow(v, menu, !!priority.fires) : undefined
  const attention = opportunity?.source || opportunity?.attention ||
    ready.find((a) => a.kind === 'score') ||
    ready.find((a) => a.kind === 'rez' && a.card === v.run?.ice) ||
    ready.find((a) => isCardPick(a) || a.dynamic === 'auto-pump-and-break') ||
    (priority && !opportunity?.cue ? ready[0] : undefined)
  const choosingSite = menu.targets.size > 0 && (chosen || v.phase === 'choice')
  const piles = sides.filter((s) => menu.piles[s].size).map(discardName).join(' or ')
  const onlyPiles = ready.length && ready.every((a) => !!pileOf(menu, a))
  const pointer = opportunity?.cue ?? (choosingSite
    ? chosen || !v.prompt
      ? chosen && menu.primary.some(a => a.kind === 'expend')
        ? 'Install at a server or expend from HQ.'
        : 'Choose a highlighted server'
      : ''
    : attention?.kind === 'score'
    ? 'Ready to score · ' + title(menu.cards.get(attention)!)
    : attention?.pickPurpose === 'access' && menu.primary.some(a => a.pickPurpose === 'access' && !a.card)
    ? 'Access a highlighted root card or the central card below.'
    : attention && isCardPick(attention)
    ? onlyPiles
      ? 'Choose a card in ' + piles
      : 'Choose a highlighted card' + (piles ? ' or open ' + piles : '')
    : attention?.kind === 'rez' && attention.card === v.run?.ice
    ? 'Rez available on the ice'
    : attention?.dynamic === 'auto-pump-and-break'
    ? 'Break with ' + title(menu.cards.get(attention)!)
    : piles && !chosen
    ? 'Card available in ' + piles
    : v.window === 'start-window' && attention?.kind === 'rez'
    ? 'You can rez highlighted cards before turn-start effects resolve.'
    : priority && v.run && ready.length === 1 && attention?.kind === 'ability' && attention.pickVerb
    ? title(menu.cards.get(attention)!) + ' · ' + attention.pickVerb
    : priority && attention
    ? 'Abilities on highlighted cards'
    : '')

  return { priority, phase, stage, focus, attention, choosingSite, pointer, opportunity }
}

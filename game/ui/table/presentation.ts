import { decisionPrompt } from './prompts.ts'
import { catalogKey, opaque, joinMessages, msg, named, serverName, type Message } from '../../engine/messages.ts'
import { board, earlyChoicePass, isCardPick, runDestination, runWarning } from './board.ts'
import { useCardArt } from '../cards/artwork.ts'
import { cards } from '../../catalog.ts'
import type { Action, BreakQuote, CounterCost, Face, Side, View } from '../../types.ts'
import { sides } from '../../protocol.ts'
import { title, titleMessage } from '../cards/names.ts'
import { text } from '../symbols.ts'
import { counter } from '../../engine/logMessages.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { runWindow } from './runWindows.ts'
import { priorityStep } from '../../decisionLabels.ts'
import { resolvingCard } from './choiceLabels.ts'
import { discardName } from './piles.ts'

type Menu = ReturnType<typeof board>

export function drawOrder(name: 'Stack' | 'R&D', ids: string[]) {
  return { title: msg('{0} · draw order', msg(name)), faces: ids.map((id, i) => ({ id, uid: 'draw-' + i })) }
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
  return opaque(cost === undefined ? '' : (cost ?? 'X') + '₡')
}

function breakerPrice(price: Message, cost?: CounterCost, free = false) {
  if (!cost) return price
  const counters = counter(cost.count, cost.type)
  return free ? counters : joinMessages([price, counters], ' + ')
}

export function fullBreakPrice(a: Action) {
  const price = priceLabel(a)
  return price ? breakerPrice(msg('{0}', price), a.counterBoost ?? a.breakCounter, !a.creditCost) : undefined
}

export function breakPrice(q: BreakQuote, n: number) {
  if (q.otherCostMessage) return q.otherCostMessage
  if (q.otherCost) return msg('@legacy', q.otherCost)
  const { credits, clicks, counterBoost, breakCounter } = breakCost(q, n)
  return clicks ? named(clicks === 1 ? '{n} click' : '{n} clicks', { n: clicks }) : breakerPrice(msg('{0}₡', credits), counterBoost ?? breakCounter, !credits)
}

export function resourceTrashLabel(action: Action, face?: Face) {
  return 'Trash' + (face ? ' ' + title(face) : '') + ' · 1 click · ' + priceLabel(action)
}

export function cardActionMessage(action: Action) {
  if (action.kind === 'play' && action.pickVerb) return action.pickVerbMessage ?? msg('@legacy', action.pickVerb)
  const type = action.id && cards[action.id]?.type
  const install = action.kind === 'play' && type !== 'operation' && type !== 'event'
  const verb = install ? 'Install' : action.kind === 'trash-resource' ? 'Trash' : capitalize(action.kind)
  const cost = priceLabel(action)
  return cost ? joinMessages([msg(catalogKey(verb)), msg('{0}', cost)], ' ') : msg(catalogKey(verb))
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

export type GuidePoint = { card?: string; server?: string; action?: string; back?: boolean; hint?: Message }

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
      const card = titleMessage(face)
      const hint = hand ? msg('Select {0} in your hand', card)
        : rig ? msg(v.side === 'runner' ? 'Select {0} in your rig' : 'Select {0} in the Runner’s rig', card)
        : msg(ice ? 'Select {0} protecting {1}' : 'Select {0} in {1}', card, serverName(host!.label))
      return { card: face.uid, hint }
    }
  }
  if (site) {
    const server = serverName(v.servers.find((s) => s.id === site)?.label || 'New remote')
    const hint = runDestination(a) && !runWarning(a) ? msg('Select {0} to run', server)
      : a.kind === 'play' ? msg('Select {0} to install', server) : named('Select {server}', { server })
    return { server: site, hint }
  }
  return { action: a.key }
}

export const here = (next: boolean | undefined) =>
  next ? { 'data-guide': true, 'aria-describedby': 'lesson-instruction' } : {}

export function pileOf(menu: Menu, a?: Action) {
  const f = a && menu.cards.get(a)
  return f && sides.find((s) => menu.piles[s].has(f))
}

// Standard em spaces avoid a cold CJK font fallback on an otherwise
// Latin-script run ribbon, including the separator inside the stage.
export const stageSeparator = '\u2003/\u2003'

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
    ? msg('Continue or jack out')
    : msg(catalogKey(v.run ? runPhases[v.run.phase] ?? capitalize(clean(v.run.phase)) : capitalize(clean(v.phase))))
  const attacked = serverName(v.servers.find(s => s.id === v.run?.server)?.label ?? 'Former remote')
  const stage = !v.run ? phase
    : v.run.replacement && ['success', 'breach', 'access'].includes(v.run.phase) ? joinMessages([attacked, msg('Success')])
    : joinMessages([attacked, phase], v.runSource ? ' · ' : stageSeparator)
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
  const choosingSite = (menu.targets.size > 0 || menu.rootHosts.size > 0) && (chosen || v.phase === 'choice')
  const chooseSite = () => msg(menu.rootHosts.size ? 'Choose a highlighted server or host' : 'Choose a highlighted server')
  const pileCues = chosen || choosingSite ? [] : sides.filter(s => menu.piles[s].size)
  const onlyPiles = ready.length && ready.every((a) => !!pileOf(menu, a))
  const attentionCard = () => titleMessage(menu.cards.get(attention!)!)
  const pointer = !chosen && earlyChoicePass(v)
    ? choosingSite ? chooseSite() : ready.length ? msg('Abilities on highlighted cards') : undefined
    : opportunity?.cue ?? (choosingSite
    ? chosen || !decisionPrompt(v)
      ? chosen && !menu.rootHosts.size && menu.primary.some(a => a.kind === 'expend')
        ? msg('Install at a server or expend from HQ.')
        : chooseSite()
      : undefined
    : attention?.kind === 'score'
    ? msg('Ready to score · {0}', attentionCard())
    : attention?.pickPurpose === 'access' && menu.primary.some(a => a.pickPurpose === 'access' && !a.card)
    ? msg('Access a highlighted root card or the central card below.')
    : attention && isCardPick(attention)
    ? onlyPiles ? undefined : msg('Choose a highlighted card')
    : attention?.kind === 'rez' && attention.card === v.run?.ice
    ? msg('Rez available on the ice')
    : attention?.dynamic === 'auto-pump-and-break'
    ? msg('Break with {0}', attentionCard())
    : pileCues.length
    ? undefined
    : v.window === 'start-window' && attention?.kind === 'rez'
    ? msg('You can rez highlighted cards before turn-start effects resolve.')
    : priority && v.run && ready.length === 1 && attention?.kind === 'ability' && attention.pickVerb
    ? joinMessages([attentionCard(), attention.pickVerbMessage ?? msg('@legacy', attention.pickVerb)])
    : priority && attention
    ? msg('Abilities on highlighted cards')
    : undefined)

  return { priority, phase, stage, focus, attention, choosingSite, pointer, pileCues, opportunity }
}

import { decisionPrompt } from './prompts.ts'
import { runIce } from '../../decisionLabels.ts'
import { installHostUid } from '../../engine/installLocation.ts'
import { english, msg, type Message } from '../../engine/messages.ts'
import { cardLocations } from './choiceLabels.ts'
import { hostedRows } from './hosted.ts'
import { isTraceSpend } from './traceBids.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face, Player, Side, UnavailableAction, View } from '../../types.ts'

export function ambushAsset(id?: string) {
  const card = id && cards[id]
  return !!card && card.type === 'asset' && card.subtypes.includes('ambush')
}

// Score takes precedence unless the agenda rewards extra advancement.
// Keep this consistent across board states. The repeat guard checks
// Advance without a face. A legal Score always ends that burst.
export function corpShortcut(plays: readonly Action[], face?: Face) {
  const score = plays.find(a => a.kind === 'score')
  if (score) return face && !face.overadvanceBenefit ? score : undefined
  // Never turn the next tap on an ambush into a rez when clicks run out.
  if (plays.length === 2 && plays.some(a => a.kind === 'rez'))
    return plays.find(a => a.kind === 'advance')
  if (plays.length !== 1) return
  const [a] = plays
  if (a.kind === 'advance' || (a.kind === 'rez' && !ambushAsset(a.id))) return a
}

// The badge and the full action have different space budgets. Keep both
// independent of the wording of the action or the selected language.
const modeBadges = new Map<string, Message>([
  ['jack-out', msg('Jack out')], ['remove-tag', msg('−1 tag')],
  ['gain', msg('Credits')], ['draw', msg('Draw')], ['charge', msg('Charge')],
  ['weaken', msg('Weaken')], ['install', msg('Install')], ['host', msg('Host')],
  ['run', msg('Run')], ['trash', msg('Trash')], ['extra-clicks', msg('Clicks')],
])

export function abilityMessage(a: Action): Message {
  return a.pickVerbMessage ?? (a.pickVerb ? msg('@legacy', a.pickVerb) : modeBadges.get(a.abilityMode ?? '') ?? msg('Ability'))
}

export function abilityLabel(a: Action) {
  return english(abilityMessage(a))
}

// The Runner has priority alongside Approach / Jack out without a separate window prompt.
export const isMovementDecision = (v: View) =>
  !!v.movementChoice && v.phase === 'movement' && v.actions.some(a => a.kind === 'jack-out')

// An interrupted answer can outlive the window during payments and other
// choices. Only the combined menu has both a question and a priority pass.
export function earlyChoicePass(v: View) {
  if (!v.earlyChoice) return
  if (v.phase === 'action' && v.earlyChoice.state === 'open')
    return v.actions.find(a => a.kind === 'end-turn')
  if (v.window && v.phase === 'choice')
    return v.actions.find(a => a.kind === 'continue')
}

export function identityOffers(player: Player, actions: Action[]) {
  return actions.filter(a => a.card === player.identity.uid && (a.kind === 'ability' || a.kind === 'dynamic-ability'))
}

export function identityButtonActions(player: Player, actions: Action[]) {
  if (!player.identityAbility || player.identityAbility.used || player.identity.suppressed) return []
  return identityOffers(player, actions).filter(a => !a.secondary && !a.trigger && !a.cardPick)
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

export const runDestination = (a: Action) => a.kind === 'run' || a.pickPurpose === 'run' || !!a.runTargets?.length

// The card quotes affordable shortcuts. A subsequent server decision
// warns on each legal choice that can't start a run.
export function runWarning(a: Action) {
  if (a.pickPurpose === 'run') return a.playWarningMessage
  if (a.runTargets?.length === 0)
    return a.playWarningMessage ?? msg('No affordable server for this run')
}

// In manual timing a lone, unavoidable server can appear as a choice
// even after the Runner confirmed the card's warning.
export function runConfirmation(a: Action, offers: number) {
  if (a.pickPurpose === 'run' && offers === 1) return
  return runWarning(a)
}

// The next click and the current paid ability can use the same card.
// All board inputs, including drag destinations and Quick Play, must see
// just one complete menu. Keep the actual snapshot for history and motion.
export function nextActionView(v: View): View | undefined {
  if (v.winner || v.run || v.phase !== 'response' || v.active !== v.side ||
      v.decision !== v.side || !v.nextActions?.length) return
  return { ...v, phase: 'action', actions: v.nextActions, nextActions: undefined,
    unavailable: v.nextUnavailable, nextUnavailable: undefined,
    window: undefined, pause: undefined, prompt: undefined, promptMessage: undefined, focus: undefined }
}

// Installs specify their server directly. A choice exposes its destination
// as a mode only for these purposes. Other modes can also be named “HQ”.
export function targetSite(a: Action) {
  if (a.server) return a.server
  if (a.kind !== 'choice' || typeof a.mode !== 'string' || a.mode === 'decline') return
  if (a.pickPurpose === 'run' || a.pickPurpose === 'targetServer' || a.pickPurpose === 'moveUpgrade') return a.mode
}

// On a small board the destination can scroll under the finger that
// just selected a card. Accept that second tap only while placing it.
export function installFollowup(detail: number, target: Action | undefined, chosen: Face | undefined) {
  return detail === 2 && !!chosen && target?.kind === 'play' && !!target.server && target.card === chosen.uid
}

function serverTargets(v: View, actions: Action[], chosen?: Face, guided = false) {
  // Check the *whole* legal menu for ambiguity, even during a guided match.
  const targets = new Map<string, Action>()
  const rootHosts = new Map<string, Action>()
  if (!actions.length) return { targets, rootHosts }
  const sites = new Set([...v.servers.map(s => s.id), 'new'])
  if (v.side === 'corp' && (chosen || v.phase === 'choice')) {
    for (const a of actions) {
      if (!a.server || a.card !== chosen?.uid) continue
      const host = installHostUid(a.server)
      if (host && v.servers.some(s => s.root.some(f => f.uid === host && f.id))) sites.add(a.server)
    }
  }
  for (const site of sites) {
    const matches = v.actions.filter((a) =>
      chosen
        ? a.card === chosen.uid && ((a.kind === 'play' && a.server === site) ||
          (a.runTargets?.includes(site) && (!guided || a.runTargets.length === 1)))
        : (a.kind === 'run' && a.server === site && site !== 'new') ||
          (v.phase === 'choice' && a.kind === 'choice' && !a.card && targetSite(a) === site),
    )
    if (matches.length !== 1 || !actions.includes(matches[0])) continue
    // Keep the named panel button for a host in a crowded root. Only
    // the host tile selects it. The server still owns replacement review.
    const host = installHostUid(site)
    if (host) rootHosts.set(host, matches[0])
    else targets.set(site, matches[0])
  }
  return { targets, rootHosts }
}

// Dropping on the rig plays or installs from hand. Never infer an ability
// from that drop, or choose between two play modes, even in a lesson.
export function playDrop(v: View, actions: readonly Action[], uid: string) {
  if (!uid || !v[v.side].hand.some(f => f.uid === uid)) return
  const plays = v.actions.filter(a => a.card === uid && a.kind === 'play' && !a.server)
  if (plays.length === 1 && !plays[0].secondary && actions.includes(plays[0])) return plays[0]
}

export function hostDrop(play?: Action, taught?: Action) {
  if (!taught && !play?.replaces?.length && (play?.iceHosts?.length || play?.rigHosts?.length)) return play
}

function cardTargets(v: View, targets: Map<string, Action>, idle: boolean) {
  const faces = new Map<string, Face>()
  const hosted = new Map<string, Face>()
  const add = (zone: Face[], destination = false) => {
    for (const f of zone) {
      if (!destination) faces.set(f.uid, f)
      // The contents tab is independently operable, including on a
      // run destination. Only installed copies have ordinary turn actions.
      if (idle && f.hosted?.length) for (const { face } of hostedRows(f)) {
        if (face.hostedState === 'installed') hosted.set(face.uid, face)
      }
    }
  }
  add(v[v.side].hand)
  add(v.rig)
  // A combined question leaves playable cards on the destination accessible.
  // For ordinary server picks the whole tile selects a destination.
  const early = earlyChoicePass(v)
  for (const s of v.servers) {
    const destination = targets.has(s.id) && !early
    if (destination && !idle) continue
    add(s.root, destination)
    add(s.ice, destination)
  }
  // Discard cards have their own controls even if Archives is a run target.
  // Never mark a concealed or unknown copy based on a title or list position.
  const discards = new Map<string, Side>()
  for (const side of ['corp', 'runner'] as const) {
    for (const f of v[side].discard) {
      if (!f.id) continue
      faces.set(f.uid, f)
      discards.set(f.uid, side)
    }
  }
  return { faces, hosted, discards }
}

// Selecting or dragging a card changes the routes, but not the offers
// on each copy. Keep those arrays for the lifetime of the decision.
export function cardOffers(actions: Action[]) {
  const plays = new Map<string, Action[]>()
  const warnedCards = new Set<string>()
  for (const a of actions) {
    // Keep warned plays available for explicit review, never a direct tap.
    if (a.card && a.playWarning) warnedCards.add(a.card)
    // Card affordances need all visible actions on this copy, including
    // installs routed to a server and actions shown in the panel.
    if (a.card && !a.secondary) {
      const options = plays.get(a.card)
      if (options) options.push(a)
      else plays.set(a.card, [a])
    }
  }
  return { plays, warnedCards }
}

export function board(v: View, actions: Action[], chosen?: Face, guided = false, offers = cardOffers(actions)) {
  const { targets, rootHosts } = serverTargets(v, actions, chosen, guided)
  const routed = new Set(targets.values())
  // Keep a combined prompt focused on the decision. Inspecting the
  // identity still opens its full menu, including with Quick Play off.
  const pass = earlyChoicePass(v)
  if (!guided && !chosen && (pass || isMovementDecision(v))) {
    if (pass && v.stops) routed.add(pass) // Available in Timing.
    for (const a of identityButtonActions(v[v.side], actions)) routed.add(a)
  }
  const idle = !chosen && !guided && v.phase === 'action' && !v.run && !decisionPrompt(v) && !v.earlyChoice
  const direct = v.phase !== 'access' && actions.length ? cardTargets(v, targets, idle) : undefined
  const piles = { corp: new Set<Face>(), runner: new Set<Face>() }
  const cards = new Map<Action, Face>()
  const { plays, warnedCards } = offers
  const primary: Action[] = [],
    extra: Action[] = []
  let emptyPurge: Action | undefined
  for (const a of actions) {
    // Inspecting the source still offers its ordinary activation. Picking
    // a destination on the board is an optional shortcut to that play.
    if (routed.has(a) && !a.runTargets) continue
    const face = a.card && (direct?.faces.get(a.card) ??
      (!a.secondary && !a.trigger && !isCardPick(a) && !a.earlyAnswer ? direct?.hosted.get(a.card) : undefined))
    const onCard = face && (cardMoves.has(a.kind) || a.cardPick)
    const discard = onCard && direct?.discards.get(face.uid)
    if (discard) piles[discard].add(face)
    if (chosen) {
      if (a.card === chosen.uid) primary.push(a)
    } else if (onCard) {
      cards.set(a, face)
    } else if (!guided && a.kind === 'purge' && a.emptyPurge) {
      // Match still lets the Corp deliberately spend three clicks.
      emptyPurge = a
    } else if (a.secondary) {
      extra.push(a)
    } else {
      // Includes hidden piles, prompted hosted choices and identity abilities.
      primary.push(a)
    }
  }
  return { targets, rootHosts, cards, plays, warnedCards, piles, primary, extra, emptyPurge }
}

export const isCardPick = (a: Action) => a.kind === 'select' || !!a.cardPick

// Group printed modes in their declared order. The stable sort preserves
// multiple offers within a mode and the order of the remaining commands.
export function cardRows<T extends Action>(actions: T[], unavailable: UnavailableAction[]) {
  const rows = [...actions, ...unavailable]
  const order = (a: T | UnavailableAction) => a.abilityOrder ?? Number.MAX_SAFE_INTEGER
  rows.sort((a, b) => order(a) - order(b))
  // Advancing can enable scoring or use the last credit needed to rez.
  // Keep Advance ahead of either button, even when both are disabled.
  const advance = rows.findIndex(a => a.kind === 'advance')
  const finish = rows.findIndex(a => a.kind === 'rez' || a.kind === 'score')
  if (finish >= 0 && advance > finish) rows.splice(finish, 0, ...rows.splice(advance, 1))
  return rows
}

// Classify the buttons the player actually sees. Several install sites on
// the board aren't several abilities, and a priority pass isn't an answer.
export type CardMenu = 'priority' | 'actions' | 'effects'
export function cardMenu(v: View, shown: Action[], chosen?: Face): CardMenu | undefined {
  if (chosen) {
    if (!shown.length && !v.unavailable?.[chosen.uid]?.length) return
    if (shown.some(a => a.earlyAnswer && isCardPick(a)) && shown.some(a => !a.earlyAnswer)) return 'priority'
    if (shown.every(a => a.card === chosen.uid && !a.breakQuote && !a.gripBreak &&
        a.dynamic !== 'auto-pump-and-break' && !a.trigger && !a.access && !isCardPick(a))) return 'actions'
    return
  }
  if (shown.length < 2) return
  const early = earlyChoicePass(v)
  if ((!early && v.phase !== 'choice') || v.traceBid || v.psiBid || v.incomingDamage || v.funding ||
      v.pickGroup || v.pickProgress || v.reaction?.ordering || (v.effectChoices && v.effectChoices.limit !== 1)) return
  const answers = early ? shown.filter(a => a.earlyAnswer) : shown
  if (answers.length >= 2 && answers.every(a => a.kind === 'choice' && !a.cardPick && !a.trigger &&
      a.subIndex == null && !a.access && a.answer == null && (!a.pickPurpose || a.pickPurpose === 'mode')) &&
      !answers.every(a => typeof a.mode === 'number')) return 'effects'
}

export function discardPrompt(v: View, actions: Action[]) {
  const choices = actions.filter(a => a.discardCount)
  if (!choices.length) return
  const end = choices[0].kind === 'end-turn'
  // Leave playable hand abilities on the normal board until the window closes.
  if (end && actions.some(a => a.card && v[v.side].hand.some(f => f.uid === a.card))) return
  return { end, choices, count: choices[0].discardCount! }
}

// Dedicated controls take the place of ordinary decision buttons. Inspecting
// a card keeps its individual abilities available even during an encounter.
export function panelActions(v: View, available: Action[], context: {
  chosen?: Face
  guided?: boolean
  automaticPicks?: boolean
  breakOffers: number
  fullBreaks?: boolean
  picked?: number
  advice?: Action
}) {
  const { chosen, guided } = context
  const trace = !chosen && !guided && v.traceBid
  const encountered = v.run?.ice && ['encounter-ice', 'approach-ice'].includes(v.run.phase)
    ? runIce(v)
    : undefined
  const manual = !guided && !chosen && encountered?.subs
    ? available.filter(a => a.subIndex !== undefined && encountered.subs![a.subIndex] ||
      a.paidSub?.ice === encountered.uid && a.paidSub.eligible.length)
    : []
  const picker = encountered?.subs?.length && (manual.length || context.breakOffers)
    ? encountered : undefined
  const selecting = !!picker && !!context.picked
  // Keep the disabled fire button in place when switching from a full
  // break to selected rows. Removing it moves the entire phone panel.
  const list = selecting && !context.fullBreaks ? [] : available.filter(a =>
    !(v.programInstall && !guided && a.mode === 'decline') &&
    !(trace && isTraceSpend(a)) &&
    !(picker && !chosen && a.breakQuote && a.breakQuote.eligible.length > 1 &&
      a.kind === 'runner-ability' && a.key !== context.advice?.key) &&
    !manual.includes(a) && !(context.automaticPicks && !chosen && isCardPick(a)),
  )
  // Keep the safe exit in the same slot when a paid steal follows
  // a trashable card. This doesn't change the recorded option order.
  if (v.phase === 'access') list.sort((a, b) => Number(b.access === 'leave') - Number(a.access === 'leave'))
  return { encountered, trace, manual, picker, selecting, list }
}

export function canKeepAll(a: Action) {
  const plan = a.serverInstall
  return !!plan && !plan.minimum && !plan.required?.length
}

// Only Rust can certify that installed sources are interchangeable.
// A group affects presentation alone. The original offers keep their keys.
export function sourceGroups(interchangeable: View['interchangeable']) {
  if (!interchangeable?.length) return
  const first = new Map(interchangeable.flatMap(group => group.map(uid => [uid, group[0]] as const)))
  return (a: Action) => {
    const source = a.trigger ? a.card : a.accessUid ?? (a.kind === 'select' ? a.card : undefined)
    return source && first.get(source)
  }
}

// Only an explicit card selection can open the chooser. An ordinary turn
// with playable cards in Archives or the heap must stay on the board.
export function cardChoices(v: View, actions: Action[]) {
  if (v.phase !== 'choice' || !actions.some(isCardPick)) return
  const locations = cardLocations(v)
  const items: { a: Action; face: Face; zone: string; onBoard: boolean; copies: Action[] }[] = []
  const groups = new Map<string, typeof items[number]>()
  const sources = sourceGroups(v.interchangeable)
  for (const a of actions) {
    if (!isCardPick(a)) continue
    const spot = a.card ? locations.get(a.card) : undefined
    // Searches can expose eligible cards without revealing deck order.
    // Never look up a hidden choice by its label or by the order of a pile.
    const face: Face = spot?.face ?? { uid: a.card || a.key, id: a.id }
    const item = { a, face, zone: spot?.zone || '', onBoard: !!spot?.onBoard, copies: [a] }
    // A Heist objective can follow one Corp copy even after it moves.
    // Group only matching offers, including visibility, price and destination.
    const objective = v.heist && a.id && (a.id === v.heist.systemTarget?.id ||
      (v.heist.project && cards[a.id]?.type === 'agenda'))
    // An access or trigger can refer to a card other than its own source.
    let id = item.onBoard && !a.trigger && !a.accessUid ? sources?.(a) : undefined
    if (a.pickByTitle && a.id && !item.onBoard && !objective) {
      const { card, key, ...offer } = a
      id = JSON.stringify([item.zone, face.facedown, offer])
    }
    if (id) {
      const first = groups.get(id)
      if (first) {
        first.copies.push(a)
        continue
      }
      groups.set(id, item)
    }
    items.push(item)
  }
  if (items.every(item => item.a.pickPurpose === 'access') && items.some(item => v.corp.discard.includes(item.face))) {
    // Sort only the Runner's visible choices. Never rank a hidden root
    // card by its identity. Printed agendas and root cards come first.
    const rank = ({ a, onBoard }: typeof items[number]) =>
      a.id && cards[a.id]?.type === 'agenda' ? 0 : onBoard ? 1 : 2
    items.sort((a, b) => rank(a) - rank(b))
  }
  if (items.every(item => item.a.deckPosition !== undefined))
    items.sort((a, b) => a.a.deckPosition! - b.a.deckPosition!)
  const hand = items.every(item => v[v.side].hand.includes(item.face))
  // The target chooser answers one question. Paid plays stay on the
  // board, which must remain accessible even for faceup hosted targets.
  const early = items.some(item => item.a.earlyAnswer)
  const alternatives = actions.filter(a => !isCardPick(a) && (!early || a.earlyAnswer))
  const offBoard = items.some(item => !item.onBoard)
  // Required hand choices open on the tiles. View board can still
  // edit and commit a hand draft without reopening the sheet each tap.
  const automatic = !early && (!!v.programInstall || offBoard || (hand && !alternatives.length))
  const access = items.some(({ a }) => a.pickPurpose === 'access')
  const visible = (!offBoard || early) && !access && !v.pickGroup && !v.programInstall && !v.pickSteps && !v.pickProgress &&
    items.every(item => !!item.face.id)
  // An automatic picker always reopens from the prompt, even with one
  // card left. Its opener must never turn into a one-tap payment.
  const offer = !visible ? undefined : automatic || items.length > 1 ? 'picker' : 'card'
  const prompt = v.naming === 'agenda' ? msg('Name an agenda')
    : hand && items.every(({ a }) => a.pickPurpose === 'install') &&
    v.focus?.id === 'sebastiao_souza_pessoa_activist_organizer'
    ? msg('Install a Connection for 2₡ less?') : undefined
  return { items, hand, alternatives, offBoard, automatic, offer, prompt }
}

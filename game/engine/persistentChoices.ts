import { cards } from '../catalog.ts'
import { cardName, english, msg, type Message } from './messages.ts'
import { subtypeName } from './gameplayMessages.ts'
import type { CardAction, PersistentChoice } from '../types.ts'
import { registry, type Game, type Piece, type Run } from './api.ts'
import { copiedAgenda, def } from './pieces.ts'
import { publicCard, type Viewer } from './projection.ts'
import { namedReason } from './requirements.ts'

type Declaration = { effect: Message } & (
  | { card: Piece; value?: Message; leavesAtRunEnd?: true }
  | { server: string; value?: Message }
  | { value: Message }
)
export type ChoiceTarget = Declaration & { secret?: boolean }
type DeclarationRule =
  | { rule: 'scoreLock' | 'scoreRezLock' | 'breakLock' | 'noEnd' | 'trashOnRunEnd' }
  | { rule: 'weaken' | 'strengthen'; amount?: number }
  | { rule: 'iceType'; subtype: string }
  | { rule: 'mute'; turn: number }
type OtherRule =
  | { rule: 'protectCopies' | 'freeSteal'; print: string }
  | { rule: 'mainAccess' | 'bioroidLock' }
type TimedChoice = (DeclarationRule & { card: Piece }) | OtherRule | { rule: 'scoreLock' }
type SavedChoice = (DeclarationRule | OtherRule) & {
  source: string; id: string; card?: string
}
type Linked = { action?: CardAction; choice: SavedChoice; installation?: Piece['marks'] }
export type TurnChoice = Linked & { through: number; applies?: 'nextMainAccess'; mutes?: true }
export type RunChoice = Linked & {
  applies?: { freeSteal: string } | { encounter: Run['boosts']; noEtr?: true }
}

// Nested encounters replace the active boosts object and restore it on
// return. Keep that identity so the declaration follows its own encounter.
function activeDuring(run: Run, applies: RunChoice['applies']) {
  if (!applies) return run.phase !== 'run-end'
  if ('freeSteal' in applies) return run.phase !== 'run-end' && run.freeStealTitles?.has(applies.freeSteal)
  return run.boosts === applies.encounter && (!applies.noEtr || !!run.flags.noEtr)
}

// Capture a public source at resolution. An effect can outlive its source,
// but a card target must still be the very same installation. Never copy
// the print or a private hand/deck handle from the target.
function describe(p: Piece, target: Declaration): PersistentChoice | undefined {
  if (!publicCard(p) || ('card' in target && target.card.zone !== 'installed')) return
  return {
    source: p.uid, id: p.id, effect: english(target.effect), effectMessage: target.effect,
    ...('card' in target && { card: target.card.uid }),
    ...('card' in target && target.leavesAtRunEnd && { leavesAtRunEnd: true as const }),
    ...('server' in target && { server: target.server }),
    ...(target.value && { value: english(target.value), valueMessage: target.value }),
  }
}

function description(choice: SavedChoice): [Message, Message?] | undefined {
  switch (choice.rule) {
    case 'scoreLock': return [choice.card ? msg('The Corp can’t score this card this turn.') : msg('The Corp can’t score agendas this turn.')]
    case 'scoreRezLock': return [msg('The Corp can’t score or rez this card this turn.')]
    case 'breakLock': return [msg('This card can’t break subroutines this run.')]
    case 'noEnd': return [msg('This ice’s subroutines can’t end the run this encounter.')]
    case 'weaken':
    case 'strengthen': {
      const reminder = registry[choice.id]?.strengthReminder
      return reminder && [reminder]
    }
    case 'trashOnRunEnd': return [msg('Trash this program when the run ends.')]
    case 'iceType': return [msg('This ice gains {0} for this encounter.', subtypeName(choice.subtype)), subtypeName(choice.subtype)]
    case 'mute': return [msg('This resource has no abilities through the end of Corp turn {0}.', choice.turn)]
    case 'mainAccess': return [msg('Access 2 extra cards on the next breach of either server this turn.'), msg('HQ or R&D')]
    case 'bioroidLock': {
      const lock = registry[choice.id]?.iceAbilityLock
      return lock && [lock.effect, lock.label]
    }
    case 'protectCopies': return [msg('Copies of this card can’t be stolen or trashed this run.'), cardName(cards[choice.print])]
    case 'freeSteal': return [msg('Steal the next copy accessed this run, ignoring all costs.'), cardName(cards[choice.print])]
  }
}

function describeChoice(choice: SavedChoice): PersistentChoice | undefined {
  const reminder = description(choice)
  if (!reminder) return
  const [effect, value] = reminder
  return {
    source: choice.source, id: choice.id, effect: english(effect), effectMessage: effect,
    ...(choice.card && { card: choice.card }),
    ...(choice.rule === 'trashOnRunEnd' && { leavesAtRunEnd: true as const }),
    ...(value && { value: english(value), valueMessage: value }),
  }
}

function link(g: Game, p: Piece, target: TimedChoice): Linked | undefined {
  if (!publicCard(p)) return
  const source = { source: p.uid, id: p.id }
  const action = g.effectSource === p ? g.effectAction : undefined
  if (!('card' in target)) return { action, choice: { ...source, ...target } }
  const { card, ...effect } = target
  if (card.zone !== 'installed') return
  return { action, choice: { ...source, ...effect, card: card.uid }, installation: card.marks }
}

export function runChoice(g: Game, p: Piece, target: TimedChoice, applies?: RunChoice['applies']) {
  const held = link(g, p, target)
  if (g.run && held) (g.run.declarations ??= []).push({ ...held, applies })
}

export function turnChoice(g: Game, p: Piece, target: TimedChoice, through = g.serial, applies?: TurnChoice['applies']) {
  const held = link(g, p, target)
  if (held) (g.turnChoices ??= []).push({ ...held, through, applies, mutes: target.rule === 'mute' || undefined })
}

function declarations(g: Game) {
  const active: Linked[] = []
  if (g.turnChoices) for (const held of g.turnChoices)
    if (held.through >= g.serial && (!held.applies || g.flags[held.applies])) active.push(held)
  if (g.run?.declarations) for (const held of g.run.declarations)
    if (activeDuring(g.run, held.applies)) active.push(held)
  return active
}

const targets = ({ choice, installation }: Linked, target?: Piece) =>
  choice.card === target?.uid && installation === target?.marks

function applicable(g: Game, rule: SavedChoice['rule'], target?: Piece) {
  return declarations(g).filter(held => held.choice.rule === rule && targets(held, target))
}

// Keep public source handles only for the matching installation and
// lifetime, including declarations from an enclosing encounter.
export function activeDeclarations(g: Game, target: Piece) {
  return declarations(g).filter(held => targets(held, target))
}

// Lasting effects retain the public print at resolution even if the
// source moves to a hidden zone. Use the log's identity and face rules
// when combining these prints with current modifiers.
const prints = (held: Linked[], self?: Piece) =>
  held.filter(h => h.choice.source !== self?.uid).map(h => cards[h.choice.id])

export function declarationPrints(g: Game, rule: SavedChoice['rule'], target: Piece, self?: Piece) {
  if (g.turnChoices || g.run?.declarations) return prints(applicable(g, rule, target), self)
}

function reminder(g: Game, held: Linked[], self?: Piece) {
  const reason = held.length && description(held[0].choice)?.[0]
  if (reason) return namedReason(reason, g.attribution(self, [], prints(held, self)))
}

export function declarationReason(g: Game, rule: SavedChoice['rule'], target?: Piece, self?: Piece) {
  return reminder(g, applicable(g, rule, target), self)
}

export function iceAbilityLock(g: Game, ice: Piece) {
  if (g.blockedIceSubtypes) for (const type of g.blockedIceSubtypes) {
    if (!g.subtype(ice, type)) continue
    const locks = applicable(g, 'bioroidLock').filter(h => registry[h.choice.id]?.iceAbilityLock?.subtype === type)
    return reminder(g, locks, ice) ?? msg('Breaking is prevented.')
  }
}

export function choiceView(g: Game, viewer: Viewer, active: readonly Piece[]) {
  const result: PersistentChoice[] = []
  for (const p of active) {
    // def(p) describes the copied abilities. Keep their public printing
    // separate from any further target those abilities may declare.
    const copy = copiedAgenda(p)
    if (copy) {
      const choice = describe(p, { value: cardName(cards[copy]), effect: msg('Copy agenda text') })
      if (choice) result.push(choice)
    }
    const target = def(p).choice?.(g, p)
    if (!target || (target.secret && viewer !== p.owner && viewer !== 'omni')) continue
    const choice = describe(p, target)
    if (choice) result.push(choice)
  }
  for (const held of declarations(g)) {
    const choice = describeChoice(held.choice)
    if (!choice) continue
    if (held.choice.card) {
      const matches = (p: Piece) => targets(held, p)
      if (!g.rig.some(matches) && !g.servers.some(s => s.ice.some(matches) || s.root.some(matches))) continue
    }
    result.push(choice)
  }
  return result.length ? result : undefined
}

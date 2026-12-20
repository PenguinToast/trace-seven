import { spentAgenda } from '../shared/counters.ts'
import { canAdvance, canDerez, setDerezzed } from '../../pieces.ts'
import { ask } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { english, msg, type Message } from '../../messages.ts'
import type { ActionTerms } from '../../actionTerms.ts'
import { activated, needCounter, type Requirement } from '../../activated.ts'
import { orderAs } from '../../api.ts'
import { abilityDisplay } from './abilityDisplay.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import type { EventRef } from '../../transcript.ts'
import { turnChoice } from '../../persistentChoices.ts'
import { turnLimit, usedThisTurn } from '../../turnLimits.ts'

// Agenda and operation income can open a nested window (e.g. Zwicky).
export function agendaGainOrder(g: Game) {
  return g.observes('agendaOpCredit') ? undefined : 'fixed'
}

export const gain = (n: number): Effect =>
  orderAs(agendaGainOrder, function* (g, p) {
    yield* g.gainFrom(p, n)
  })

// Quote the scoring reward without marking it as a batchable payout.
export const scoreCredits = (n: number, reward = gain) =>
  ({ score: reward(n), orderText: { score: msg('Gain {0}₡.', n) } })

export const count = (n: number): Effect =>
  orderAs('fixed', function* (g, p) {
    g.loadCounters(p, 'agenda', n - (p.counters.agenda ?? 0), 'score')
  })

export { forfeit } from '../../agenda.ts'

export const all = (g: Game) => [...g.installed('corp'), ...g.rig]

export function preventScore(g: Game, source: Piece, card: Piece) {
  card.marks.noScore = g.serial
  // A hidden root card gets the same reminder whether or not it's an
  // agenda. Omitting it for facedown assets would identify the agendas.
  if (card.owner === 'corp' && card.card.type !== 'ice' && (!card.rezzed && !card.faceup || card.card.type === 'agenda'))
    turnChoice(g, source, { card, rule: 'scoreLock' })
}

export const advance = (n: number, restrict = false) =>
  function* (g: Game, p: Piece): Flow {
    return yield* sharedAdvanceResolveTarget({ g, p, n, restrict })
  }

export { once } from '../../turnLimits.ts'

// Show the last spend through the turn, then retire the empty agenda's cue.
export const agendaLimit = (label: string) =>
  turnLimit(label, undefined, (g, p) => p.counters.agenda > 0 || usedThisTurn(g, p))

export const isCorp = (g: Game, p: Piece) => g.corp.scored.includes(p)

const agendaCost = 1
const counter = L.counter(agendaCost, 'agenda')
// Hide counter spends with no targets in smart timing. A player holding
// priority can still pay the cost (CR 9.5.2f), including for counter income.
export const agendaTarget = (hasTarget: (g: Game) => boolean, missing: Message): Requirement =>
  g => hasTarget(g) || (!g.legacyChoices && g.manualTiming('corp')) ? undefined : missing

export function paid(
  terms: ActionTerms, badge: Message, fn: (g: Game, p: Piece, payment: EventRef) => Flow, need?: Requirement, click = false,
): NonNullable<Definition['abilities']> {
  const display = abilityDisplay(terms, Number(click), counter)
  return activated({
    ...display.action, side: 'corp',
    need: (g, p, side, phase) => needCounter(p, 'agenda', agendaCost) ?? need?.(g, p, side, phase),
  }, (g, p) => [
    {
      kind: 'ability',
      ...display.offer(g, p),
      pickVerb: english(badge), pickVerbMessage: badge,
      exec: function* () {
        p.counters.agenda -= agendaCost
        p.marks.used = g.serial
        if (click) g.changeClicks('corp', -1, p, 'included')
        const spend = { kind: 'counter', uid: p.uid, counter: 'agenda', amount: -agendaCost } as const
        const payment = g.logBoard(click ? [spend, { kind: 'clicks', side: 'corp', amount: -1 }] : spend, L.corp(click ? L.text('Corp spends {clicks} and {counter}', { clicks: L.clicks(1), counter })
          : L.text('Corp spends {counter}', { counter }), L.card(p)))
        spentAgenda(g, agendaCost)
        yield* fn(g, p, payment)
      },
    },
  ])
}

export const both = (effect: Effect): Definition => ({ score: effect, steal: effect })

export const installRez = (g: Game, list: Piece[]) => list.filter((t) => g.canInstall(t, Infinity))

export function* free(g: Game, t: Piece) {
  return yield* g.installAndRez(t, Infinity, 'agenda')
}

// Simultaneous derezzes all happen before their first reaction window.
export function markDerezzed(g: Game, target: Piece, source?: Piece, actor = (source ?? g.effectSource)?.owner) {
  if (!canDerez(target)) return
  setDerezzed(g, target, actor)
  const card = L.card(target)
  const via = g.attribution(target, source)
  g.logBoard({ kind: 'derez', uid: target.uid }, actor === 'runner'
    ? L.runner(L.text('{card} derezzed', { card }), ...via)
    : L.corp(L.text('Corp derezzes {card}', { card }), ...via), source)
}

export function* derez(g: Game, target: Piece, source?: Piece, actor = (source ?? g.effectSource)?.owner) {
  if (target.rezzed && !canDerez(target)) return
  markDerezzed(g, target, source, actor)
  yield* g.emit('derez', target)
}

export const iceAt = (g: Game, id?: string) => g.servers.find((s) => s.id === id)?.ice || []

const sharedAdvanceResolveTarget = ask({ choose: 'advance-installed-card' },
  ({ g, p, n, restrict }: { g: Game; p: Piece; n: number; restrict: boolean }) => {
    const pool = restrict ? all(g).filter(canAdvance) : all(g)
    return g.pick('corp', msg('Place {0} advancement counters', n), pool, false, p, { purpose: 'advance' })
  },
  function* ({ g, p, n }, q): Flow {
    if (q) g.placeAdvancement(q, n, p)
  })

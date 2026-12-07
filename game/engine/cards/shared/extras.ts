import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { english, labeled, msg, type Message } from '../../messages.ts'
import { orderAs, registry } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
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

export const count = (n: number): Effect =>
  orderAs('fixed', function* (g, p) {
    p.counters.agenda = n
  })

export function* forfeit(g: Game, p: Piece) {
  g.move(p, 'other')
  p.marks.removed = 1
  g.report({ kind: 'forfeit', side: 'corp', id: p.id, uid: p.uid }, L.line('corp', 'score', L.text('Corp forfeits {card}', { card: L.card(p.card.title) })))
  yield* g.emit('forfeit', p)
}

export const all = (g: Game) => [...g.installed('corp'), ...g.rig]

export function preventScore(g: Game, source: Piece, card: Piece) {
  card.marks.noScore = g.serial
  // A hidden root card gets the same reminder whether or not it's an
  // agenda. Omitting it for facedown assets would identify the agendas.
  if (card.owner === 'corp' && card.card.type !== 'ice' && (!card.rezzed && !card.faceup || card.card.type === 'agenda'))
    turnChoice(g, source, { card, effect: msg('The Corp can’t score this card this turn.') })
}

export const advance = (n: number, restrict = false): Effect =>
  function* (g, p) {
    const pool = restrict
      ? all(g).filter((t) => t.card.type === 'agenda' || registry[t.id].advanceable)
      : all(g)
    return yield* follow(g.pick('corp', msg('Place {0} advancement counters', n), pool, false, p, { purpose: 'advance' }), sharedAdvanceResolveAfterPick, { g, p, n })
  }

export { once } from '../../turnLimits.ts'

// Show the last spend through the turn, then retire the empty agenda's cue.
export const agendaLimit = (label: string) =>
  turnLimit(label, usedThisTurn, (g, p) => p.counters.agenda > 0 || usedThisTurn(g, p))

export const isCorp = (g: Game, p: Piece) => g.corp.scored.includes(p)

export const paid =
  (
    label: string,
    badge: Message,
    fn: Effect,
    when: (g: Game, p: Piece) => boolean = () => true,
    click = false,
  ): Definition['abilities'] =>
  (g, p, side, phase) =>
    side === 'corp' &&
    (!click || (phase === 'action' && g.corp.clicks > 0)) &&
    p.counters.agenda > 0 &&
    when(g, p)
      ? [
          {
            kind: 'ability',
            ...labeled(msg(label)),
            pickVerb: english(badge), pickVerbMessage: badge,
            exec: function* () {
              p.counters.agenda--
              p.marks.used = g.serial
              if (click) g.changeClicks('corp', -1, p, 'included')
              const counter = L.counter(1, 'agenda')
              g.log(L.corp(click ? L.text('Corp spends {clicks} and {counter}', { clicks: L.clicks(1), counter })
                : L.text('Corp spends {counter}', { counter }), L.card(p.card.title)))
              yield* fn(g, p)
            },
          },
        ]
      : []

export const both = (effect: Effect): Definition => ({ score: effect, steal: effect })

export const installRez = (g: Game, list: Piece[]) => list.filter((t) => g.canInstall(t, Infinity))

export function* free(g: Game, t: Piece) {
  return yield* follow(g.install(t, undefined, Infinity), sharedFreeResolveAfterInstall, { g, t })
}

export function* derez(g: Game, t: Piece) {
  t.rezzed = false
  g.log(L.corp(L.text('Corp derezzes {card}', { card: L.card(t.card.title) })))
  yield* g.emit('derez', t)
}

export const iceAt = (g: Game, id?: string) => g.servers.find((s) => s.id === id)?.ice || []

const sharedAdvanceResolveAfterPick = after('shared-advance', 'resolve-after-pick',
  function* ({ g, p, n }: { g: Game; p: Piece; n: number }, q: Piece | undefined): Flow {
    if (q) {
      g.placeAdvancement(q, n, p)
      const counter = L.counter(n, 'advancement')
      const visible = q.rezzed || q.faceup
      const effect = visible ? L.text('Corp places {counter} on {card}', { counter, card: L.card(q.card.title) })
        : L.text('Corp places {counter} on a facedown card', { counter })
      g.log({ ...L.corp(effect), raw: 'Corp places ' + n + ' advancement on ' + (visible ? q.card.title : 'a facedown card') })
    }
  })

const sharedFreeResolveAfterInstall = after('shared-free', 'resolve-after-install',
  function* ({ g, t }: { g: Game; t: Piece }): Flow {
    return yield* follow(g.rez(t, Infinity), sharedFreeResolveAfterRez, { g, t })
  })

const sharedFreeResolveAfterRez = after('shared-free', 'resolve-after-rez',
  function* ({ g, t }: { g: Game; t: Piece }): Flow {
    if (t.zone === 'installed' && !t.rezzed) {
      g.log(L.event(L.msg('Cannot rez')))
      g.revealCards('corp', [t])
    }
  })

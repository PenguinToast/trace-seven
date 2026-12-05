import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { orderAs, registry } from '../../api.ts'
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
  g.report({ kind: 'forfeit', side: 'corp', id: p.id, uid: p.uid }, 'Corp forfeits ' + p.card.title)
  yield* g.emit('forfeit', p)
}

export const all = (g: Game) => [...g.installed('corp'), ...g.rig]

export function preventScore(g: Game, source: Piece, card: Piece) {
  card.marks.noScore = g.serial
  // A hidden root card gets the same reminder whether or not it's an
  // agenda. Omitting it for facedown assets would identify the agendas.
  if (card.owner === 'corp' && card.card.type !== 'ice' && (!card.rezzed && !card.faceup || card.card.type === 'agenda'))
    turnChoice(g, source, { card, effect: 'The Corp can’t score this card this turn.' })
}

export const advance = (n: number, restrict = false): Effect =>
  function* (g, p) {
    const pool = restrict
      ? all(g).filter((t) => t.card.type === 'agenda' || registry[t.id].advanceable)
      : all(g)
    const q = yield* g.pick('corp', 'Place ' + n + ' advancement counters', pool, false, p, { purpose: 'advance' })
    if (q) {
      g.placeAdvancement(q, n, p)
      g.log(
        'Corp places ' + n + ' advancement on ' + (q.rezzed || q.faceup ? q.card.title : 'a facedown card'),
      )
    }
  }

export { once } from '../../turnLimits.ts'

// Show the last spend through the turn, then retire the empty agenda's cue.
export const agendaLimit = (label: string) =>
  turnLimit(label, usedThisTurn, (g, p) => p.counters.agenda > 0 || usedThisTurn(g, p))

export const isCorp = (g: Game, p: Piece) => g.corp.scored.includes(p)

export const paid =
  (
    label: string,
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
            label,
            exec: function* () {
              p.counters.agenda--
              p.marks.used = g.serial
              if (click) g.changeClicks('corp', -1, p, 'included')
              g.log('Corp spends ' + (click ? '1 click and ' : '') + '1 agenda counter · ' + p.card.title)
              yield* fn(g, p)
            },
          },
        ]
      : []

export const both = (effect: Effect): Definition => ({ score: effect, steal: effect })

export const installRez = (g: Game, list: Piece[]) => list.filter((t) => g.canInstall(t, Infinity))

export function* free(g: Game, t: Piece) {
  yield* g.install(t, undefined, Infinity)
  yield* g.rez(t, Infinity)
  if (t.zone === 'installed' && !t.rezzed) {
    g.log('Cannot rez')
    g.revealCards('corp', [t])
  }
}

export function* derez(g: Game, t: Piece) {
  t.rezzed = false
  g.log('Corp derezzes ' + t.card.title)
  yield* g.emit('derez', t)
}

export const iceAt = (g: Game, id?: string) => g.servers.find((s) => s.id === id)?.ice || []

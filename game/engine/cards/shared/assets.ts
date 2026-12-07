import { cardName, creditMessage, english, labeled, msg, type Message } from '../../messages.ts'
import { orderAs, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'

export const C = 'corp'

export const R = 'runner'

export const own = (g: Game) => g.active === C

export const atStart = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

export const ice = (g: Game) => g.servers.flatMap((t) => t.ice)

export const plus = (p: Piece, key = 'power', n = 1) => (p.counters[key] = (p.counters[key] || 0) + n)

export const adv = (p: Piece) => p.counters.advancement || 0

export const gain = (n: number): Effect =>
  orderAs({ income: n }, function* (g, p) {
    g.gain(C, n)
  })

export const power: Effect = orderAs('fixed', function* (g, p) {
  plus(p)
})

export { once } from '../../turnLimits.ts'

// Ordinals refer to the whole turn, including events while this card was inactive.
export const firstAgenda = (g: Game) => (g.flags.steal || 0) + (g.flags.score || 0) === 1

export const firstInstalledCorpTrash = (g: Game, _p: Piece, t?: Piece) =>
  !!t?.marks.runnerTrash && !!t.marks.fromInstalled && t.marks.trashBatch === g.flags.firstInstalledCorpTrash

export const mayDraw: Effect = function* (g, p) {
  if (yield* g.yes(C, msg('Draw a card?'), p, 'draw')) yield* g.draw(C, 1)
}

export const runnerTrash = (fx: Effect): Effect =>
  orderAs((_g, p) => p.marks.runnerTrash && p.marks.wasRezzed ? undefined : 'inert', function* (g, p) {
    if (p.marks.runnerTrash && p.marks.wasRezzed) yield* fx(g, p)
  })

export const ability =
  (
    label: string,
    badge: Message,
    n: number,
    fx: Effect,
    test: (g: Game, p: Piece) => boolean = () => true,
  ): NonNullable<Definition['abilities']> =>
  (g, p, s, phase) =>
    s === C && (!n || (phase === 'action' && g.corp.clicks >= n)) && test(g, p)
      ? [
          {
            kind: 'ability',
            ...labeled(msg(label)),
            pickVerb: english(badge), pickVerbMessage: badge,
            exec: function* () {
              g.spendClicks('corp', n, p)
              p.marks.used = g.serial
              yield* fx(g, p)
            },
          },
        ]
      : []

export function* install(
  g: Game,
  p: Piece,
  discount = 0,
  archives = false,
  optional = true,
): Flow<Piece | undefined> {
  const cs = [...g.corp.hand, ...(archives ? g.corp.discard : [])].filter((t) => g.canInstall(t, discount))
  const t = yield* g.pick(C, msg('Choose a card to install'), cs, optional, p, { installDiscount: discount })
  if (t) yield* g.install(t, undefined, discount)
  return t
}

export const paidTrap = (cost: number, fx: Effect): Effect =>
  function* (g, p) {
    if (
      g.money(C) >= cost &&
      (yield* g.yes(C, msg('Pay {0} to trigger {1}?', creditMessage(cost), cardName(p.card.title)), p))
    ) {
      yield* g.fund(C, cost)
      yield* fx(g, p)
    }
  }

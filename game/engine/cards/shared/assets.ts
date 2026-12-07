import type { CardContext } from '../../api.ts'
import { ask, after, follow, resolved } from '../../effects.ts'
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
  return yield* sharedMayDrawResolveConfirm({ g, p })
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
  return yield* sharedInstallResolveTarget({ g, p, archives, optional, discount })
}

export const paidTrap = (id: string, cost: number, consequence: Effect): Effect => {
  type Trap = CardContext
  const paid = after(id, 'trap-paid', ({ g, p }: Trap) => consequence(g, p))
  const payment = after(id, 'trap-payment', function* (data: Trap, pay: boolean): Flow {
    if (pay) return yield* follow(data.g.fund(C, cost), paid, data)
  })
  const confirm = ask(id, 'trigger-trap', ({ g, p }: Trap) =>
    g.yes(C, msg('Pay {0} to trigger {1}?', creditMessage(cost), cardName(p.card.title)), p), payment)
  return function* (g, p) {
    if (g.money(C) >= cost) return yield* confirm({ g, p })
  }
}

const sharedMayDrawResolveConfirm = ask('shared-mayDraw', 'resolve-confirm',
  ({ g, p }: CardContext) => g.yes(C, msg('Draw a card?'), p, 'draw'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.draw(C, 1)
  })

const sharedInstallResolveTarget = ask('shared-install', 'resolve-target',
  ({ g, p, archives, optional, discount }: { g: Game; p: Piece; archives: boolean; optional: boolean; discount: number }) => {
    const cards = [...g.corp.hand, ...(archives ? g.corp.discard : [])].filter(t => g.canInstall(t, discount))
    return g.pick(C, msg('Choose a card to install'), cards, optional, p, { installDiscount: discount })
  },
  function* ({ g, discount }, t): Flow<Piece | undefined> {
    return yield* follow(t ? g.install(t, undefined, discount) : resolved(), sharedInstallResolveAfterInstall, { t })
  })

const sharedInstallResolveAfterInstall = after('shared-install', 'resolve-after-install',
  function* ({ t }: { t: Piece | undefined }): Flow<Piece | undefined> {
    return t
  })

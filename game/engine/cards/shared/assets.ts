import { publicCondition, publicQuestion } from '../../publicQuestion.ts'
import type { spendCounters } from './abilityRules.ts'
import { combinedCost, type ActionTerms } from '../../actionTerms.ts'
import type { Abilities, CardContext, OfferAbility } from '../../api.ts'
import { warn } from '../../pieces.ts'
import { reply, ask, mechanic } from '../../effects.ts'
import { cardName, creditMessage, english, msg, type Message } from '../../messages.ts'
import { activated, type Requirement } from '../../activated.ts'
import { choiceValue, registry, orderAs, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { addCounters } from './counters.ts'
import { abilityDisplay, previewTerms, publicQuote, type AbilityLabel } from './abilityDisplay.ts'

export const C = 'corp'

export const R = 'runner'

export const own = publicCondition((g: Game) => g.active === C)

export const atStart = (fx: Effect): Definition => ({ when: { turnStart: own }, on: { turnStart: fx } })

export const ice = (g: Game) => g.servers.flatMap((t) => t.ice)

export const plus = (p: Piece, key = 'power', n = 1) => (p.counters[key] = (p.counters[key] || 0) + n)

export const adv = (p: Piece) => p.counters.advancement || 0

// A paid transfer can be used even if nothing will move (CR 9.5.7).
// Keep those offers in the card menu without opening Smart windows.
export function advancementTransfer(offer: Abilities, targets: (g: Game, p: Piece) => Piece[]): Abilities {
  const menu: OfferAbility = (g, p, side, window) => {
    const options = offer(g, p, side, window)
    if (options.length && g.cardPoolVersion >= 7) {
      if (!adv(p)) warn(options[0], msg('No advancement counters'))
      else if (!targets(g, p).length) warn(options[0], msg('No target'))
    }
    return options
  }
  return Object.assign(menu, offer)
}

export const gain = (n: number): Effect =>
  orderAs({ income: n }, function* (g, p) {
    g.gain(C, n)
  })

export const power: Effect = orderAs('fixed', function* (g, p) {
  addCounters(g, p, 'power')
})

export { once } from '../../turnLimits.ts'

// Ordinals refer to the whole turn, including events while this card was inactive.
export const firstAgenda = (g: Game) => (g.flags.steal || 0) + (g.flags.score || 0) === 1

export const firstInstalledCorpTrash = (g: Game, _p: Piece, t?: Piece) =>
  !!t?.marks.runnerTrash && !!t.marks.fromInstalled && t.marks.trashBatch === g.flags.firstInstalledCorpTrash

export const mayDraw = publicQuestion({ choose: 'draw' }, {
  order: 'optionalCorpDraw',
  offer: ({ g, p }) => g.yes(C, msg('Draw a card?'), p, 'draw'),
  resolve: function* ({ g }, answer): Flow {
    if (answer) yield* g.draw(C, 1)
  },
})

export const runnerTrash = (fx: Effect): Effect =>
  orderAs((_g, p) => p.marks.runnerTrash && p.marks.wasRezzed ? undefined : 'inert', function* (g, p) {
    if (p.marks.runnerTrash && p.marks.wasRezzed) yield* fx(g, p)
  })

export function ability(
  label: AbilityLabel, badge: Message, n: number, fx: Effect, need?: Requirement,
  choice?: (g: Game, p: Piece) => string | undefined,
): NonNullable<Definition['abilities']> {
  const display = abilityDisplay(label, n)
  return activated({ ...display.action, side: C, need }, (g, p) => [
    {
      kind: 'ability',
      ...display.offer(g, p),
      ...(choice && { [choiceValue]: choice(g, p) }),
      pickVerb: english(badge), pickVerbMessage: badge,
      exec: function* () {
        g.spendClicks('corp', n, p)
        p.marks.used = g.serial
        yield* fx(g, p)
      },
    },
  ])
}

// Counter payments finish synchronously. An effect that can suspend is
// always last, so its registered continuation owns the rest of the action.
export function counterAbility(
  payment: ReturnType<typeof spendCounters>,
  effect: { terms: ActionTerms; detail?: (g: Game) => Message; apply: Effect },
  badge: Message, clicks = 0, need?: Requirement,
) {
  const cost = effect.terms.cost ? combinedCost(effect.terms.cost, payment.cost)
    : clicks ? payment.cost : msg('Spend {0}', payment.cost)
  const terms = { ...effect.terms, cost }
  const { detail } = effect
  const label = detail ? previewTerms(terms, g => ({ ...terms, detail: detail(g) })) : terms
  return ability(label, badge, clicks, function* (g, p) {
    payment.pay(g, p)
    return yield* effect.apply(g, p)
  }, (g, p, side, phase) => payment.need(p) ?? need?.(g, p, side, phase))
}

export function* install(
  g: Game,
  p: Piece,
  discount = 0,
  archives = false,
  optional = true,
): Flow {
  return yield* sharedInstallResolveTarget({ g, p, archives, optional, discount })
}

type Trap = CardContext & { print: string }
const ambush = mechanic('ambush', ({ g, p, print }: Trap) => registry[print].ambush!(g, p), child => child.paying)

export const paidTrap = (print: Trap['print'], cost: number): Effect => {
  const payment = reply(function* (data: CardContext, pay: boolean): Flow {
    if (pay) return yield* ambush.resolve({ ...data, print }, data.g.fund(C, cost))
  })
  const confirm = ask({ card: print, choose: 'spring-trap' }, ({ g, p }: CardContext) =>
    g.yes(C, msg('Pay {0} to trigger {1}?', creditMessage(cost), cardName(p)), p, 'optional'), payment)
  return function* (g, p) {
    if (g.money(C) >= cost) return yield* confirm({ g, p })
  }
}

// Both effects are imminent at the first prevention window. The printed
// rule still owns the continuation while the tag is being resolved.
export function tagAndNetDamage(tags: number, net: number) {
  return {
    *tag(g: Game, source?: Piece): Flow {
      if (!g.legacyChoices) g.flags.pendingNetDamage = net
      return yield* g.tag(tags, false, source)
    },
    *afterTag({ g, p }: CardContext): Flow {
      // Older decisions can be missing the amount. Zero records prevention.
      const damage = g.flags.pendingNetDamage ?? net
      delete g.flags.pendingNetDamage
      if (damage) return yield* g.damage(damage, 'net', p)
      g.flags['attempt:net'] = (g.flags['attempt:net'] || 0) + 1
    },
  }
}

const sharedInstallResolveTarget = ask({ choose: 'install' },
  ({ g, p, archives, optional, discount }: { g: Game; p: Piece; archives: boolean; optional: boolean; discount: number }) => {
    const cards = [...g.corp.hand, ...(archives ? g.corp.discard : [])].filter(t => g.canInstall(t, discount))
    return g.pick(C, msg('Choose a card to install'), cards, optional, p, { installDiscount: discount })
  },
  function* ({ g, discount }, t): Flow {
    if (t) return yield* g.install(t, undefined, discount)
  })

const cashReward = mechanic('cash-out', ({ g, p, amount }: CardContext & { amount: number }) =>
  g.gainFrom(p, amount), child => child.trash)
export function cashOut(clicks: number, payout: (p: Piece) => number): Definition['abilities'] {
  const display = publicQuote((_g, p) => ({
    effect: msg('Gain {0}₡', payout(p)), cost: msg('Trash this card'), creditGain: true,
  }))
  return ability(display, msg('Trash'), clicks, (g, p) => cashReward.resolve({ g, p, amount: payout(p) }, g.trash(p)))
}

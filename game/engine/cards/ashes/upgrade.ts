import { useEarlyAnswer } from '../../earlyChoice.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { runLimit } from '../../runLimits.ts'
import { addCounters } from '../shared/counters.ts'
import { amounts, psi } from '../shared/events.ts'
import { click } from '../shared/click.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { accessOrigin } from '../../pieces.ts'
import {
  C,
  R,
  attacks,
  central,
  earned,
  increase,
  loaded,
  onStart,
  own,
  power,
  remote,
  server,
  used,
} from '../shared/resources.ts'

const runTax = (_g: Game, p: Piece, id: string) => (p.server === id ? power(p) : 0)
const approaches = (g: Game, p: Piece) => g.run?.flags['approach:' + p.server]
const cayambeToll = (g: Game, p: Piece) =>
  2 * (server(g, p)?.ice.filter(q => q.counters.advancement > 0).length || 0)

export const upgradeCards: Record<string, Definition> = {
  cold_site_server: {
    runCost: runTax,
    runClicks: runTax,
    ...onStart(loaded(0, 'power')),
    abilities: click('Spend 1 click to add a power counter', msg('+1 power'), earned),
  },
  letheia_nisei: {
    couldReact: { approachServer: attacks },
    ai: { psi: 'repeatIce' },
    psi: { match: msg('Continue toward the server'), differ: msg('Corp may trash Letheia Nisei to send the Runner back outside'), resolve: letheiaOfferRedirect },
    runLimits: [runLimit('Psi game on first approach', approaches, attacks)],
    when: { approachServer: (g, p) => attacks(g, p) && approaches(g, p) === 1 },
    on: {
      approachServer: psi('letheia_nisei'),
    },
  },
  increased_drop_rates: {
    ai: { optional: { kind: 'tag', benefit: 'badPub' } },
    revealFromRD: true,
    access: function* (g, p) {
      return yield* dropRatesResolveCostConfirm({ g, p })
    },
  },
  reduced_service: {
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C && game.corp.credits > 0,
    runCost: (g, p, id) => 2 * runTax(g, p, id),
    rez: function* (g, p) {
      return yield* reducedServicePayChoice({ g, p })
    },
    when: { success: (g, p) => central(g.run!.server) && power(p) > 0 },
    on: {
      success: orderAs('fixed', function* (g, p) {
        addCounters(g, p, 'power', -1)
      }),
    },
  },
  tranquility_home_grid: {
    turnLimits: [turnLimit('Install bonus', (g, p) => g.flags['rootInstall:' + p.server])],
    location: remote,
    when: {
      install: (g, p, t) => !!t && server(g, p)!.root.includes(t) && g.flags['rootInstall:' + p.server] === 1,
    },
    on: {
      install: function* (g, p) {
        used(g, p)
        return yield* tranquilityResolveBonusChoice({ g, p })
      },
    },
  },
  ganked: {
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: function* (g, p) {
      const origin = accessOrigin(p)
      return yield* gankedTrashUpgradeTarget({ g, p, origin })
    },
  },
  la_costa_grid: {
    location: remote,
    changesTurnStartAdvancements: (_g, p, target) => p.server === target.server,
    ...onStart(orderAs('soloChoice', function* (g, p) {
      return yield* laCostaAdvanceTarget({ g, p })
    })),
  },
  cayambe_grid: {
    earlyChoice: { event: 'approachServer', offer: cayambeChoices },
    approachToll: cayambeToll,
    when: { turnStart: own, approachServer: attacks },
    on: {
      turnStart: orderAs((g, p) => server(g, p)?.ice.length ? 'assignment' : 'noTargets', function* (g, p) {
        return yield* cayambeAdvanceTarget({ g, p })
      }),
      approachServer: function* (g, p) {
        const toll = cayambeToll(g, p)
        if (!canPayToll(g, toll)) return g.endRun()
        return yield* payCayambeConfirm({ g, p, toll })
      },
    },
  },
}

function* letheiaOfferRedirect({ g, p }: CardContext, answer: boolean): Flow {
  if (!answer) return
  return yield* letheiaTrashUpgradeConfirm({ g, p })
}

const dropRatesResolveCostConfirm = ask({ card: 'increased_drop_rates', choose: 'take-tag-to-preserve-bad-publicity' },
  ({ g, p }: CardContext) => g.yes(R, msg('Take 1 tag to keep the Corp from removing 1 bad publicity?'), p, 'optional'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.tag(1, true)
    else g.removeBadPublicity(1)
  })

const reducedServicePayChoice = ask({ card: 'reduced_service', choose: 'power-counters-to-buy' },
  ({ g, p }: CardContext) => g.choose(
    C,
    msg('Pay for power counters'),
    amounts(Math.min(4, g.money(C)), '₡'),
    p,
  ),
  function* ({ g, p }, amount): Flow {
    return yield* reducedServiceRule.resolve({ p, amount }, g.fund(C, amount))
  })

const tranquilityResolveBonusChoice = ask({ card: 'tranquility_home_grid', choose: 'gain-credits-or-draw' },
  ({ g, p }: CardContext) => g.choose(
    C,
    cardName(p),
    [
      { value: 'gain', ...labeled(msg('Gain 2 credits')) },
      { value: 'draw', ...labeled(msg('Draw 1 card')) },
    ],
    p,
  ),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.draw(C, 1)
    else g.gain(C, 2)
  })

const gankedTrashUpgradeTarget = ask({ card: 'ganked', choose: 'ice-to-encounter' },
  ({ g, p, origin }: { g: Game; p: Piece; origin: string | undefined }) => g.pick(
    C,
    msg('Trash Ganked! to force an encounter?'),
    g.servers.find((s) => s.id === origin)?.ice.filter((t) => t.rezzed) || [],
    true,
    p,
    { verb: 'Encounter',
      hint: msg('Choose rezzed ice protecting this server. The Runner encounters it immediately.') },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* gankedRule.resolve({ g, target: q }, g.trash(p, true))
  })

const laCostaAdvanceTarget = ask({ card: 'la_costa_grid', choose: 'root-card-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Advance a card in this root'),
    server(g, p)?.root || [],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const cayambeAdvanceTarget = ask({ card: 'cayambe_grid', choose: 'protecting-ice-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Advance protecting ice'),
    server(g, p)?.ice || [],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const letheiaTrashUpgradeConfirm = ask({ card: 'letheia_nisei', choose: 'trash-to-send-runner-outside' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('Send the Runner back outside this server? They can jack out or approach again.'),
    yes: msg('Trash Letheia Nisei'), no: msg('Keep upgrade'),
  }, p),
  function* ({ g, p }, answer): Flow {
    if (!answer) return
    const position = server(g, p)!.ice.length
    return yield* letheiaNiseiRule.resolve({ g, position }, g.trash(p))
  })

const reducedServiceRule = cardRule('reduced_service', function* ({ p, amount }: { p: Piece; amount: number }): Flow {
    increase(p, 'power', amount)
  }, (child, state) => child.pays('corp', undefined, state.amount))

const gankedRule = cardRule('ganked', function* ({ g, target }: { g: Game; target: Piece }): Flow {
  yield* g.encounterIce(target)
}, child => child.trash)

const letheiaNiseiRule = cardRule('letheia_nisei', function* ({ g, position }: { g: Game; position: number }): Flow {
    g.run!.position = position
    return yield* letheiaJackOutConfirm({ g })
  }, child => child.trash)

const letheiaJackOutConfirm = ask({ card: 'letheia_nisei', choose: 'jack-out' },
  ({ g }: { g: Game }) => g.yes(R, msg('Letheia Nisei sent you back outside the server. Jack out?'), undefined, 'jackOut'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.jackOut()
  })

function canPayToll(g: Game, toll: number) {
  return g.money(R) >= toll
}

function cayambeChoices({ g, p, toll = cayambeToll(g, p) }: CardContext & { toll?: number }) {
  const offer = g.yes(R, {
    prompt: toll ? msg('Pay 2₡ per advanced ice to continue?') : msg('No ice is advanced. Continue for free?'),
    yes: toll ? msg('Pay {0}₡', toll) : msg('Continue run'), no: msg('End the run'),
  }, p)
  return { ...offer, unavailable: !canPayToll(g, toll) }
}

const payCayambeConfirm = ask({ card: 'cayambe_grid', choose: 'pay-to-continue-run' },
  (data: CardContext & { toll: number }) => useEarlyAnswer(data, cayambeChoices(data)),
  function* ({ g, toll }, pay): Flow {
    if (pay) yield* g.fund(R, toll)
    else g.endRun()
  })

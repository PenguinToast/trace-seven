import { suggestAmount } from '../shared/amountSuggestions.ts'
import { drawCards, effectChoices, income } from '../shared/abilityRules.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardAlias, cardName, joinMessages, msg } from '../../messages.ts'
import * as L from '../../logMessages.ts'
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
  loaded,
  onStart,
  own,
  power,
  remote,
  server,
  used,
} from '../shared/resources.ts'

const runTax = (_g: Game, p: Piece, id: string) => (p.server === id ? power(p) : 0)
const coldSite = { credits: 1, clicks: 1 }
const reducedToll = { credits: 2, loseOnCentral: true } as const
const approaches = (g: Game, p: Piece) => g.run?.flags['approach:' + p.server]
const cayambeToll = (g: Game, p: Piece) =>
  2 * (server(g, p)?.ice.filter(q => q.counters.advancement > 0).length || 0)

const advanceRoot = publicQuestion({ card: 'la_costa_grid', choose: 'root-card-to-advance' }, {
  publicTargets: true,
  order: 'soloChoice',
  offer: ({ g, p }) => g.pick(
    C,
    msg('Advance a card in this root'),
    server(g, p)?.root || [],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  resolve: function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  },
})

const advanceIce = publicQuestion({ card: 'cayambe_grid', choose: 'protecting-ice-to-advance' }, {
  publicTargets: true,
  order: (g, p) => server(g, p)?.ice.length ? 'assignment' : 'noTargets',
  offer: ({ g, p }) => g.pick(
    C,
    msg('Advance protecting ice'),
    server(g, p)?.ice || [],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  resolve: function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  },
})

export const upgradeCards: Record<string, Definition> = {
  cold_site_server: {
    ai: { powerToll: coldSite },
    runCost: (g, p, id) => coldSite.credits * runTax(g, p, id),
    runClicks: (g, p, id) => coldSite.clicks * runTax(g, p, id),
    ...onStart(loaded(0, 'power')),
    abilities: click({ effect: msg('Add 1 power counter'), cue: 'charge', stores: 'power' }, msg('+1 power'), earned),
  },
  letheia_nisei: {
    couldReact: { approachServer: attacks },
    ai: { psi: 'repeatIce' },
    psi: { match: msg('Continue toward the server'), differ: msg('Corp may trash {0} to send the Runner back outside', cardAlias('Letheia Nisei')), resolve: letheiaOfferRedirect },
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
    ai: { powerToll: reducedToll },
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C && game.corp.credits > 0,
    runCost: (g, p, id) => reducedToll.credits * runTax(g, p, id),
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
    ...onStart(advanceRoot),
  },
  cayambe_grid: {
    approachToll: cayambeToll,
    when: { turnStart: own, approachServer: attacks },
    on: {
      turnStart: advanceIce,
      approachServer: publicQuestion({ card: 'cayambe_grid', choose: 'pay-to-continue-run' }, {
        data: (g, p) => ({ g, p, toll: cayambeToll(g, p) }),
        otherwise: function* (g) { g.endRun() },
        offer: cayambeChoices,
        resolve: function* ({ g, toll }, pay): Flow {
          if (pay) yield* g.fund(R, toll)
          else g.endRun()
        },
      }),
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
  ({ g, p }: CardContext) => {
    const max = Math.min(4, g.money(C))
    // Aim just above the visible credit pool. Other abilities can still
    // help the Runner pay or let them bypass the tax.
    const current = g.runFee(p.server!)
    const fee = Number.isFinite(current) ? current : 2 * power(p)
    const preferred = Math.min(max, Math.max(0, Math.floor((g.runner.credits - fee) / 2) + 1))
    const offers = suggestAmount(amounts(max, '₡'), preferred, n =>
      joinMessages([msg('Pay {0}₡', n), joinMessages([msg('Run cost'), msg('+{0}₡', fee + 2 * n)], ' ')]))
    return g.choose(C, msg('Pay for power counters'), offers, p)
  },
  function* ({ g, p }, amount): Flow {
    return yield* reducedServiceRule.resolve({ g, p, amount }, g.fund(C, amount))
  })

const tranquilityEffects = effectChoices({ gain: income(C, 2), draw: drawCards(C, 1) })
const tranquilityResolveBonusChoice = ask({ card: 'tranquility_home_grid', choose: 'gain-credits-or-draw' },
  ({ g, p }: CardContext) => g.choose(C, cardName(p), tranquilityEffects.options, p),
  tranquilityEffects.resolve)

const gankedTrashUpgradeTarget = ask({ card: 'ganked', choose: 'ice-to-encounter' },
  ({ g, p, origin }: { g: Game; p: Piece; origin: string | undefined }) => g.pick(
    C,
    msg('Trash {0} to force an encounter?', cardName(p)),
    g.servers.find((s) => s.id === origin)?.ice.filter((t) => t.rezzed) || [],
    true,
    p,
    { verb: 'Encounter',
      hint: msg('Choose rezzed ice protecting this server. The Runner encounters it immediately.') },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* gankedRule.resolve({ g, target: q }, g.trash(p, true))
  })

const letheiaTrashUpgradeConfirm = ask({ card: 'letheia_nisei', choose: 'trash-to-send-runner-outside' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('Send the Runner back outside this server? They can jack out or approach again.'),
    yes: msg('Trash {0}', cardName(p)), no: msg('Keep upgrade'),
  }, p),
  function* ({ g, p }, answer): Flow {
    if (!answer) return
    const position = server(g, p)!.ice.length
    return yield* letheiaNiseiRule.resolve({ g, position }, g.trash(p))
  })

const reducedServiceRule = cardRule('reduced_service', function* ({ g, p, amount }: CardContext & { amount: number }): Flow {
  addCounters(g, p, 'power', amount)
}, (child, state) => child.pays('corp', undefined, state.amount))

const gankedRule = cardRule('ganked', function* ({ g, target }: { g: Game; target: Piece }): Flow {
  yield* g.encounterIce(target)
}, child => child.trash)

const letheiaNiseiRule = cardRule('letheia_nisei', function* ({ g, position }: { g: Game; position: number }): Flow {
    g.run!.position = position
    const site = g.servers.find(s => s.id === g.run!.server)
    if (site) g.log(L.run(L.outermostPosition(L.server(site)), ...g.attribution()))
    return yield* letheiaJackOutConfirm({ g })
  }, child => child.trash)

const letheiaJackOutConfirm = ask({ card: 'letheia_nisei', choose: 'jack-out' },
  ({ g }: { g: Game }) => g.yes(R, msg('{0} sent you back outside the server. Jack out?', cardAlias('Letheia Nisei')), undefined, 'jackOut'),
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

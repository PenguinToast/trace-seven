import { after, follow } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { runLimit } from '../../runLimits.ts'
import { amounts, psi } from '../shared/events.ts'
import { click } from '../shared/click.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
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
    runLimits: [runLimit('Psi game on first approach', approaches, attacks)],
    when: { approachServer: (g, p) => attacks(g, p) && approaches(g, p) === 1 },
    on: {
      approachServer: function* (g, p) {
        return yield* follow(psi(g, p, { match: msg('Continue toward the server'), differ: msg('Corp may trash Letheia Nisei to send the Runner back outside') }), letheiaOfferRedirect, { g, p })
      },
    },
  },
  increased_drop_rates: {
    revealFromRD: true,
    access: function* (g, p) {
      return yield* follow(g.yes(R, msg('Take 1 tag to keep the Corp from removing 1 bad publicity?'), p), dropRatesResolveCost, { g })
    },
  },
  reduced_service: {
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C && game.corp.credits > 0,
    runCost: (g, p, id) => 2 * runTax(g, p, id),
    rez: function* (g, p) {
      return yield* follow(g.choose(
        C,
        msg('Pay for power counters'),
        amounts(Math.min(4, g.money(C)), '₡'),
        p,
      ), reducedServicePay, { g, p })
    },
    when: { success: (g, p) => central(g.run!.server) && power(p) > 0 },
    on: {
      success: orderAs('fixed', function* (g, p) {
        increase(p, 'power', -1)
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
        return yield* follow(g.choose(
            C,
            cardName(p.card.title),
            [
              { value: 'gain', ...labeled(msg('Gain 2 credits')) },
              { value: 'draw', ...labeled(msg('Draw 1 card')) },
            ],
            p,
          ), tranquilityResolveBonus, { g })
      },
    },
  },
  ganked: {
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: function* (g, p) {
      const id = accessOrigin(p)
      return yield* follow(g.pick(
        C,
        msg('Trash Ganked! to force an encounter?'),
        g.servers.find((s) => s.id === id)?.ice.filter((t) => t.rezzed) || [],
        true,
        p,
        { verb: 'Encounter',
          hint: msg('Choose rezzed ice protecting this server. The Runner encounters it immediately.') },
      ), gankedTrashUpgrade, { g, p })
    },
  },
  la_costa_grid: {
    location: remote,
    changesTurnStartAdvancements: (_g, p, target) => p.server === target.server,
    ...onStart(orderAs('soloChoice', function* (g, p) {
      return yield* follow(g.pick(
        C,
        msg('Advance a card in this root'),
        server(g, p)?.root || [],
        false,
        undefined,
        { purpose: 'advance' },
      ), laCostaAdvance, { g, p })
    })),
  },
  cayambe_grid: {
    approachToll: cayambeToll,
    when: { turnStart: own, approachServer: attacks },
    on: {
      turnStart: orderAs((g, p) => server(g, p)?.ice.length ? 'assignment' : 'noTargets', function* (g, p) {
        return yield* follow(g.pick(
          C,
          msg('Advance protecting ice'),
          server(g, p)?.ice || [],
          false,
          undefined,
          { purpose: 'advance' },
        ), cayambeAdvance, { g, p })
      }),
      approachServer: function* (g, p) {
        const n = cayambeToll(g, p)
        if (g.money(R) < n) return g.endRun()
        return yield* follow(g.yes(R, {
          prompt: n ? msg('Pay 2₡ per advanced ice to continue?') : msg('No ice is advanced. Continue for free?'),
          yes: n ? msg('Pay {0}₡', n) : msg('Continue run'), no: msg('End the run'),
        }, p), payCayambe, { g, n })
      },
    },
  },
}

const letheiaOfferRedirect = after('letheia_nisei', 'offer-redirect',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (!answer) return
    return yield* follow(g.yes(C, {
      prompt: msg('Send the Runner back outside this server? They can jack out or approach again.'),
      yes: msg('Trash Letheia Nisei'), no: msg('Keep upgrade'),
    }, p), letheiaTrashUpgrade, { g, p })
  })

const dropRatesResolveCost = after('increased_drop_rates', 'resolve-cost',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) yield* g.tag(1, true)
    else yield* g.badPublicity(-1)
  })

const reducedServicePay = after('reduced_service', 'pay',
  function* ({ g, p }: { g: Game; p: Piece }, n: number): Flow {
    return yield* follow(g.fund(C, n), reducedServiceAddPower, { p, n })
  })

const tranquilityResolveBonus = after('tranquility_home_grid', 'resolve-bonus',
  function* ({ g }: { g: Game }, answer: number): Flow {
    if (answer) yield* g.draw(C, 1)
    else g.gain(C, 2)
  })

const gankedTrashUpgrade = after('ganked', 'trash-upgrade',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) return yield* follow(g.trash(p, true), gankedEncounter, { g, q })
  })

const laCostaAdvance = after('la_costa_grid', 'advance',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const cayambeAdvance = after('cayambe_grid', 'advance',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const letheiaTrashUpgrade = after('letheia_nisei', 'trash-upgrade',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (!answer) return
    const n = server(g, p)!.ice.length
    return yield* follow(g.trash(p), letheiaMoveOutside, { g, n })
  })

const reducedServiceAddPower = after('reduced_service', 'add-power',
  function* ({ p, n }: { p: Piece; n: number }): Flow {
    increase(p, 'power', n)
  })

const gankedEncounter = after('ganked', 'encounter',
  function* ({ g, q }: { g: Game; q: Piece }): Flow {
    yield* g.encounterIce(q)
  })

const letheiaMoveOutside = after('letheia_nisei', 'move-outside',
  function* ({ g, n }: { g: Game; n: number }): Flow {
    g.run!.position = n
    return yield* follow(g.yes(R, msg('Letheia Nisei sent you back outside the server. Jack out?'), undefined, 'jackOut'), letheiaJackOut, { g })
  })

const letheiaJackOut = after('letheia_nisei', 'jack-out',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) yield* g.jackOut()
  })

const payCayambe = after('cayambe_grid', 'pay-toll',
  function* ({ g, n }: { g: Game; n: number }, pay: boolean): Flow {
    if (pay) yield* g.fund(R, n)
    else g.endRun()
  })

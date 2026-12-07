import { cardName, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { runLimit } from '../../runLimits.ts'
import { amounts, psi } from '../shared/events.ts'
import { click } from '../shared/click.ts'
import { orderAs, type Definition, type Game, type Piece } from '../../api.ts'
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
        if (!(yield* psi(g, p, { match: msg('Continue toward the server'), differ: msg('Corp may trash Letheia Nisei to send the Runner back outside') }))) return
        if (!(yield* g.yes(C, {
          prompt: msg('Send the Runner back outside this server? They can jack out or approach again.'),
          yes: msg('Trash Letheia Nisei'), no: msg('Keep upgrade'),
        }, p))) return
        const n = server(g, p)!.ice.length
        yield* g.trash(p)
        g.run!.position = n
        if (yield* g.yes(R, msg('Letheia Nisei sent you back outside the server. Jack out?'), undefined, 'jackOut')) yield* g.jackOut()
      },
    },
  },
  increased_drop_rates: {
    revealFromRD: true,
    access: function* (g, p) {
      if (yield* g.yes(R, msg('Take 1 tag to keep the Corp from removing 1 bad publicity?'), p))
        yield* g.tag(1, true)
      else yield* g.badPublicity(-1)
    },
  },
  reduced_service: {
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C && game.corp.credits > 0,
    runCost: (g, p, id) => 2 * runTax(g, p, id),
    rez: function* (g, p) {
      const n = yield* g.choose(
        C,
        msg('Pay for power counters'),
        amounts(Math.min(4, g.money(C)), '₡'),
        p,
      )
      yield* g.fund(C, n)
      increase(p, 'power', n)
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
        if (
          yield* g.choose(
            C,
            cardName(p.card.title),
            [
              { value: 'gain', ...labeled(msg('Gain 2 credits')) },
              { value: 'draw', ...labeled(msg('Draw 1 card')) },
            ],
            p,
          )
        )
          yield* g.draw(C, 1)
        else g.gain(C, 2)
      },
    },
  },
  ganked: {
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: function* (g, p) {
      const id = accessOrigin(p)
      const q = yield* g.pick(
        C,
        msg('Trash Ganked! to force an encounter?'),
        g.servers.find((s) => s.id === id)?.ice.filter((t) => t.rezzed) || [],
        true,
        p,
        { verb: 'Encounter',
          hint: msg('Choose rezzed ice protecting this server. The Runner encounters it immediately.') },
      )
      if (q) {
        yield* g.trash(p, true)
        yield* g.encounterIce(q)
      }
    },
  },
  la_costa_grid: {
    location: remote,
    changesTurnStartAdvancements: (_g, p, target) => p.server === target.server,
    ...onStart(orderAs('soloChoice', function* (g, p) {
      const q = yield* g.pick(
        C,
        msg('Advance a card in this root'),
        server(g, p)?.root || [],
        false,
        undefined,
        { purpose: 'advance' },
      )
      if (q) g.placeAdvancement(q, 1, p)
    })),
  },
  cayambe_grid: {
    approachToll: cayambeToll,
    when: { turnStart: own, approachServer: attacks },
    on: {
      turnStart: orderAs((g, p) => server(g, p)?.ice.length ? 'assignment' : 'noTargets', function* (g, p) {
        const q = yield* g.pick(
          C,
          msg('Advance protecting ice'),
          server(g, p)?.ice || [],
          false,
          undefined,
          { purpose: 'advance' },
        )
        if (q) g.placeAdvancement(q, 1, p)
      }),
      approachServer: function* (g, p) {
        const n = cayambeToll(g, p)
        if (g.money(R) >= n && (yield* g.yes(R, {
          prompt: n ? msg('Pay 2₡ per advanced ice to continue?') : msg('No ice is advanced. Continue for free?'),
          yes: n ? msg('Pay {0}₡', n) : msg('Continue run'), no: msg('End the run'),
        }, p))) yield* g.fund(R, n)
        else g.endRun()
      },
    },
  },
}

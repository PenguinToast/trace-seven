import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { runChoice, turnChoice } from '../../persistentChoices.ts'
import { turnLimit } from '../../turnLimits.ts'
import { encountersThisRun, runLimit } from '../../runLimits.ts'
import { cards } from '../../../catalog.ts'
import type { Definition, Effect, Game, Piece } from '../../api.ts'
import { hostedInstallChoices, hostedInstallLabel } from '../../installPlan.ts'
import { abilityMode, choosePrints, duringRun, optionalWhen, orderAs } from '../../api.ts'
import { publicCard } from '../../projection.ts'
import { link } from '../shared/events.ts'
import { campaignOrder } from '../shared/gateway.ts'
import {
  C,
  R,
  ability,
  addPowerOnce,
  both,
  credit,
  earned,
  equipment,
  firstVirus,
  increase,
  loaded,
  onStart,
  once,
  own,
  power,
  startCredit,
  trash,
  used,
} from '../shared/resources.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const cafeDiscount = (g: Game, p: Piece) => once(g, p) && own(g, p)
  ? g.rig.filter(t => t.card.unique && g.subtype(t, 'connection')).length : 0

const companion = (allowed: Definition['creditFor'], excess: Effect): Definition => ({
  creditFor: allowed,
  when: { turnStart: own, turnEnd: (g, p) => own(g, p) && credit(p) >= 3 },
  on: { turnStart: startCredit, steal: startCredit, turnEnd: excess },
})

const paidTurn = (n: number): Effect =>
  function* (g, p) {
    if (g.money(R) >= n && (yield* g.yes(R, msg('Pay {0} credit to keep {1}?', n, cardName(p.card.title)), p)))
      yield* g.fund(R, n)
    else yield* g.trash(p)
  }

const canSpendViruses = (g: Game) => g.rig.reduce((sum, t) => sum + (t.counters.virus || 0), 0) >= 2

const nihilist = firstVirus('Virus counter gain', orderAs('fixed', function* (g, p) {
  increase(p, 'virus', 2)
}))

export const resourceCards: Record<string, Definition> = {
  climactic_showdown: {
    ...onStart(function* (g, p) {
      g.removeFromGame(p)
      const servers = g.servers.filter((s) => s.ice.length)
      if (!servers.length) return
      const s =
        servers[
          yield* g.choose(
            R,
            msg('Challenge a server'),
            servers.map((t) => ({ value: t.id, ...labeled(serverName(t.label)) })),
            undefined,
            'targetServer',
          )
        ]
      const q = yield* g.pick(C, msg('Trash 1 ice protecting {0}?', serverName(s.label)), s.ice, true, p, {
        purpose: 'trash', hint: msg('Otherwise, the Runner accesses 2 extra cards on their next breach of HQ or R&D this turn.'),
      })
      if (q) {
        yield* g.trash(q)
        return
      }
      g.flags.nextMainAccess = (g.flags.nextMainAccess || 0) + 2
      turnChoice(g, p, { value: msg('HQ or R&D'), effect: msg('Access 2 extra cards on the next breach of either server this turn.') },
        g.serial, g => !!g.flags.nextMainAccess)
    }),
  },
  fencer_fueno: companion((g) => duringRun(g) && !!g.run?.successful, paidTurn(1)),
  the_nihilist: {
    turnLimits: nihilist.turnLimits,
    purgeBefore: { 'start-window': canSpendViruses },
    readsStackAtTurnStart: canSpendViruses,
    orderText: { turnStart: g => canSpendViruses(g)
      ? msg('May spend 2 virus counters to draw 2 unless the Corp trashes the top card of R&D.')
      : msg('Needs 2 virus counters. Resolving now has no effect.') },
    when: { ...nihilist.when, turnStart: own },
    on: {
      ...nihilist.on,
      turnStart: optionalWhen(canSpendViruses, function* (g, p) {
        if (!(yield* g.yes(R, {
          prompt: msg('Spend 2 virus counters to draw 2? The Corp can stop the draw by trashing the top card of R&D.'),
          yes: msg('Spend 2 counters'), no: msg('Keep counters'),
        }, p))) return
        for (let i = 0; i < 2; i++) {
          const q = yield* g.pick(
            R,
            msg('Spend virus counter {0} of 2', i + 1),
            g.rig.filter((t) => t.counters.virus > 0), false, undefined, { verb: 'Spend 1' },
          )
          if (q) increase(q, 'virus', -1)
        }
        g.log(L.runner(L.text('Runner spends {counter} to draw {n} cards', { counter: L.counter(2, 'virus'), n: 2 }), L.card(p.card.title)))
        if (
          g.corp.deck.length &&
          (yield* g.yes(C, {
            prompt: msg('Trash the top card of R&D to stop the Runner drawing 2?'),
            yes: msg('Trash top card'), no: msg('Let Runner draw'),
          }, p))
        ) {
          g.log(L.corp(L.text('Corp trashes the top card of {server} to stop the draw', { server: L.msg('R&D') }), L.card(p.card.title)))
          yield* g.trash(g.corp.deck[0])
        } else yield* g.draw(R, 2)
      }),
    },
  },
  trickster_taka: companion(
    (g, p, k, t) => duringRun(g) && (k === 'ability' || k === 'stealth') && t?.card.type === 'program',
    function* (g, p) {
      if (yield* g.yes(R, msg('Take a tag to keep Trickster Taka?'), p)) yield* g.tag(1)
      else yield* g.trash(p)
    },
  ),
  baklan_bochkin: {
    runLimits: [runLimit('Power on first encounter', encountersThisRun)],
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p) => ({ threshold: power(p) }),
    when: { encounter: g => duringRun(g) && encountersThisRun(g) === 1 },
    on: { encounter: earned },
    abilities: ability(
      'Trash Baklan · Derez if able and take 1 tag',
      function* (g, p) {
        const t = g.run!.ice!
        const total = power(p)
        const strength = g.strength(t)
        const x =
          total -
          (yield* g.choose(
            R,
            msg('Spend how many power counters? Trash Baklan and take 1 tag either way.'),
            Array.from({ length: total + 1 }, (_, i) => ({
              value: String(total - i), mode: total - i,
              ...labeled(joinMessages([msg('{0}', total - i), msg(total - i >= strength ? 'Derez' : 'No derez')])),
            })),
            p,
          ))
        yield* g.trash(p)
        const derez = g.strength(t) <= x
        const outcome = derez ? L.text('Derezzed {card}', { card: publicCard(t) ? L.card(t.card.title) : L.msg('ice') }) : L.msg('No derez')
        g.log(L.runner(L.text('Runner spends {counter}', { counter: L.counter(x, 'power') }), L.card(p.card.title), outcome))
        if (derez) {
          t.rezzed = false
          yield* g.emit('derez', t)
        }
        yield* g.tag(1)
      },
      0,
      (g, p) => g.run?.phase === 'encounter-ice' && !!g.run.ice,
    ),
  },
  the_class_act: {
    turnLimits: [turnLimit('Draw selection', g => g.flags['draw:runner'])],
    orderText: { beforeDraw: msg('On your first draw only, look at 1 extra card and put 1 on the bottom.') },
    couldReact: { beforeDraw: (g, _p, t) => t?.owner !== C && !g.flags['draw:runner'] },
    when: {
      turnEnd: (g, p) => p.installed === g.serial,
      beforeDraw: (g, p, t) => t?.owner === R && g.flags['draw:runner'] === 1,
    },
    on: {
      turnEnd: function* (g) {
        yield* g.draw(R, 4)
      },
      beforeDraw: function* (g, p) {
        used(g, p)
        const options = g.runner.deck.slice(0, g.flags.drawing + 1)
        if (options.length) g.log(L.event(L.msg('Top of stack'), L.list(options.map((q) => q.card.title))), R)
        const q = yield* g.pick(R, msg('Put one card on the bottom of the stack'), options, false, p, {
          purpose: 'discard', fromTop: options, verb: 'To bottom',
          hint: g.runner.deck.length <= g.flags.drawing
            ? msg('You will still draw the whole stack, including this card.')
            : options.length === 2 ? msg('Draw the other card.') : msg('Draw the other {0} cards.', options.length - 1),
        })
        if (q) {
          g.move(q, 'deck')
          g.runner.deck.push(g.runner.deck.shift()!)
        }
      },
    },
  },
  the_artist: {
    turnLimits: [
      turnLimit('Income'),
      turnLimit('Discounted install', (g, p) => p.marks.equipped === g.serial),
    ],
    abilities: both(
      abilityMode(
        'gain',
        ability(
          'Spend 1 click to gain 2 credits',
          function* (g, p) {
            used(g, p)
            g.gain(R, 2)
          },
          1,
          once,
        ),
      ),
      abilityMode(
        'install',
        ability(
          'Spend 1 click to install equipment at a discount',
          function* (g, p) {
            p.marks.equipped = g.serial
            const q = yield* g.pick(
              R,
              msg('Install from grip'),
              g.runner.hand.filter((t) => equipment(t) && g.canInstall(t, 1)),
              false,
              p,
              { installDiscount: 1 },
            )
            if (q) yield* g.install(q, undefined, 1)
          },
          1,
          (g, p) =>
            p.marks.equipped !== g.serial && g.runner.hand.some((t) => equipment(t) && g.canInstall(t, 1)),
        ),
      ),
    ),
  },
  whistleblower: {
    on: {
      success: function* (g, p) {
        if (!(yield* g.yes(R, msg('Trash to name an agenda?'), p))) return
        const list = Object.values(cards).filter((q) => q.type === 'agenda')
        const q = list[yield* choosePrints(R, msg('Steal which agenda for free?'), list, p)]
        yield* g.trash(p)
        const titles = g.run!.freeStealTitles ??= new Set()
        titles.add(q.id)
        runChoice(g, p, { value: cardName(q.title), effect: msg('Steal the next copy accessed this run, ignoring all costs.') },
          r => r.phase !== 'run-end' && titles.has(q.id))
        g.log(L.runner(L.text('Runner names {card}', { card: L.card(q.title) })))
      },
    },
  },
  paladin_poemu: companion(
    (g, p, k, t) => !!t && k === 'install' && !g.subtype(t, 'connection'),
    function* (g, p) {
      const q = yield* g.pick(R, msg('Trash one installed card'), g.rig, false, p, { purpose: 'trash' })
      if (q) yield* g.trash(q)
    },
  ),
  penumbral_toolkit: {
    cost: (g) => (g.flags['success:hq'] ? -2 : 0),
    install: loaded(4),
    empty: trash,
    creditFor: duringRun,
  },
  the_back: {
    // A later install could reveal a private Q-Loop peek. Other viewers can
    // see this turn's new copy spend its limit only when it actually charges.
    turnLimits: [turnLimit('Power gain', g => g.flags.hardwareUsesInRun,
      (g, p, viewer) => viewer === R || viewer === 'omni' || p.installed !== g.serial || !once(g, p))],
    when: { usedHardware: (g) => duringRun(g) && g.flags.hardwareUsesInRun === 1 },
    on: { usedHardware: addPowerOnce },
    abilities: ability(
      'Spend 1 click and remove to recover cards',
      function* (g, p) {
        const n = 2 * power(p)
        g.removeFromGame(p)
        let count = 0
        for (let i = 0; i < n; i++) {
          const q = yield* g.pick(
            R,
            msg('Shuffle back a card with a trash ability?'),
            // The symbol must be in an ability's cost. The Back itself
            // mentions it only in the effect after the colon.
            g.runner.discard.filter((t) => /^[^:\n]*\[trash\][^:\n]*:/m.test(t.card.text)),
            true,
          )
          if (!q) break
          g.move(q, 'deck', R, 'shuffle')
          count++
        }
        g.shuffle(R, { from: 'discard', count })
      },
      1,
    ),
  },
  paules_cafe: {
    turnLimits: [turnLimit('Install discount', undefined, own)],
    installCostResets: (g, p) => cafeDiscount(g, p) > 0,
    responseInstall: (g, p) => ({ targets: hostedInstallChoices(g, p, cafeDiscount(g, p), 1) }),
    smartStop: runnerTiming.installWindow,

    abilities: both(
      abilityMode(
        'host',
        ability(
          'Spend 1 click to host equipment',
          function* (g, p) {
            const q = yield* g.pick(R, msg('Host equipment on {0}', cardName(p.card.title)), g.runner.hand.filter(equipment), false, undefined, {
              purpose: 'host', hint: msg('It stays uninstalled until you pay to install it.'),
            })
            if (q) g.host(p, q)
          },
          1,
          (g) => g.runner.hand.some(equipment),
        ),
      ),
      abilityMode(
        'install',
        ability(
          (g, p) => hostedInstallLabel(g, p, cafeDiscount(g, p), 1),
          function* (g, p) {
            const discount = cafeDiscount(g, p)
            yield* g.fund(R, 1)
            const q = yield* g.pick(
              R,
              msg('Install a hosted card'),
              g.hosted(p).filter((t) => g.canInstall(t, discount)),
              false,
              p,
              { installDiscount: discount, installQuoted: true },
            )
            if (q) {
              used(g, p)
              yield* g.install(q, undefined, discount)
            }
          },
          0,
          (g, p) => g.money(R) >= 1 && g.hosted(p).length > 0,
        ),
      ),
    ),
  },
  daily_casts: {
    install: loaded(8),
    ...onStart(orderAs(campaignOrder(2), function* (g, p) {
      const n = Math.min(credit(p), 2)
      g.gain(R, n)
      g.store(p, -n)
      if (!credit(p)) yield* g.trash(p)
    })),
  },
  dreamnet: {
    turnLimits: [turnLimit('Successful run bonus', g => g.flags.success)],
    readsStackOnSuccess: g => !g.flags.success,
    when: { success: (g) => g.flags.success === 1 },
    on: {
      success: orderAs('runnerDraw', function* (g) {
        yield* g.draw(R, 1)
        const t = g.runner.identity
        if (
          link(g) >= 2 ||
          g.subtype(t, 'digital') ||
          (t.id === 'hoshiko_shiro_untold_protagonist' && t.marks.face)
        )
          g.gain(R, 1)
      }),
    },
  },
  mystic_maemi: companion(
    (g, p, k, t) => k === 'play' && t?.card.type === 'event',
    function* (g, p) {
      if (g.runner.hand.length && (yield* g.yes(R, msg('Trash a random grip card to keep Mystic Maemi?'), p)))
        yield* g.trash(g.runner.hand[g.random(g.runner.hand.length)])
      else yield* g.trash(p)
    },
  ),
  cybertrooper_talut: {
    mod: { link: () => 1 },
    when: { install: (g, p, t) => !!t && g.subtype(t, 'icebreaker') && !g.subtype(t, 'ai') },
    on: {
      install: orderAs('fixed', function* (g, p, t) {
        if (t?.zone !== 'installed') return
        const m = t.marks
        m.turnStrength = (m.strengthTurn === g.serial ? m.turnStrength : 0) + 2
        m.strengthTurn = g.serial
      }),
    },
  },
}

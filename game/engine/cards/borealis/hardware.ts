import { needCounter } from '../../activated.ts'
import type { Definition, Effect, Game } from '../../api.ts'
import { msg } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { orderAs } from '../../api.ts'
import { toolBreak } from '../../breakers.ts'
import { turnLimit } from '../../turnLimits.ts'
import { identifyMark, sabotage as doSabotage } from '../shared/events.ts'
import {
  at,
  central,
  extra,
  first,
  firstHQ,
  increment,
  is,
  mu,
  oneCard,
  own,
  sabotage,
  place,
  turn,
} from '../shared/rig.ts'

const successes = (g: Game) =>
  ['rd', 'hq', 'archives'].reduce((n, id) => n + (g.flags['success:' + id] ?? 0), 0)

const hurt = (type: 'core' | 'meat', n = 1): Effect =>
  function* (g, p) {
    yield* g.damage(n, type, p)
  }

const marked = (g: Game) => !!g.flags['mark:' + g.run?.server]
const wakeAccess = 3
const extraClicks = { clicks: 1, coreDamage: 2 }
const selfCore = 1, marrowLimit = 3

const endurance = { kind: 'break', amount: 2, counter: 'power', cost: 2 } as const
const poisonVial = { kind: 'break', amount: 2, counter: 'power', cost: 1, afterBreak: true } as const

export const hardwareCards: Record<string, Definition> = {
  ghosttongue: { ai: { selfCore }, install: hurt('core', selfCore), mod: { playCost: (g, p, t) => (is(t, 'event') ? -1 : 0) } },
  marrow: { ai: { selfCore, handLimit: marrowLimit }, mod: { mu, handSize: () => marrowLimit }, install: hurt('core', selfCore), on: { score: sabotage(1) } },
  pan_weave: {
    runnerPayoff: { credits: true },
    turnLimits: [turnLimit('HQ credit transfer', g => g.flags['success:hq'])],
    install: hurt('meat'),
    when: { success: firstHQ },
    on: {
      success: orderAs(g => g.corp.credits ? undefined : 'dormant', function* (g) {
        if (g.corp.credits > 0) {
          g.gain('corp', -1)
          g.gain('runner', 1)
        }
      }),
    },
  },
  virtuoso: {
    ai: { access: { server: 'hq', when: 'marked', once: true, cards: 1 } },
    turnLimits: [turnLimit('Extra HQ access', g => g.flags.markSuccess)],
    followUpBreach: (g, approach) =>
      approach !== 'hq' && !g.flags.markSuccess && g.flags['mark:' + approach] ? 'hq' : undefined,
    accessBonus: (g, _p, { success, server }) =>
      success === 'hq' && server === 'hq' && !g.flags.markSuccess && g.flags['mark:hq'] ? 1 : 0,
    mod: { mu },
    when: {
      turnStart: own,
      success: (g) => marked(g) && g.flags.markSuccess === 1,
      runEnd: (g, p) => !!g.run?.flags[p.uid],
    },
    on: {
      turnStart: identifyMark,
      success: orderAs('fixed', function* (g, p) {
        p.marks.used = g.serial
        if (at('hq')(g)) {
          g.run!.flags['bonus:hq'] = (g.run!.flags['bonus:hq'] || 0) + 1
          g.log(L.source(p, msg('Extra HQ access')))
        } else g.run!.flags[p.uid] = 1
      }),
      runEnd: function* (g) {
        yield* g.breach('hq', 'off-run')
      },
    },
  },
  endurance: {
    counterBreak: endurance,
    ai: { discount: endurance },
    turnLimits: [turnLimit('Power gain', g => g.flags.success)],
    mod: { mu: () => 2 },
    install: place(3),
    when: { success: first },
    on: { success: increment },
    abilities: toolBreak(
      msg('Spend 2 power counters to break up to 2 subroutines'), endurance.amount, msg('2 power'),
      function* (g, p) {
        g.spendBreakCounter(p, 'power', endurance.cost)
      },
      { cost: (_g, p) => needCounter(p, 'power', endurance.cost) },
    ),
  },
  time_bomb: {
    chargeBefore: (_g, p, window) => window === 'start-window' && p.counters.power === 2,
    install: place(1),
    playRestriction: g => successes(g) > 0 ? undefined : msg('Requires a successful run on a central server this turn.'),
    ...turn(orderAs((_g, p) => p.counters.power < 3 ? 'fixed' : undefined, function* (g, p) {
      if (p.counters.power >= 3) {
        yield* doSabotage(g, 3, p)
      } else yield* increment(g, p)
    })),
  },
  poison_vial: {
    ai: { discount: poisonVial },
    install: place(3),
    abilities: toolBreak(
      msg('Break up to 2 subroutines · 1 power counter'), poisonVial.amount, msg('1 power'),
      function* (g, p) {
        g.spendBreakCounter(p, 'power')
        if (!p.counters.power) yield* g.trash(p)
      },
      {
        target: g => g.run!.subs.some(q => q.broken) ? undefined : msg('Requires a broken subroutine on this ice.'),
        cost: (_g, p) => needCounter(p, 'power', poisonVial.cost),
      },
    ),
  },
  wake_implant_v2a_jrj: {
    ai: { access: { server: 'rd', cards: { counter: 'power', max: wakeAccess } } },
    accessBonus: (_g, p, { server, success }) =>
      server === 'rd' ? Math.min(wakeAccess, (p.counters.power || 0) + Number(success === 'hq')) : 0,
    install: hurt('meat'),
    when: { success: at('hq'), breach: (g, p) => !!g.run?.flags['breaching:rd'] && p.counters.power > 0 },
    on: { success: increment, breach: extra(wakeAccess) },
  },
  zenit_chip_jz_2mj: {
    ai: { selfCore },
    turnLimits: [turnLimit('Draw on central success', successes)],
    readsStackOnSuccess: g => central(g) && !successes(g),
    orderText: { success: msg('Draw 1 card.') },
    install: hurt('core', selfCore),
    when: { success: (g) => central(g) && successes(g) === 1 },
    on: { success: oneCard },
  },
  hippocampic_mechanocytes: {
    install: function* (g, p) {
      g.loadCounters(p, 'power', 2, 'install')
      yield* g.damage(1, 'meat', p)
    },
    mod: { handSize: (g, p) => p.counters.power || 0 },
  },
  basilar_synthgland_2kvj: {
    ai: { extraClicks },
    mod: { clicks: () => extraClicks.clicks },
    install: hurt('core', extraClicks.coreDamage),
  },
}

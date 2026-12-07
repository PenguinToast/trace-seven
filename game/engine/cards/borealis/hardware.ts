import { after, follow } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece, Run } from '../../api.ts'
import { toolBreak } from '../../breakers.ts'
import { turnLimit } from '../../turnLimits.ts'
import { identifyMark, sabotage as doSabotage } from '../shared/events.ts'
import {
  at,
  central,
  expend,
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

const endurance = { kind: 'break', amount: 2, counter: 'power', cost: 2 } as const
const poisonVial = { kind: 'break', amount: 2, counter: 'power', cost: 1, afterBreak: true } as const

export const hardwareCards: Record<string, Definition> = {
  ghosttongue: { install: hurt('core'), mod: { playCost: (g, p, t) => (is(t, 'event') ? -1 : 0) } },
  marrow: { mod: { mu, handSize: () => 3 }, install: hurt('core'), on: { score: sabotage(1) } },
  pan_weave: {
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
        if (at('hq')(g)) g.run!.flags['bonus:hq'] = (g.run!.flags['bonus:hq'] || 0) + 1
        else g.run!.flags[p.uid] = 1
      }),
      runEnd: function* (g) {
        const r = g.run
        g.run = undefined
        return yield* follow(g.breach('hq'), virtuosoRestoreRun, { g, r })
      },
    },
  },
  endurance: {
    ai: { discount: endurance },
    turnLimits: [turnLimit('Power gain', g => g.flags.success)],
    mod: { mu: () => 2 },
    install: place(3),
    when: { success: first },
    on: { success: increment },
    abilities: toolBreak(
      'Spend 2 power counters to break up to 2 subroutines', endurance.amount, '2 power',
      function* (g, p) {
        p.counters.power -= endurance.cost
      },
      (g, p) => p.counters.power >= endurance.cost,
    ),
  },
  time_bomb: {
    chargeBefore: (_g, p, window) => window === 'start-window' && p.counters.power === 2,
    install: place(1),
    canPlay: (g) => successes(g) > 0,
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
      'Break up to 2 subroutines · 1 power counter', poisonVial.amount, '1 power',
      (g, p) => expend(g, p),
      (g, p) => p.counters.power >= poisonVial.cost && g.run!.subs.some((q) => q.broken),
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
    turnLimits: [turnLimit('Draw on central success', successes)],
    readsStackOnSuccess: g => central(g) && !successes(g),
    orderText: { success: msg('Draw 1 card.') },
    install: hurt('core'),
    when: { success: (g) => central(g) && successes(g) === 1 },
    on: { success: oneCard },
  },
  hippocampic_mechanocytes: {
    install: function* (g, p) {
      return yield* follow(place(2)(g, p), mechanocytesDealDamage, { g, p })
    },
    mod: { handSize: (g, p) => p.counters.power || 0 },
  },
  basilar_synthgland_2kvj: { mod: { clicks: () => 1 }, install: hurt('core', 2) },
}

const virtuosoRestoreRun = after('virtuoso', 'restore-run',
  function* ({ g, r }: { g: Game; r: Run | undefined }): Flow {
    g.run = r
  })

const mechanocytesDealDamage = after('hippocampic_mechanocytes', 'deal-damage',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.damage(1, 'meat', p)
  })

import * as L from '../../logMessages.ts'
import { cardName, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { duringRun, optionalWhen, orderAs, type Definition, type Game } from '../../api.ts'
import {
  C,
  R,
  canAdvance,
  identityAbility,
  first,
  flip,
  increase,
  install,
  look,
  own,
  stamp,
  topInstall,
  trigger,
  type,
} from '../shared/characters.ts'
import * as corpTiming from '../shared/corpTiming.ts'

const bioroids = (g: Game) =>
  g.installed(C).filter((t) => t.rezzed && type(t, 'bioroid') && t.server === g.run?.server)

const gainPower = orderAs('fixed', function* (g, p) {
  increase(p)
})

const cloneFilter = { look: 3, keep: 2 }

function untaianOrder(g: Game) {
  if (g.corp.hand.length > 3 || !g.corp.credits || !g.installed(C).some(t => !t.rezzed)) return 'unavailable'
  return 'assignment'
}

const canFlipDewi = (g: Game, back: number) =>
  back ? g.memory() < g.maxMemory() : g.memory() === g.maxMemory()

export const identityCards: Record<string, Definition> = {
  ryo_phoenix_ono_out_of_the_ashes: first(
    'Credit and HQ trash',
    'success',
    function* (g, p) {
      g.gain(R, 1)
      const t = yield* g.pick(C, msg('Trash from HQ'), g.corp.hand, false, p, { purpose: 'trash' })
      if (t) yield* g.trashMany([t], C)
    },
    (g) => !!g.run!.flags.resolved,
  ),
  topan_ormas_leader: {
    when: { install: (_g, _p, t) => !!t?.marks.topan },
    on: {
      install: function* (g, p) {
        yield* g.damage(1, 'meat', p)
      },
    },
    ...identityAbility(
      { caption: 'Install · suffer 1 meat', clickCost: 1, oncePerTurn: true },
      'Install · save 2 credits, suffer 1 meat damage',
      function* (g, p) {
        const c = (yield* g.pick(
          R,
          msg('Install with a discount of 2'),
          g.runner.hand.filter((t) => g.canInstall(t, 2)),
          false,
          p,
          { installDiscount: 2 },
        ))!
        c.marks.topan = 1
        yield* g.install(c, undefined, 2)
        delete c.marks.topan
      },
      (g) => g.runner.hand.some((t) => g.canInstall(t, 2)),
    ),
  },
  barry_baz_wong_tri_maf_veteran: trigger(
    'rez',
    optionalWhen(g => !!g.runner.hand.length, install((g, c) => type(c, 'resource') || type(c, 'hardware'))),
    (g, p, t) => type(t, 'ice'),
  ),
  muslihat_multifarious_marketeer: {
    readsStackAtTurnStart: () => true,
    ...trigger('turnStart', orderAs(g => g.runner.deck.length ? 'soloChoice' : 'noTargets', function* (g, p) {
      const q = g.runner.deck[0]
      if (!q) return
      look(g, p, [q])
      if (
        (type(q, 'icebreaker') || (type(q, 'run') && type(q, 'event'))) &&
        (yield* g.yes(R, msg('Reveal {0} and add it to your grip?', cardName(q.card.title)), q))
      ) {
        g.revealCards(R, [q], { capitalized: true })
        g.move(q, 'hand')
      }
    })),
  },
  dewi_subrotoputri_pedagogical_dhalang: trigger('success', orderAs(
    (g, p) => canFlipDewi(g, p.marks.face) ? undefined : 'noTargets',
    function* (g, p) {
      const back = p.marks.face
      if (
        canFlipDewi(g, back) &&
        (yield* g.yes(R, back ? msg('Flip Dewi and draw a card?') : msg('Flip Dewi and gain a credit?'), p))
      ) {
        flip(g, p)
        if (back) yield* g.draw(R, 1)
        else g.gain(R, 1)
      }
    },
  )),
  magdalene_keino_chemutai_cryptarchitect: trigger('discard', function* (g, p) {
    const list = g.runner.discard.filter(
      (c) =>
        c.marks.discarded === g.serial && ['hardware', 'program'].includes(c.card.type) && g.canInstall(c),
    )
    const q = yield* g.pick(R, msg('Install a discarded card?'), list, true, p, { installDiscount: 0 })
    if (q) yield* g.install(q)
  }),
  leo_construction_labor_solutions: {
    smartStop: corpTiming.endRunWindow,

    ...identityAbility(
      { caption: 'Trash bioroid · end run', clickCost: 0, oncePerTurn: true },
      'Trash a bioroid · end the run',
      function* (g, p) {
        const t = yield* g.pick(C, msg('Choose a bioroid to trash'), bioroids(g), false, p, { purpose: 'trash' })
        if (t) {
          yield* g.trash(t)
          g.endRun()
        }
      },
      (g) => duringRun(g) && !!bioroids(g).length,
    ),
  },
  poetri_luxury_brands_all_the_rage: {
    on: {
      score: optionalWhen(g => !!g.corp.deck.length, topInstall(false)),
      steal: optionalWhen(g => !!g.corp.hand.length, install((g, t) => !type(t, 'agenda'))),
    },
  },
  au_co_the_gold_standard_in_clones: {
    ai: { optionalStartFilter: cloneFilter },
    oncePerTrash: true,
    when: {
      damage: (g) => !!g.flags.damageByCorp,
      trash: (g, p, t) => t?.owner === C && !!t.marks.fromHand && !!t.marks.byCorp,
      turnStart: own,
    },
    on: {
      damage: gainPower,
      trash: gainPower,
      turnStart: optionalWhen((_g, p) => p.counters.power >= 2, function* (g, p) {
        if (yield* g.yes(C, msg('Spend 2 power to look at the top 3 cards of R&D?'), p, 'draw')) {
          increase(p, 'power', -2)
          g.log(L.corp(L.text('Corp spends {counter} to look at {server}', { counter: L.counter(2, 'power'), server: L.msg('R&D') }), L.card(p.card.title)))
          const top = g.corp.deck.slice(0, cloneFilter.look)
          look(g, p, top)
          const t = yield* g.pick(C, msg('Trash 1 and add the rest to HQ'), top, false, p, { purpose: 'trash', fromTop: top })
          if (t) {
            g.log(L.corp(L.text('Corp trashes card {n} from the top of {server}', { n: top.indexOf(t) + 1, server: L.msg('R&D') })))
            yield* g.trash(t)
          }
          for (const c of top) if (c !== t) g.move(c, 'hand')
        }
      }),
    },
  },
  pt_untaian_lifes_building_blocks: trigger('turnEnd', orderAs(untaianOrder, function* (g, p) {
    if (g.corp.hand.length > 3 || !g.corp.credits) return
    const t = yield* g.pick(
      C,
      msg('Pay 1 to place an advancement?'),
      g.installed(C).filter((c) => !c.rezzed && canAdvance(c)),
      true,
      p,
      { purpose: 'advance' },
    )
    if (t) {
      yield* g.fund(C, 1)
      g.placeAdvancement(t, 1, p)
    }
  })),
  nebula_talent_management_making_stars: {
    turnLimits: [turnLimit('Operation click', g => g.flags['played:operation'], (_g, p) => p.marks.face)],
    when: {
      actionEnd: (g, p) => own(g, p) && !p.marks.face && !!g.flags['played:operation'],
      played: (g, p, t) => !!p.marks.face && type(t, 'operation') && g.flags['played:operation'] === 1,
      success: (g, p) => !!p.marks.face && ['hq', 'rd'].includes(g.run!.server),
    },
    on: {
      actionEnd: function* (g, p) {
        g.gain(C, 1)
        flip(g, p)
      },
      played: orderAs('fixed', function* (g, p) {
        g.changeClicks('corp', 1, p)
      }),
      success: function* (g, p) {
        flip(g, p)
      },
    },
  },
  synapse_global_faster_than_thought: {
    turnLimits: [turnLimit('Free install', g => g.flags.removedTags)],
    ...trigger(
      'removeTag',
      optionalWhen(g => !!g.corp.hand.length, function* (g, p) {
        const c = yield* g.pick(
          C,
          msg('Reveal and install from HQ for free?'),
          g.corp.hand.filter((t) => g.canInstall(t, Infinity)),
          true,
          p,
          { installDiscount: Infinity },
        )
        if (c) {
          g.revealCards('corp', [c])
          yield* g.install(c, undefined, Infinity)
        }
      }),
      (g) => g.flags.removedTags === 1,
    ),
    ...identityAbility(
      { caption: 'Remove 1 tag · +2₡', clickCost: 1 },
      'Remove a tag · gain 2 credits',
      function* (g, p) {
        yield* g.removeTags(1, p)
        g.gain(C, 2)
      },
      (g) => !!g.runner.tags,
    ),
  },
  bangun_when_disaster_strikes: {
    when: {
      install: (g, p, t) => type(t, 'agenda'),
      access: (g, p, t) => t?.zone === 'installed' && t.faceup && type(t, 'agenda'),
    },
    on: {
      install: function* (g, p, t) {
        if (t && (yield* g.yes(C, msg('Install {0} faceup?', cardName(t.card.title)), t))) {
          t.faceup = true
          g.disclose()
          g.log(L.event(L.msg('Faceup'), L.card(t.card.title)))
        }
      },
      access: function* (g, p) {
        yield* g.damage(2, 'meat', p)
        yield* g.tag(1)
      },
    },
  },
  the_zwicky_group_invisible_hands: {
    couldReact: { agendaOpCredit: g => !g.flags.agendaOpCredit },
    ...trigger(
      'agendaOpCredit',
      function* (g, p) {
        stamp(g, p)
        if (yield* g.yes(C, msg('Draw {0} card?', 1), p, 'draw')) yield* g.draw(C, 1)
      },
      g => g.flags.agendaOpCredit === 1,
      turnLimit('Bonus draw', g => g.flags.agendaOpCredit),
    ),
  },
}

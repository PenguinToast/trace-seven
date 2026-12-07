import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { def } from '../../pieces.ts'
import { orderAs, type Definition } from '../../api.ts'
import {
  C,
  R,
  canAdvance,
  first,
  increase,
  once,
  own,
  stamp,
  trigger,
} from '../shared/characters.ts'
import { charge, identifyMark, sabotage } from '../shared/events.ts'

export const identityCards: Record<string, Definition> = {
  esa_afontov_eco_insurrectionist: first(
    'Draw and sabotage',
    'damage',
    function* (g, p) {
      if (yield* g.yes(R, msg('Draw 1 card and sabotage 2?'), p)) {
        yield* g.draw(R, 1)
        yield* sabotage(g, 2)
      }
    },
    (g) => !!g.flags.coreDamage,
  ),
  nyusha_sable_sintashta_symphonic_prodigy: {
    turnLimits: [turnLimit('Extra click on mark', g => g.flags.markSuccess)],
    when: { turnStart: own, success: g => !!g.flags['mark:' + g.run!.server] && g.flags.markSuccess === 1 },
    on: {
      turnStart: identifyMark,
      success: orderAs('fixed', function* (g, p) {
        stamp(g, p)
        g.changeClicks('runner', 1, p)
      }),
    },
  },
  captain_padma_isbister_intrepid_explorer: trigger(
    'runStart',
    charge,
    (g) => g.run!.server === 'rd' && g.flags['ran:rd'] === 1,
    turnLimit('Charge', g => g.flags['ran:rd']),
  ),
  pravdivost_consulting_political_solutions: trigger(
    'success',
    orderAs(g => g.installed(C).some(t => !t.rezzed || canAdvance(t)) ? undefined : 'noTargets', function* (g, p) {
      const t = yield* g.pick(
        C,
        msg('Place 1 advancement?'),
        g.installed(C).filter(canAdvance),
        true,
        p,
        { purpose: 'advance' },
      )
      if (t) g.placeAdvancement(t, 1, p)
    }),
    (g) => g.flags.success === 1,
    turnLimit('Free advancement', g => g.flags.success),
  ),
  ob_superheavy_logistics_extract_export_excel: trigger(
    'trash',
    orderAs((g, p) => once(g, p) ? undefined : 'inert', function* (g, p, t) {
      if (!once(g, p) || !(yield* g.yes(C, msg('Search, install and rez a cheaper card?'), p))) return
      stamp(g, p)
      const cost = (t!.card.cost ?? 0) - 1
      const c = yield* g.pick(
        C,
        msg('Choose a card costing {0}', cost),
        g.corp.deck.filter(
          (c) => c.card.type !== 'agenda' && c.card.cost === cost && g.canInstall(c, Infinity),
        ),
        true,
        p,
        { installDiscount: Infinity },
      )
      if (c) g.move(c, 'other')
      g.shuffle(C)
      if (c) {
        yield* g.install(c, undefined, Infinity)
        const nonCredit = !!def(c).additionalRezCost
        if (!nonCredit || (yield* g.yes(C, msg('Pay the additional rez cost?'), c)))
          yield* g.rez(c, nonCredit ? 999 : Infinity)
        if (c.zone === 'installed' && !c.rezzed) g.revealCards(C, [c])
      }
    }),
    (g, p, t) => once(g, p) && !!t?.marks.wasRezzed && !!t.marks.byCorp && !g.flags.installTrash,
    turnLimit('Install and rez'),
  ),
  nova_initiumia_catalyst_impetus: {},
  thule_subsea_safety_below: {
    on: {
      steal: function* (g, p) {
        if (
          g.runner.clicks &&
          g.money(R) >= 2 &&
          (yield* g.yes(R, msg('Spend 1 click and 2 credits to avoid 1 core damage?'), p))
        ) {
          yield* g.fund(R, 2, { clicks: 1, reason: 'avoidCore' })
        } else yield* g.damage(1, 'core', p)
      },
    },
  },
  issuaq_adaptics_sustaining_diversity: {
    mod: { goal: (g, p) => -(p.counters.power || 0) },
    ...trigger(
      'score',
      function* (g, p) {
        increase(p)
      },
      (g, p, t) => !!t && t.installed !== g.serial && t.marks.lastAdvance !== g.serial,
    ),
  },
  ampere_cybernetics_for_anyone: {},
}

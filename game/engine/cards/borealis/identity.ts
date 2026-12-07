import { ask, after, follow } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { def } from '../../pieces.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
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
      return yield* esaDrawConfirm({ g, p })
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
      return yield* pravdivostAdvanceTarget({ g, p })
    }),
    (g) => g.flags.success === 1,
    turnLimit('Free advancement', g => g.flags.success),
  ),
  ob_superheavy_logistics_extract_export_excel: trigger(
    'trash',
    orderAs((g, p) => once(g, p) ? undefined : 'inert', function* (g, p, t) {
      if (!once(g, p)) return
      return yield* obSearchConfirm({ g, p, t: t! })
    }),
    (g, p, t) => once(g, p) && !!t?.marks.wasRezzed && !!t.marks.byCorp && !g.flags.installTrash,
    turnLimit('Install and rez'),
  ),
  nova_initiumia_catalyst_impetus: {},
  thule_subsea_safety_below: {
    on: {
      steal: function* (g, p) {
        if (g.runner.clicks && g.money(R) >= 2)
          return yield* thulePaymentConfirm({ g, p })
        yield* g.damage(1, 'core', p)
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

const esaDrawConfirm = ask('esa_afontov_eco_insurrectionist', 'confirm-draw',
  ({ g, p }: CardContext) => g.yes(R, msg('Draw 1 card and sabotage 2?'), p),
  function* ({ g }, answer): Flow {
    if (answer) return yield* follow(g.draw(R, 1), esaSabotage, { g })
  })

const pravdivostAdvanceTarget = ask('pravdivost_consulting_political_solutions', 'target-advance',
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Place 1 advancement?'),
    g.installed(C).filter(canAdvance),
    true,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, t): Flow {
    if (t) g.placeAdvancement(t, 1, p)
  })

const obInstallTarget = ask('ob_superheavy_logistics_extract_export_excel', 'target-install',
  ({ g, p, cost }: { g: Game; p: Piece; cost: number }) => g.pick(
    C,
    msg('Choose a card costing {0}', cost),
    g.corp.deck.filter(
      (c) => c.card.type !== 'agenda' && c.card.cost === cost && g.canInstall(c, Infinity),
    ),
    true,
    p,
    { installDiscount: Infinity },
  ),
  function* ({ g }, c): Flow {
    if (c) g.move(c, 'other')
    g.shuffle(C)
    if (c) return yield* follow(g.install(c, undefined, Infinity), obRez, { g, c })
  })

const esaSabotage = after('esa_afontov_eco_insurrectionist', 'sabotage',
  function* ({ g }: { g: Game }): Flow {
    yield* sabotage(g, 2)
  })

const obRez = after('ob_superheavy_logistics_extract_export_excel', 'rez',
  function* ({ g, c }: { g: Game; c: Piece }): Flow {
    if (def(c).additionalRezCost)
      return yield* obCostConfirm({ g, c })
    return yield* follow(g.rez(c, Infinity), obReveal, { g, c })
  })

const obSearchConfirm = ask('ob_superheavy_logistics_extract_export_excel', 'confirm-find-cheaper-card',
  ({ g, p }: { g: Game; p: Piece; t: Piece }) => g.yes(C, msg('Search, install and rez a cheaper card?'), p),
  function* ({ g, p, t }, search): Flow {
    if (!search) return
    stamp(g, p)
    const cost = (t.card.cost ?? 0) - 1
    return yield* obInstallTarget({ g, p, cost })
  })

const obCostConfirm = ask('ob_superheavy_logistics_extract_export_excel', 'confirm-additional-rez-cost',
  ({ g, c }: { g: Game; c: Piece }) => g.yes(C, msg('Pay the additional rez cost?'), c),
  function* ({ g, c }, pay): Flow {
    if (pay) return yield* follow(g.rez(c, 999), obReveal, { g, c })
    return yield* revealIfUnrezzed({ g, c })
  })
const obReveal = after('ob_superheavy_logistics_extract_export_excel', 'reveal-unrezzed', revealIfUnrezzed)
function* revealIfUnrezzed({ g, c }: { g: Game; c: Piece }): Flow {
  if (c.zone === 'installed' && !c.rezzed) g.revealCards(C, [c])
}

const thulePaymentConfirm = ask('thule_subsea_safety_below', 'confirm-avoid-damage',
  ({ g, p }: CardContext) => g.yes(R, msg('Spend 1 click and 2 credits to avoid 1 core damage?'), p),
  function* ({ g, p }, pay): Flow {
    if (pay) yield* g.fund(R, 2, { clicks: 1, reason: 'avoidCore' })
    else yield* g.damage(1, 'core', p)
  })

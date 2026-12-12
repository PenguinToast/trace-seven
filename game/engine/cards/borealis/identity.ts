import { ask, cardRule } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { def } from '../../pieces.ts'
import { orderAs, waiveRezCredits } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  canAdvance,
  first,
  once,
  own,
  stamp,
  trigger,
} from '../shared/characters.ts'
import { charge, identifyMark, placePower, sabotage } from '../shared/events.ts'

const firstCore = { draw: 1, sabotage: 2 }
const eachSteal = { core: 1, credits: 2, clicks: 1 }

export const identityCards: Record<string, Definition> = {
  esa_afontov_eco_insurrectionist: {
    ai: { firstCore },
    ...first(
      'Draw and sabotage',
      'damage',
      function* (g, p) {
        return yield* esaDrawConfirm({ g, p })
      },
      (g) => !!g.flags.coreDamage,
    ),
  },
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
    ai: { eachSteal },
    on: {
      steal: function* (g, p) {
        if (g.runner.clicks >= eachSteal.clicks && g.money(R) >= eachSteal.credits)
          return yield* thulePaymentConfirm({ g, p })
        yield* g.damage(eachSteal.core, 'core', p)
      },
    },
  },
  issuaq_adaptics_sustaining_diversity: {
    mod: { goal: (g, p) => -(p.counters.power || 0) },
    ...trigger(
      'score',
      placePower,
      (g, p, t) => !!t && t.installed !== g.serial && t.marks.lastAdvance !== g.serial,
    ),
  },
  ampere_cybernetics_for_anyone: {},
}

const esaDrawConfirm = ask({ card: 'esa_afontov_eco_insurrectionist', choose: 'draw-and-sabotage' },
  ({ g, p }: CardContext) => g.yes(R, msg('Draw 1 card and sabotage 2?'), p),
  function* ({ g }, answer): Flow {
    if (answer) return yield* esaAfontovEcoInsurrectionistRule.resolve({ g }, g.draw(R, firstCore.draw))
  })

const pravdivostAdvanceTarget = ask({ card: 'pravdivost_consulting_political_solutions', choose: 'card-to-advance' },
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

const obInstallTarget = ask({ card: 'ob_superheavy_logistics_extract_export_excel', choose: 'cheaper-card-to-install' },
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
  function* ({ g }, replacement): Flow {
    if (replacement) g.move(replacement, 'other')
    g.shuffle(C)
    if (replacement) return yield* obSuperheavyLogisticsExtractExportExcelRule.resolve({ action: 'install', g, replacement }, g.install(replacement, undefined, Infinity))
  })

const esaAfontovEcoInsurrectionistRule = cardRule('esa_afontov_eco_insurrectionist', function* ({ g }: { g: Game }): Flow {
    yield* sabotage(g, firstCore.sabotage)
  }, { owns: child => child.draw })

type ObSuperheavyLogisticsExtractExportExcelProgress =
  | { g: Game; replacement: Piece; action: 'install' }
  | { g: Game; replacement: Piece; action: 'rez' }
const obSuperheavyLogisticsExtractExportExcelRule = cardRule('ob_superheavy_logistics_extract_export_excel', function* (state: ObSuperheavyLogisticsExtractExportExcelProgress): Flow {
  switch (state.action) {
    case 'install': {
      const { g, replacement } = state
      if (def(replacement).additionalRezCost)
        return yield* obCostConfirm({ g, replacement })
      return yield* obSuperheavyLogisticsExtractExportExcelRule.resolve({ action: 'rez', g, replacement }, g.rez(replacement, Infinity))
    }
    case 'rez': {
      return yield* revealIfUnrezzed(state)
    }
  }
}, { owns: child => child.install || child.rez })

const obSearchConfirm = ask({ card: 'ob_superheavy_logistics_extract_export_excel', choose: 'search-for-cheaper-card' },
  ({ g, p }: { g: Game; p: Piece; t: Piece }) => g.yes(C, msg('Search, install and rez a cheaper card?'), p),
  function* ({ g, p, t }, search): Flow {
    if (!search) return
    stamp(g, p)
    const cost = (t.card.cost ?? 0) - 1
    return yield* obInstallTarget({ g, p, cost })
  })

const obCostConfirm = ask({ card: 'ob_superheavy_logistics_extract_export_excel', choose: 'pay-additional-rez-cost' },
  ({ g, replacement }: { g: Game; replacement: Piece }) => g.yes(C, msg('Pay the additional rez cost?'), replacement),
  function* ({ g, replacement }, pay): Flow {
    if (pay) return yield* obSuperheavyLogisticsExtractExportExcelRule.resolve({ action: 'rez', g, replacement }, g.rez(replacement, waiveRezCredits))
    return yield* revealIfUnrezzed({ g, replacement })
  })

function* revealIfUnrezzed({ g, replacement }: { g: Game; replacement: Piece }): Flow {
  if (replacement.zone === 'installed' && !replacement.rezzed) g.revealCards(C, [replacement])
}

const thulePaymentConfirm = ask({ card: 'thule_subsea_safety_below', choose: 'pay-to-avoid-core-damage' },
  ({ g, p }: CardContext) => g.yes(R, msg('Spend 1 click and 2 credits to avoid 1 core damage?'), p),
  function* ({ g, p }, pay): Flow {
    if (pay) yield* g.fund(R, eachSteal.credits, { clicks: eachSteal.clicks, reason: 'avoidCore' })
    else yield* g.damage(eachSteal.core, 'core', p)
  })

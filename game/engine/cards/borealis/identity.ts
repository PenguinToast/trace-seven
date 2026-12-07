import { after, follow } from '../../effects.ts'
import { msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { def } from '../../pieces.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Flow, Game, Piece } from '../../api.ts'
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
      return yield* follow(g.yes(R, msg('Draw 1 card and sabotage 2?'), p), esaDraw, { g })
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
      return yield* follow(g.pick(
        C,
        msg('Place 1 advancement?'),
        g.installed(C).filter(canAdvance),
        true,
        p,
        { purpose: 'advance' },
      ), pravdivostAdvance, { g, p })
    }),
    (g) => g.flags.success === 1,
    turnLimit('Free advancement', g => g.flags.success),
  ),
  ob_superheavy_logistics_extract_export_excel: trigger(
    'trash',
    orderAs((g, p) => once(g, p) ? undefined : 'inert', function* (g, p, t) {
      if (!once(g, p)) return
      return yield* follow(g.yes(C, msg('Search, install and rez a cheaper card?'), p), obSearch, { g, p, t: t! })
    }),
    (g, p, t) => once(g, p) && !!t?.marks.wasRezzed && !!t.marks.byCorp && !g.flags.installTrash,
    turnLimit('Install and rez'),
  ),
  nova_initiumia_catalyst_impetus: {},
  thule_subsea_safety_below: {
    on: {
      steal: function* (g, p) {
        if (g.runner.clicks && g.money(R) >= 2)
          return yield* follow(g.yes(R, msg('Spend 1 click and 2 credits to avoid 1 core damage?'), p), thulePayment, { g, p })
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

const esaDraw = after('esa_afontov_eco_insurrectionist', 'draw',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) return yield* follow(g.draw(R, 1), esaSabotage, { g })
  })

const pravdivostAdvance = after('pravdivost_consulting_political_solutions', 'advance',
  function* ({ g, p }: { g: Game; p: Piece }, t: Piece | undefined): Flow {
    if (t) g.placeAdvancement(t, 1, p)
  })

const obInstall = after('ob_superheavy_logistics_extract_export_excel', 'install',
  function* ({ g }: { g: Game }, c: Piece | undefined): Flow {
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
      return yield* follow(g.yes(C, msg('Pay the additional rez cost?'), c), obCost, { g, c })
    return yield* follow(g.rez(c, Infinity), obReveal, { g, c })
  })

const obSearch = after('ob_superheavy_logistics_extract_export_excel', 'find-cheaper-card',
  function* ({ g, p, t }: { g: Game; p: Piece; t: Piece }, search: boolean): Flow {
    if (!search) return
    stamp(g, p)
    const cost = (t.card.cost ?? 0) - 1
    return yield* follow(g.pick(
      C,
      msg('Choose a card costing {0}', cost),
      g.corp.deck.filter(
        (c) => c.card.type !== 'agenda' && c.card.cost === cost && g.canInstall(c, Infinity),
      ),
      true,
      p,
      { installDiscount: Infinity },
    ), obInstall, { g })
  })

const obCost = after('ob_superheavy_logistics_extract_export_excel', 'additional-rez-cost',
  function* ({ g, c }: { g: Game; c: Piece }, pay: boolean): Flow {
    if (pay) return yield* follow(g.rez(c, 999), obReveal, { g, c })
    return yield* revealIfUnrezzed({ g, c })
  })
const obReveal = after('ob_superheavy_logistics_extract_export_excel', 'reveal-unrezzed', revealIfUnrezzed)
function* revealIfUnrezzed({ g, c }: { g: Game; c: Piece }): Flow {
  if (c.zone === 'installed' && !c.rezzed) g.revealCards(C, [c])
}

const thulePayment = after('thule_subsea_safety_below', 'avoid-damage',
  function* ({ g, p }: { g: Game; p: Piece }, pay: boolean): Flow {
    if (pay) yield* g.fund(R, 2, { clicks: 1, reason: 'avoidCore' })
    else yield* g.damage(1, 'core', p)
  })

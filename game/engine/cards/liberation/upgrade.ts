import { publicQuote } from '../shared/abilityDisplay.ts'
import { needCredits } from '../../requirements.ts'
import { needUnused } from '../../activated.ts'
import * as L from '../../logMessages.ts'
import { publicCard } from '../../projection.ts'
import { derez } from '../shared/extras.ts'
import { expend } from '../shared/expend.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, Site } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardAlias, cardName, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { changeRunStrength } from '../shared/ice.ts'
import { orderAs } from '../../api.ts'
import { encounterRez } from '../shared/corpTiming.ts'
import { needThreat, psi } from '../shared/events.ts'
import { accessOrigin } from '../../pieces.ts'
import {
  C,
  ability,
  attacks,
  fromHere,
  chooseGridMove as move,
  ice,
  onStart,
  once,
  own,
  remote,
  server,
  threat,
  used,
} from '../shared/resources.ts'

const boostsAdvancedIce = (source: Piece, target: Piece) => ice(target) && target.server === source.server

const otherRezzedIce = (g: Game, target?: Piece) =>
  g.installed(C).filter(i => ice(i) && i.rezzed && i !== target)

const movedCard: Effect = function* (g, p) {
  return yield* liberationUpgradeMovedCardTarget({ g, p })
}

const installRez: Effect = function* (g, p) {
  return yield* liberationUpgradeInstallRezConfirm({ g, p })
}

const angelique = { kind: 'ambush', cost: 2, base: 2 } as const
const holoCost = 4
const holoCounters = (g: Game) => g.flags.installedHQ ? 2 : 3

const danielaGrip = 2
export const upgradeCards: Record<string, Definition> = {
  vovo_ozetti: {
    ai: { iceRezModifier: { amount: -2 } },
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C,
    mod: { rezCost: (g, p, t) => (t && t.server === p.server && (ice(t) || threat(g) >= 4) ? -2 : 0) },
    when: { turnEnd: own },
    on: { turnEnd: move },
  },
  adrian_seis: {
    ai: { psi: 'accessOnlySource' },
    psi: { match: msg('Skip {0}', cardAlias('Adrian Seis')), differ: msg('Access only {0}', cardAlias('Adrian Seis')), resolve: adrianSeisOnSuccessAfterPsi },
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C,
    when: { turnEnd: own, success: attacks },
    on: {
      turnEnd: move,
      success: psi('adrian_seis'),
    },
  },
  daniela_jorge_inacio: {
    ai: { localGripFee: danielaGrip },
    persistent: { mod: ['stealGrip'] },
    mod: {
      trashGrip: (_g, p, t) => (p === t ? danielaGrip : 0),
      stealGrip: (_g, p, t) => (t && accessOrigin(t) === p.server ? danielaGrip : 0),
    },
  },
  angelique_garza_correa: {
    ai: { optional: angelique },
    ...expend({ effect: msg('Do 1 meat damage') }, (g, p) => g.damage(1, 'meat', p), {
      label: msg('Expend for 1 meat damage'),
      need: g => needThreat(g, 3),
    }),
    when: { access: (_g, p) => p.rezzed },
    access: function* (g, p) {
      if (g.money(C) >= angelique.cost) return yield* angeliquePaymentConfirm({ g, p })
    },
  },
  tucana: {
    interrupted: (_, child) => !child.install,
    persistent: { on: ['steal', 'score'] },
    location: remote,
    when: { score: fromHere, steal: fromHere },
    on: { score: installRez, steal: installRez },
  },
  brasilia_government_grid: {
    strengthReminder: msg('This ice gets +3 strength for the rest of the run.'),
    turnLimits: [turnLimit('Ice boost')],
    when: { rez: (g, p, t) => !!t && ice(t) && attacks(g, p) && once(g, p) },
    on: {
      rez: orderAs((g, _p, t) => otherRezzedIce(g, t).length ? undefined : 'unavailable', function* (g, p, t) {
        return yield* brasiliaGovernmentGridOnRezTarget({ g, p, t })
      }),
    },
  },
  the_holo_man: {
    ai: { bonusOutsideHQ: true },
    turnLimits: [turnLimit('Place advancement counters')],
    ...onStart(move),
    abilities: ability(
      publicQuote(g => ({
        effect: msg('Place {0} advancement counters', holoCounters(g)),
        cost: msg('{0}₡', holoCost),
        detail: msg('Choose a card in this server’s root or protecting it.'),
      })),
      function* (g, p) {
        const site = server(g, p)!
        return yield* theHoloManAbilitiesTarget({ g, p, site })
      },
      1,
      (g, p) => needUnused(g, p) ?? needCredits(holoCost, g.money(C)),
    ),
  },
  isaac_liberdade: {
    ...encounterRez('root', (_g, ice) => !!ice.counters.advancement,
      ({ game, window }) => window === 'end-window' && game.active === C),
    boostsAdvancedIce,
    mod: { strength: (_g, p, t) => (t && boostsAdvancedIce(p, t) && t.counters.advancement ? 2 : 0) },
    when: { turnEnd: own, moveGrid: (_g, p, t) => p === t },
    on: { turnEnd: move, moveGrid: movedCard },
  },
}

const liberationUpgradeMovedCardTarget = ask({ card: 'isaac_liberdade', choose: 'ice-to-advance' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Place a first advancement counter?'),
    server(g, p)?.ice.filter((t) => !t.counters.advancement) || [],
    true,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const liberationUpgradeInstallRezConfirm = ask({ card: 'tucana', choose: 'search-rd-for-ice' },
  ({ g, p }: CardContext) => g.yes(C, msg('Search R&D for ice to install and rez?'), p),
  function* ({ g }, answer): Flow {
    if (!answer) return
    return yield* liberationUpgradeInstallRezTarget({ g })
  })

function* adrianSeisOnSuccessAfterPsi({ g, p }: CardContext, answer: boolean): Flow {
  if (answer) {
    g.run!.flags.onlyAccess = 1
    g.run!.flags['only:' + p.uid] = 1
  } else g.run!.flags['skip:' + p.uid] = 1
}

const angeliqueGarzaCorreaRule = cardRule('angelique_garza_correa', ({ g, p }: CardContext) => g.damage(angelique.base, 'meat', p), child => child.paying)

const brasiliaGovernmentGridOnRezTarget = ask({ card: 'brasilia_government_grid', choose: 'derez-to-strengthen-ice' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => g.pick(
    C,
    msg('Derez another ice to give {0} +3 strength for this run?', cardName(t!)),
    otherRezzedIce(g, t),
    true,
    p,
    { verb: 'Derez', declineLabel: 'Skip boost' },
  ),
  function* ({ g, p, t }, q): Flow {
    if (q && t) {
      used(g, p)
      return yield* brasiliaGovernmentGridRule.resolve({ g, p, t }, derez(g, q, p))
    }
  })

const theHoloManAbilitiesTarget = ask({ card: 'the_holo_man', choose: 'card-to-advance' },
  ({ g, site }: { g: Game; p: Piece; site: Site }) => g.pick(
    C,
    msg('Place advancement counters'),
    [...site.ice, ...site.root],
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      used(g, p)
      return yield* theHoloManRule.resolve({ g, p, q }, g.fund(C, holoCost))
    }
  })

const liberationUpgradeInstallRezTarget = ask({ card: 'tucana', choose: 'install-and-rez-ice' },
  ({ g }: { g: Game }) => g.pick(C, msg('Choose ice'), g.corp.deck.filter(ice), true),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'other')
    g.shuffle(C)
    if (!q) return
    yield* g.installAndRez(q, 3)
  })

const brasiliaGovernmentGridRule = cardRule('brasilia_government_grid', function* ({ g, p, t }: { g: Game; p: Piece; t: Piece }): Flow {
    changeRunStrength(g, p, t, 3)
    if (publicCard(t)) g.log(L.line('corp', 'ice', L.text('{card} gains {n} strength this run',
      { card: L.card(t), n: 3 }), publicCard(p) && L.card(p)))
  }, child => child.event === 'derez')

const theHoloManRule = cardRule('the_holo_man', function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    g.placeAdvancement(q, holoCounters(g), p)
  }, child => child.pays(C, undefined, holoCost))

const angeliquePaymentConfirm = ask({ card: 'angelique_garza_correa', choose: 'pay-to-deal-meat-damage' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('Pay 2₡ to do 2 meat damage?'), yes: msg('Pay {0}₡', angelique.cost), no: msg('Skip damage'),
  }, p, 'optional'),
  function* (
    { g, p }, accepted,
  ): Flow {
    if (accepted) return yield* angeliqueGarzaCorreaRule.resolve({ g, p }, g.fund(C, angelique.cost))
  })

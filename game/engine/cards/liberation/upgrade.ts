import type { CardContext, Site } from '../../api.ts'
import { ask, after, follow, result } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { runChoice } from '../../persistentChoices.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { encounterRez } from '../shared/corpTiming.ts'
import { psi } from '../shared/events.ts'
import { accessOrigin } from '../../pieces.ts'
import {
  C,
  ability,
  attacks,
  fromHere,
  ice,
  moveGrid,
  onStart,
  once,
  own,
  remote,
  server,
  threat,
  used,
} from '../shared/resources.ts'

const boostsAdvancedIce = (source: Piece, target: Piece) => ice(target) && target.server === source.server

const move: Effect = orderAs(g => g.observes('moveGrid') ? undefined : 'moveGrid', function* (g, p) {
  yield* moveGrid(g, p)
})

const otherRezzedIce = (g: Game, target?: Piece) =>
  g.installed(C).filter(i => ice(i) && i.rezzed && i !== target)

const movedCard: Effect = function* (g, p) {
  return yield* liberationUpgradeMovedCardTarget({ g, p })
}

const installRez: Effect = function* (g, p) {
  return yield* liberationUpgradeInstallRezConfirm({ g, p })
}

export const upgradeCards: Record<string, Definition> = {
  vovo_ozetti: {
    ai: { iceRezModifier: { amount: -2 } },
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C,
    mod: { rezCost: (g, p, t) => (t && t.server === p.server && (ice(t) || threat(g) >= 4) ? -2 : 0) },
    when: { turnEnd: own },
    on: { turnEnd: move },
  },
  adrian_seis: {
    smartRez: ({ game, window }) => window === 'end-window' && game.active === C,
    when: { turnEnd: own, success: attacks },
    on: {
      turnEnd: move,
      success: psi('adrian_seis', { match: msg('Skip Adrian Seis'), differ: msg('Access only Adrian Seis') }, adrianSeisOnSuccessAfterPsi),
    },
  },
  daniela_jorge_inacio: {
    persistent: { mod: ['stealGrip'] },
    mod: {
      trashGrip: (_g, p, t) => (p === t ? 2 : 0),
      stealGrip: (_g, p, t) => (t && accessOrigin(t) === p.server ? 2 : 0),
    },
  },
  angelique_garza_correa: {
    handAbilities: (g, p, s) =>
      s === C && threat(g) >= 3 && g.corp.clicks > 0 && g.money(C) >= 1
        ? [
            {
              kind: 'expend',
              card: p.uid,
              id: p.id,
              ...labeled(msg('Expend for 1 meat damage')),
              exec: function* () {
                return yield* follow(g.fund(C, 1, { clicks: 1, reason: 'expend' }), angeliqueGarzaCorreaHandAbilitiesExecAfterFund, { g, p })
              },
            },
          ]
        : [],
    when: { access: (_g, p) => p.rezzed },
    access: function* (g, p) {
      if (g.money(C) >= 2) return yield* angeliquePaymentConfirm({ g, p })
    },
  },
  tucana: {
    persistent: { on: ['steal', 'score'] },
    location: remote,
    when: { score: fromHere, steal: fromHere },
    on: { score: installRez, steal: installRez },
  },
  brasilia_government_grid: {
    turnLimits: [turnLimit('Ice boost')],
    when: { rez: (g, p, t) => !!t && ice(t) && attacks(g, p) && once(g, p) },
    on: {
      rez: orderAs((g, _p, t) => otherRezzedIce(g, t).length ? undefined : 'unavailable', function* (g, p, t) {
        return yield* brasiliaGovernmentGridOnRezTarget({ g, p, t })
      }),
    },
  },
  the_holo_man: {
    turnLimits: [turnLimit('Place advancement counters')],
    ...onStart(move),
    abilities: ability(
      'Spend 1 click and 4 credits for advancement counters',
      function* (g, p) {
        const site = server(g, p)!
        return yield* theHoloManAbilitiesTarget({ g, p, site })
      },
      1,
      (g, p) => once(g, p) && g.money(C) >= 4,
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

const liberationUpgradeMovedCardTarget = ask({ card: 'isaac_liberdade', choose: 'ice-to-advance', amount: 1 },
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

const angeliqueGarzaCorreaHandAbilitiesExecAfterFund = after({ card: 'angelique_garza_correa', do: 'reveal-and-trash' },
  function* ({ g, p }: CardContext): Flow {
    g.revealCards(C, [p])
    return yield* follow(g.trash(p, true), angeliqueGarzaCorreaHandAbilitiesExecAfterTrash, { g, p })
  })

const brasiliaGovernmentGridOnRezTarget = ask({ card: 'brasilia_government_grid', choose: 'derez-to-strengthen-ice' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => g.pick(
    C,
    msg('Derez another ice to give {0} +3 strength for this run?', cardName(t!.card.title)),
    otherRezzedIce(g, t),
    true,
    p,
    { verb: 'Derez', declineLabel: 'Skip boost' },
  ),
  function* ({ g, p, t }, q): Flow {
    if (q && t) {
      used(g, p)
      q.rezzed = false
      return yield* follow(g.emit('derez', q), brasiliaGovernmentGridOnRezAfterEmit, { g, p, t })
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
      return yield* follow(g.fund(C, 4), theHoloManAbilitiesAfterFund, { g, p, q })
    }
  })

const liberationUpgradeInstallRezTarget = ask({ card: 'tucana', choose: 'install-and-rez-ice', discount: 3 },
  ({ g }: { g: Game }) => g.pick(C, msg('Choose ice'), g.corp.deck.filter(ice), true),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'other')
    g.shuffle(C)
    if (!q) return
    yield* g.installAndRez(q, 3)
  })

const angeliqueGarzaCorreaHandAbilitiesExecAfterTrash = result({ card: 'angelique_garza_correa', do: 'deal-damage', damageType: 'meat', amount: 1 })

const brasiliaGovernmentGridOnRezAfterEmit = after({ card: 'brasilia_government_grid', do: 'strengthen-ice-for-run', amount: 3 },
  function* ({ g, p, t }: { g: Game; p: Piece; t: Piece }): Flow {
    const key = 'strength:' + t.uid
    g.run!.flags[key] = (g.run!.flags[key] ?? 0) + 3
    runChoice(g, p, { card: t, rule: 'strengthen' })
  })

const theHoloManAbilitiesAfterFund = after({ card: 'the_holo_man', do: 'place-advancements' },
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    g.placeAdvancement(q, g.flags.installedHQ ? 2 : 3, p)
  })

const angeliquePaymentConfirm = ask({ card: 'angelique_garza_correa', choose: 'pay-to-deal-meat-damage' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('Pay 2₡ to do 2 meat damage?'), yes: msg('Pay {0}₡', 2), no: msg('Skip damage'),
  }, p),
  function* (
    { g, p }, accepted,
  ): Flow {
    if (accepted) return yield* follow(g.fund(C, 2), angeliqueDamage, { g, p })
  })

const angeliqueDamage = result({ card: 'angelique_garza_correa', do: 'deal-damage', damageType: 'meat', amount: 2 })

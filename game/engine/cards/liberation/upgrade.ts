import { after, follow } from '../../effects.ts'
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
  return yield* follow(g.pick(
    C,
    msg('Place a first advancement counter?'),
    server(g, p)?.ice.filter((t) => !t.counters.advancement) || [],
    true,
    p,
    { purpose: 'advance' },
  ), liberationUpgradeMovedCardAfterPick, { g, p })
}

const installRez: Effect = function* (g, p) {
  return yield* follow(g.yes(C, msg('Search R&D for ice to install and rez?'), p), liberationUpgradeInstallRezAfterYes, { g })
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
      success: function* (g, p) {
        return yield* follow(psi(g, p, { match: msg('Skip Adrian Seis'), differ: msg('Access only Adrian Seis') }), adrianSeisOnSuccessAfterPsi, { g, p })
      },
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
      if (g.money(C) >= 2) return yield* follow(g.yes(C, {
        prompt: msg('Pay 2₡ to do 2 meat damage?'), yes: msg('Pay {0}₡', 2), no: msg('Skip damage'),
      }, p), angeliquePayment, { g, p })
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
        return yield* follow(g.pick(
          C,
          msg('Derez another ice to give {0} +3 strength for this run?', cardName(t!.card.title)),
          otherRezzedIce(g, t),
          true,
          p,
          { verb: 'Derez', declineLabel: 'Skip boost' },
        ), brasiliaGovernmentGridOnRezAfterPick, { g, p, t })
      }),
    },
  },
  the_holo_man: {
    turnLimits: [turnLimit('Place advancement counters')],
    ...onStart(move),
    abilities: ability(
      'Spend 1 click and 4 credits for advancement counters',
      function* (g, p) {
        const s = server(g, p)!
        return yield* follow(g.pick(
          C,
          msg('Place advancement counters'),
          [...s.ice, ...s.root],
          false,
          undefined,
          { purpose: 'advance' },
        ), theHoloManAbilitiesAfterPick, { g, p })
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

const liberationUpgradeMovedCardAfterPick = after('liberation-upgrade', 'moved-card-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const liberationUpgradeInstallRezAfterYes = after('liberation-upgrade', 'install-rez-after-yes',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (!answer) return
    return yield* follow(g.pick(C, msg('Choose ice'), g.corp.deck.filter(ice), true), liberationUpgradeInstallRezAfterPick, { g })
  })

const adrianSeisOnSuccessAfterPsi = after('adrian_seis', 'on-success-after-psi',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      g.run!.flags.onlyAccess = 1
      g.run!.flags['only:' + p.uid] = 1
    } else g.run!.flags['skip:' + p.uid] = 1
  })

const angeliqueGarzaCorreaHandAbilitiesExecAfterFund = after('angelique_garza_correa', 'hand-abilities-exec-after-fund',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.revealCards(C, [p])
    return yield* follow(g.trash(p, true), angeliqueGarzaCorreaHandAbilitiesExecAfterTrash, { g, p })
  })

const brasiliaGovernmentGridOnRezAfterPick = after('brasilia_government_grid', 'on-rez-after-pick',
  function* ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }, q: Piece | undefined): Flow {
    if (q && t) {
      used(g, p)
      q.rezzed = false
      return yield* follow(g.emit('derez', q), brasiliaGovernmentGridOnRezAfterEmit, { g, p, t })
    }
  })

const theHoloManAbilitiesAfterPick = after('the_holo_man', 'abilities-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      used(g, p)
      return yield* follow(g.fund(C, 4), theHoloManAbilitiesAfterFund, { g, p, q })
    }
  })

const liberationUpgradeInstallRezAfterPick = after('liberation-upgrade', 'install-rez-after-pick',
  function* ({ g }: { g: Game }, q: Piece | undefined): Flow {
    if (q) g.move(q, 'other')
    g.shuffle(C)
    if (!q) return
    yield* g.installAndRez(q, 3)
  })

const angeliqueGarzaCorreaHandAbilitiesExecAfterTrash = after('angelique_garza_correa', 'hand-abilities-exec-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.damage(1, 'meat', p)
  })

const brasiliaGovernmentGridOnRezAfterEmit = after('brasilia_government_grid', 'on-rez-after-emit',
  function* ({ g, p, t }: { g: Game; p: Piece; t: Piece }): Flow {
    const key = 'strength:' + t.uid
    g.run!.flags[key] = (g.run!.flags[key] ?? 0) + 3
    runChoice(g, p, { card: t, effect: msg('This ice gets +3 strength for the rest of the run.') })
  })

const theHoloManAbilitiesAfterFund = after('the_holo_man', 'abilities-after-fund',
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    g.placeAdvancement(q, g.flags.installedHQ ? 2 : 3, p)
  })

const angeliquePayment = after('angelique_garza_correa', 'accessPayment', function* (
  { g, p }: { g: Game; p: Piece }, accepted: boolean,
): Flow {
  if (accepted) return yield* follow(g.fund(C, 2), angeliqueDamage, { g, p })
})

const angeliqueDamage = after('angelique_garza_correa', 'accessDamage', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  yield* g.damage(2, 'meat', p)
})

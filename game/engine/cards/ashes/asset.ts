import { choiceLabels } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import { labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { addCounters } from '../shared/counters.ts'
import { termsOffer } from '../../actionTerms.ts'
import { income, trashSelf } from '../shared/abilityRules.ts'
import { drawMode, defineModes, firstMode } from '../shared/events.ts'
import { encounterRez } from '../shared/corpTiming.ts'
import { click } from '../shared/gateway.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  ability,
  adv,
  atStart,
  gain,
  ice,
  install,
  mayDraw,
  once,
  own,
  paidTrap,
  power,
  runnerTrash,
} from '../shared/assets.ts'

const runnerHasFaction = (g: Game) => !g.runner.identity.card.faction.startsWith('neutral')
const pranaDamage = (p: Piece) => p.counters.power || 0

const overwriter = { kind: 'ambush', base: 0, cost: 3, installedOnly: true, perAdvancement: true, core: true } as const

const wallToWallIncome = income(C, 1)
const wallToWallModes = defineModes('wall_to_wall', 'turnStart', (g, p) => ({
  draw: drawMode(g, C, 1),
  gain: { ...termsOffer(wallToWallIncome.terms), effect: function* () { wallToWallIncome.apply(g) } },
  ...(ice(g).length && {
    advance: {
      during: child => child.choice === 'ice-to-advance',
      ...labeled(msg('Place 1 advancement on ice')),
      effect: function* () {
        return yield* wallToWallAdvanceTarget({ g, p })
      },
    },
  }),
  return: { ...labeled(choiceLabels.wall_to_wall.return), effect: function* () { g.move(p, 'hand') } },
}), {
  first: count => count === 1 ? msg('Another asset is rezzed. Choose one effect.') : msg('Choose up to 3 different effects'),
  optional: count => count > 1,
})

const firstWallMode = firstMode((g, p) => g.activeCards(C).some(t => t.card.type === 'asset' && t !== p) ? 1 : 3)

const calvinDraw = 2
export const assetCards: Record<string, Definition> = {
  calvin_b4l3y: {
    ai: { optionalDraw: calvinDraw, clickDraw: calvinDraw },
    turnLimits: [turnLimit('Draw 2')],
    abilities: click(
      'Draw 2',
      msg('Draw {0}', 2),
      function* (g) {
        yield* g.draw(C, calvinDraw)
      },
      once,
    ),
    trash: runnerTrash(function* (g, p) {
      return yield* calvinDrawConfirm({ g, p })
    }),
  },
  nanoetching_matrix: {
    turnLimits: [turnLimit('Gain 2 credits')],
    abilities: click('Gain 2 credits', msg('Gain {0}₡', 2), gain(2), once),
    trash: runnerTrash(function* (g, p) {
      return yield* nanoetchingGainCreditsConfirm({ g, p })
    }),
  },
  public_health_portal: {
    ...atStart(orderAs('revealRD', function* (g) {
      g.revealCards(C, g.corp.deck.slice(0, 1))
      g.gain(C, 2)
    })),
    ai: { deferredIncome: true, rdTop: 'look' },
  },
  storgotic_resonator: {
    turnLimits: [turnLimit('Power gain', g => g.flags.firstFactionTrash, runnerHasFaction)],
    oncePerTrash: true,
    when: {
      trash: (g, p, t) =>
        t?.marks.trashBatch === g.flags.firstFactionTrash &&
        runnerHasFaction(g) &&
        t?.card.faction === g.runner.identity.card.faction &&
        !!t.marks.byCorp,
    },
    on: { trash: power },
    abilities: ability(
      'Spend 1 power · 1 net damage',
      msg('Net damage'),
      1,
      function* (g, p) {
        addCounters(g, p, 'power', -1)
        yield* g.damage(1, 'net', p)
      },
      (g, p) => p.counters.power > 0,
    ),
  },
  daily_quest: {
    canRez: (g) => own(g) && !!g.flags.actionPhase,
    when: {
      success: (g, p) => g.run!.server === p.server,
      turnStart: (g, p) => own(g) && !g.flags['lastSuccess:' + p.server],
    },
    on: {
      success: orderAs('fixed', function* (g) {
        g.gain(R, 2)
      }),
      turnStart: gain(3),
    },
  },
  tiered_subscription: {
    turnLimits: [turnLimit('First run credit', g => g.flags.runs)],
    smartRez: ({ game, window }) => own(game) && window === 'end-window',
    when: { runStart: (g) => g.flags.runs === 1 },
    on: { runStart: gain(1) },
  },
  roughneck_repair_squad: {
    abilities: ability('Gain 6 and remove bad publicity', msg('Gain {0}', 6), 3, function* (g, p) {
      g.gain(C, 6)
      if (g.corp.badPub) return yield* removeBadPublicityConfirm({ g, p })
    }),
  },
  csr_campaign: {
    ai: { optionalStartDraw: true },
    ...atStart(mayDraw),
    orderText: { turnStart: msg('You may draw 1 card.') },
  },
  bass_ch1r180g4: {
    abilities: ability('Trash · gain 2 clicks', msg('Trash'), 1, function* (g, p) {
      return yield* bassCh1r180g4Rule.resolve({ g, p }, g.trash(p))
    }),
  },
  cerebral_overwriter: {
    ai: { accessDamage: overwriter, optional: overwriter },
    advanceable: true,
    when: { access: (g, p) => p.zone === 'installed' && (adv(p) > 0 || g.manualTiming(C)) },
    access: paidTrap('cerebral_overwriter', overwriter.cost),
    ambush: function* (g, p) {
      yield* g.damage(adv(p), 'core', p)
    },
  },
  vaporframe_fabricator: {
    turnLimits: [turnLimit('Free install')],
    abilities: click(
      'Install from HQ ignoring costs',
      msg('Install'),
      function* (g, p) {
        yield* install(g, p, Infinity, false, false)
      },
      (g, p) => once(g, p) && g.corp.hand.some((t) => g.canInstall(t, Infinity)),
    ),
    trash: runnerTrash(function* (g, p) {
      return yield* vaporframeChooseServerTarget({ g, p })
    }),
  },
  prana_condenser: {
    ...encounterRez('remote', (g, ice) => ice.rezzed && g.subs(ice).some(({ effect: { subEffect: hit } }) =>
      (!!hit?.damage && !hit.core) || (!!hit?.damagePerTag && g.runner.tags > 0))),
    when: { beforeDamage: (g) => g.flags['damage:net'] > 0 },
    on: {
      beforeDamage: function* (g, p) {
        if ((g.flags['damage:net'] ?? 0) <= 0) return
        return yield* pranaPreventConfirm({ g, p })
      },
    },
    abilities: ability((_g, p) => ({
      effect: msg('Deal {0} net damage', pranaDamage(p)), cost: trashSelf.cost,
    }), msg('Trash'), 2, function* (g, p) {
      const amount = pranaDamage(p)
      return yield* pranaCondenserRule.resolve({ g, p, amount }, trashSelf.pay(g, p))
    }),
  },
  wall_to_wall: {
    modes: wallToWallModes,
    ...atStart(firstWallMode),
  },
}

const calvinDrawConfirm = ask({ card: 'calvin_b4l3y', choose: 'draw-cards' },
  ({ g, p }: CardContext) => g.yes(C, msg('Draw {0} cards?', 2), p, 'draw'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.draw(C, calvinDraw)
  })

const nanoetchingGainCreditsConfirm = ask({ card: 'nanoetching_matrix', choose: 'gain-credits' },
  ({ g, p }: CardContext) => g.yes(C, msg('Gain 2 credits?'), p),
  function* ({ g }, answer): Flow {
    if (answer) g.gain(C, 2)
  })

const bassCh1r180g4Rule = cardRule('bass_ch1r180g4', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  g.changeClicks('corp', 2, p)
}, { owns: child => child.trash })

const vaporframeChooseServerTarget = ask({ card: 'vaporframe_fabricator', choose: 'free-install-from-hq' },
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Install from HQ ignoring costs?'),
    g.corp.hand.filter((t) => g.canInstall(t, Infinity)),
    true,
    p,
    { installDiscount: Infinity },
  ),
  function* ({ g, p }, t): Flow {
    if (!t) return
    const locations = g.destinations(t).filter((s) => t.card.type === 'ice' || s.id !== p.server)
    if (locations.length)
      return yield* vaporframeInstallServer({ g, p, t })
  })

const pranaCondenserRule = cardRule('prana_condenser', function* ({ g, p, amount }: { g: Game; p: Piece; amount: number }): Flow {
  yield* g.damage(amount, 'net', p)
}, { owns: child => child.trash })

const wallToWallAdvanceTarget = ask({ card: 'wall_to_wall', choose: 'ice-to-advance' },
  ({ g, p }: CardContext) => g.pick(C, msg('Place an advancement on ice'), ice(g), false, p, { purpose: 'advance' }),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const removeBadPublicityConfirm = ask({ card: 'roughneck_repair_squad', choose: 'remove-bad-publicity' },
  ({ g, p }: CardContext) => g.yes(C, msg('Remove 1 bad publicity?'), p),
  function* ({ g }, accepted): Flow {
    if (accepted) g.removeBadPublicity(1)
  })

const pranaPreventConfirm = ask({ card: 'prana_condenser', choose: 'prevent-net-damage' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('Prevent {0} to gain {1}₡ and add {2} power counter?', 1, 3, 1),
    yes: msg('Prevent {0}', 1), no: msg('Decline'),
  }, p),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    g.flags['damage:net']--
    addCounters(g, p, 'power')
    g.gain(C, 3)
  })

const vaporframeInstallServer = ask({ card: 'vaporframe_fabricator', choose: 'install-server' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => {
    const locations = g.destinations(t).filter((s) => t.card.type === 'ice' || s.id !== p.server)
    return g.installDestination(t, msg('Choose a server'), locations, Infinity)
  },
  function* ({ g, t }, destination): Flow {
    yield* g.install(t, destination, Infinity)
  })

import { publicQuote } from '../shared/abilityDisplay.ts'
import { needUnused } from '../../activated.ts'
import { choiceLabels } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import { joinMessages, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { addCounters } from '../shared/counters.ts'
import { clickAmount, preventDamage, termsOffer } from '../../actionTerms.ts'
import { drawCards, income, spendCounters, trashSelf } from '../shared/abilityRules.ts'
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
  counterAbility,
  gain,
  ice,
  install,
  mayDraw,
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

const calvinDraw = drawCards(C, 2)
const nanoetching = income(C, 2)
const roughneck = income(C, 6)
const publicity = 1
const bassClicks = 2
const resonatorDamage = 1
export const assetCards: Record<string, Definition> = {
  calvin_b4l3y: {
    ai: { optionalDraw: calvinDraw.amount, clickDraw: calvinDraw.amount },
    turnLimits: [turnLimit('Draw 2')],
    abilities: click(calvinDraw.terms, msg('Draw {0}', calvinDraw.amount), calvinDraw.apply, needUnused),
    trash: runnerTrash(function* (g, p) {
      return yield* calvinDrawConfirm({ g, p })
    }),
  },
  nanoetching_matrix: {
    turnLimits: [turnLimit('Gain 2 credits')],
    abilities: click(nanoetching.terms, nanoetching.terms.effect, gain(nanoetching.amount), needUnused),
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
    abilities: counterAbility(spendCounters('power', 1), {
      terms: { effect: msg('Deal {0} net damage', resonatorDamage) },
      apply: (g, p) => g.damage(resonatorDamage, 'net', p),
    }, msg('Net damage'), 1),
  },
  daily_quest: {
    rezRestriction: g => own(g) && g.flags.actionPhase ? undefined : msg('Only during your action phase.'),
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
    abilities: ability(
      publicQuote(g => ({ ...roughneck.terms, detail: g.corp.badPub ? msg('You may remove {0} bad publicity.', publicity) : undefined })),
      roughneck.terms.effect, 3, function* (g, p) {
        roughneck.apply(g)
        if (g.corp.badPub) return yield* removeBadPublicityConfirm({ g, p })
      },
    ),
  },
  csr_campaign: {
    ai: { optionalStartDraw: true },
    ...atStart(mayDraw),
    orderText: { turnStart: msg('You may draw 1 card.') },
  },
  bass_ch1r180g4: {
    abilities: ability({ effect: msg('Gain {0}', clickAmount(bassClicks)), cost: trashSelf.cost }, msg('Trash'), 1, function* (g, p) {
      return yield* bassCh1r180g4Rule.resolve({ g, p }, trashSelf.pay(g, p))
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
      msg('Install from HQ ignoring costs'),
      msg('Install'),
      function* (g, p) {
        yield* install(g, p, Infinity, false, false)
      },
      (g, p) => needUnused(g, p) ?? (g.corp.hand.some(t => g.canInstall(t, Infinity)) ? undefined : msg('No card can be installed now')),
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
    abilities: ability(publicQuote((_g, p) => ({
      effect: msg('Deal {0} net damage', pranaDamage(p)), cost: trashSelf.cost,
    })), msg('Trash'), 2, function* (g, p) {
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
  ({ g, p }: CardContext) => g.yes(C, msg('Draw {0} cards?', calvinDraw.amount), p, 'draw'),
  function* ({ g }, answer): Flow {
    if (answer) yield* calvinDraw.apply(g)
  })

const nanoetchingGainCreditsConfirm = ask({ card: 'nanoetching_matrix', choose: 'gain-credits' },
  ({ g, p }: CardContext) => g.yes(C, msg('Gain 2 credits?'), p),
  function* ({ g }, answer): Flow {
    if (answer) nanoetching.apply(g)
  })

const bassCh1r180g4Rule = cardRule('bass_ch1r180g4', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  g.changeClicks(C, bassClicks, p)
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
    const locations = g.destinations(t).filter((s) => 'hostUid' in s || t.card.type === 'ice' || s.id !== p.server)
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
  ({ g, p }: CardContext) => g.yes(C, msg('Remove {0} bad publicity?', publicity), p),
  function* ({ g }, accepted): Flow {
    if (accepted) g.removeBadPublicity(publicity)
  })

const pranaCredits = 3
const pranaPrevention = preventDamage(1, { gain: joinMessages([msg('Gain {0}₡', pranaCredits), msg('{0} power', '+1')]) })
const pranaPreventConfirm = ask({ card: 'prana_condenser', choose: 'prevent-net-damage' },
  ({ g, p }: CardContext) => g.yes(C, {
    prompt: msg('Prevent {0} to gain {1}₡ and add {2} power counter?', 1, pranaCredits, 1),
    yes: pranaPrevention.effect, yesTerms: pranaPrevention, no: msg('Decline'),
  }, p),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    g.flags['damage:net']--
    addCounters(g, p, 'power')
    g.gain(C, pranaCredits)
  })

const vaporframeInstallServer = ask({ card: 'vaporframe_fabricator', choose: 'install-server' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => {
    const locations = g.destinations(t).filter((s) => 'hostUid' in s || t.card.type === 'ice' || s.id !== p.server)
    return g.installDestination(t, msg('Choose a server'), locations, Infinity)
  },
  function* ({ g, t }, destination): Flow {
    yield* g.install(t, destination, Infinity)
  })

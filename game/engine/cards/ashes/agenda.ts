import { activated, needUnused, needRun } from '../../activated.ts'
import { clickAmount, termsOffer } from '../../actionTerms.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { canAdvance, def, printed } from '../../pieces.ts'
import { iceAbilityLock } from '../../persistentChoices.ts'
import { approachServers } from '../../approach.ts'
import { purge } from '../../purge.ts'
import { duringRun, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece, Site } from '../../api.ts'
import { addCounters, setCounters } from '../shared/counters.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { advance, agendaGainOrder, agendaLimit, agendaTarget, all, both, count, forfeit, free, installRez, isCorp, once, paid, scoreCredits } from '../shared/extras.ts'

const programs = (g: Game) => g.rig.filter((t) => printed(t)?.type === 'program')
const otherQualifier = (g: Game, p: Piece) =>
  [...g.corp.scored, ...g.runner.scored].some(t => t !== p && t.id === 'megaprix_qualifier')

const replacements = (g: Game, p: Piece) =>
  g.corp.hand.filter((t) => {
    if (t.card.type === 'operation' || (p.card.type === 'ice') !== (t.card.type === 'ice')) return false
    if (!g.installServers(t).some((s) => s.id === p.server)) return false
    const others = g.servers.find((s) => s.id === p.server)!.root.filter((u) => u !== p)
    if (t.card.type === 'asset' || t.card.type === 'agenda')
      return !others.some((c) => c.card.type === 'asset' || c.card.type === 'agenda')
    return !t.card.subtypes.includes('region') || !others.some((c) => c.card.subtypes.includes('region'))
  })

const swappable = (g: Game) =>
  g.installed('corp').filter((t) => t.server === g.run?.server && replacements(g, t).length)

const sting = { base: 1, perCorpCopy: true } as const
const bellonaFee = 5

const sandbox = { firstGain: 4 }

const lostClicks = 2
const falseLeadOffer = termsOffer({
  cost: msg('Forfeit this agenda'),
  effect: msg('The Runner loses {0} if they have at least {1} left', clickAmount(lostClicks), lostClicks),
})

export const agendaCards: Record<string, Definition> = {
  architect_deployment_test: {
    interrupted: (_, child) => !child.install,
    score: function* (g, p) {
      const top = g.corp.deck.slice(0, 5)
      g.lookAtTop('corp', top, { publicCount: true, text: L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(top, ' / ')) })
      return yield* architectInstallFreeTarget({ g, p })
    },
  },
  project_yagi_uda: {
    overadvanceBenefit: true,
    smartStop: ({ window }) => window === 'approach-ice' || window === 'approach-server',
    smartBluff: (g, p, window) =>
      (window === 'approach-ice' || window === 'approach-server') && duringRun(g) &&
      p.counters.agenda > 0 && !!g.corp.hand.length &&
      g.servers.some(s => s.id === g.run!.server && (s.root.length || s.ice.length)),

    score: orderAs((_g, p) => p.marks.advanced > 3 ? 'fixed' : 'inert', function* (g, p) {
      setCounters(g, p, 'agenda', Math.max(0, p.marks.advanced - 3))
    }),
    abilities: paid(
      { effect: msg('Swap 1 card from HQ with 1 card in the root of or protecting the attacked server'),
        detail: msg('The Runner may jack out'), cue: 'move' },
      msg('Swap'),
      function* (g, p) {
        const site = g.servers.find(s => s.id === g.run!.server)!
        return yield* yagiChooseReplacementTarget({ g, p, site })
      },
      g => needRun(g) ?? (swappable(g).length ? undefined : msg('No legal swap with HQ.')),
    ),
  },
  sting: {
    ai: { stealDamage: sting, scoreDamage: { base: sting.base, perRunnerCopy: true } },
    ...both(function* (g, p) {
      const copies = g[isCorp(g, p) ? 'runner' : 'corp'].scored.filter(t => t.id === p.id).length
      yield* g.damage(sting.base + copies, 'net', p)
    }),
  },
  remastered_edition: {
    smartStop: (ctx) => {
      const { game: g, window } = ctx
      if (corpTiming.beforeDraw(ctx)) return corpTiming.earlyAdvance(g)
      if (window === 'approach-ice' && g.run?.ice?.rezzed) {
        const ice = g.run.ice
        return canAdvance(ice) || (!ice.counters.advancement &&
          g.activeCards('corp').some(t => def(t).boostsAdvancedIce?.(t, ice)))
      }
      return (
        window === 'approach-server' && g.servers.some((s) => s.id === g.run?.server && s.root.length > 0)
      )
    },

    score: count(1),
    abilities: paid({ effect: msg('Place 1 advancement counter on an installed card') }, msg('Place {0}', 1), advance(1), agendaTarget(g => all(g).length > 0, msg('No eligible installed card'))),
  },
  divested_trust: {
    declineRest: { timing: 'steal' },
    scoreEffect: 'corp',
    on: {
      steal: orderAs((g, _p, t) => t && g.runner.scored.includes(t) ? undefined : 'unavailable', function* (g, p, t) {
        if (!t || !isCorp(g, p) || !g.runner.scored.includes(t)) return
        return yield* divestTrustConfirm({ g, p, t })
      }),
    },
  },
  sds_drone_deployment: {
    ai: { stealCost: { trashProgram: true } },
    canSteal: (g) => programs(g).length > 0,
    stealLabel: msg('trash 1 installed program'),
    beforeSteal: function* (g, p) {
      return yield* sdsPayStealCostTarget({ g, p })
    },
    score: orderAs(g => programs(g).length ? undefined : 'noTargets', function* (g, p) {
      return yield* sdsTrashProgramTarget({ g, p })
    }),
  },
  vulnerability_audit: { scoreRestriction: (g, p) => p.installed === g.serial ? msg('Installed this turn.') : undefined },
  project_vacheron: {
    ai: { stolenPoints: { delayedOutsideArchives: true } },
    stolenActive: true,
    scoreEffect: (_g, p, side) => side === 'runner' && p.counters.agenda > 0,
    addedToScore(g, p, s, origin) {
      if (s === 'runner' && origin !== 'discard') p.counters.agenda = (p.counters.agenda || 0) + 4
    },
    mod: {
      points: (g, p, t) => (t === p && !isCorp(g, p) && p.counters.agenda > 0 ? -(p.card.points || 0) : 0),
    },
    when: { turnStart: (g, p) => g.active === 'runner' && !isCorp(g, p) && p.counters.agenda > 0 },
    on: {
      // The last counter can award points and end the game before another ability resolves.
      turnStart: orderAs((_g, p) => p.counters.agenda > 1 ? 'fixed' : undefined, function* (g, p) {
        addCounters(g, p, 'agenda', -1)
      }),
    },
  },
  flower_sermon: {
    ai: { rdTop: 'look' },
    turnLimits: [agendaLimit('Reveal and draw')],
    smartStop: ctx => ctx.game.corp.deck.length >= 2 &&
      (ctx.window === 'end-window' || corpTiming.approachShortfall(ctx, 'cards') ||
        (ctx.window === 'approach-server' && corpTiming.threatenedPiles(ctx.game).some(s => s === 'rd' || s === 'hq'))),

    score: count(5),
    abilities: paid(
      { effect: joinMessages([msg('Reveal the top card of R&D'), msg('Draw 2 cards')]),
        detail: msg('Add 1 card from HQ to the top of R&D'), cue: 'draw' },
      msg('Reveal'),
      function* (g, p) {
        if (g.corp.deck.length) g.revealCards('corp', [g.corp.deck[0]])
        return yield* flowerSermonRule.resolve({ g, p }, g.draw('corp', 2))
      },
      needUnused,
    ),
  },
  bellona: { ai: { stealCost: { credits: bellonaFee } }, ...scoreCredits(5), stealFee: () => bellonaFee },
  transport_monopoly: {
    turnLimits: [agendaLimit('Prevent run success')],
    smartStop: ({ game, window }) =>
      window === 'approach-server' && !game.run?.flags.noSuccess && !game.mod('noSuccess'),

    score: count(2),
    abilities: paid(
      { effect: msg('Prevent successful run') },
      msg('Prevent'),
      function* (g, _p, payment) {
        g.run!.flags.noSuccess = 1
        g.run!.noSuccessAction = g.effectAction
        g.run!.noSuccessEntry = payment
      },
      (g, p) => needRun(g) ?? needUnused(g, p),
    ),
  },
  cyberdex_sandbox: {
    ai: { onPurge: sandbox },
    turnLimits: [turnLimit('Purge bonus', g => g.flags.purges)],
    scoreEffect: 'corp',
    when: { purge: (g, p) => (g.flags.purges ?? 0) <= 1 && once(g, p) },
    on: {
      purge: orderAs(agendaGainOrder, function* (g, p) {
        p.marks.used = g.serial
        yield* g.gainFrom(p, sandbox.firstGain)
      }),
    },
    score: function* (g, p) {
      return yield* cyberdexPurgeConfirm({ g, p })
    },
  },
  false_lead: {
    scoreEffect: 'corp',
    carryFromStart: true,
    smartStop: ({ game: g, window }) => {
      if (g.active !== 'runner' || g.runner.clicks < 2) return false
      if (window === 'start-window' || (window === 'response' && g.runner.clicks === 2)) return true
      if (window === 'approach-server' && g.runner.clicks < 4) {
        const servers = approachServers(g)
        return g.activeCards('corp').some(t => t.card.type === 'upgrade' && !!t.server &&
          servers.includes(t.server) && def(t).demandsRunnerClicks?.(g, t))
      }
      const ice = g.run?.ice
      if (window !== 'approach-ice' || !ice?.rezzed) return false
      const d = def(ice)
      return ((d.iceBreakCost ?? 0) < 0 && !iceAbilityLock(g, ice)) ||
        !!d.demandsRunnerClicks?.(g, ice)
    },

    abilities: activated({ terms: falseLeadOffer.terms, side: 'corp' }, (g, p) => [
      {
        kind: 'ability',
        ...falseLeadOffer,
        pickVerb: 'Forfeit',
        exec: function* () {
          return yield* falseLeadRule.resolve({ g, p }, forfeit(g, p))
        },
      },
    ]),
  },
  megaprix_qualifier: {
    score: orderAs((g, p) => otherQualifier(g, p) ? undefined : 'noTargets', function* (g, p) {
      if (otherQualifier(g, p)) addCounters(g, p, 'agenda')
    }),
    mod: { points: (g, p, t) => +(t === p && p.counters.agenda > 0) },
  },
}

const architectInstallFreeTarget = ask({ card: 'architect_deployment_test', choose: 'free-install-and-rez' },
  ({ g, p }: CardContext) => {
    const top = g.corp.deck.slice(0, 5)
    return g.pick('corp', msg('Install and rez for free'), installRez(g, top), true, p, { purpose: 'install', fromTop: top })
  },
  function* ({ g }, t): Flow {
    if (t) yield* free(g, t)
  })

const yagiChooseReplacementTarget = ask({ card: 'project_yagi_uda', choose: 'card-to-return-to-hq' },
  ({ g, p }: { g: Game; p: Piece; site: Site }) => g.pick('corp', msg('Return which card to HQ?'), swappable(g), false, p, {
    verb: 'To HQ',
    hint: msg('Next, choose its replacement from HQ. The Runner may then jack out.'),
  }),
  function* ({ g, p, site }, answer): Flow {
    const outgoing = answer!
    return yield* yagiSwapCardsTarget({ g, p, outgoing, site })
  })

const sdsPayStealCostTarget = ask({ card: 'sds_drone_deployment', choose: 'program-as-steal-cost' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash 1 installed program to steal {0}', cardName(p)), programs(g), false, p, { purpose: 'trash' }),
  function* ({ g }, answer): Flow {
    yield* g.trashAsCost(answer!)
  })

const sdsTrashProgramTarget = ask({ card: 'sds_drone_deployment', choose: 'program-to-trash' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Trash a program'), programs(g), false, p, { purpose: 'trash' }),
  function* ({ g }, t): Flow {
    if (t) yield* g.trash(t)
  })

const flowerSermonRule = cardRule('flower_sermon', function* ({ g, p }: CardContext): Flow {
    return yield* sermonReturnCardTarget({ g, p })
  }, child => child.draw)

const cyberdexPurgeConfirm = ask({ card: 'cyberdex_sandbox', choose: 'purge-virus-counters' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Purge virus counters?'), p, 'purge'),
  function* ({ g, p }, answer): Flow {
    if (answer) yield* purge(g, p)
  })

const falseLeadRule = cardRule('false_lead', function* ({ g, p }: CardContext): Flow {
    if (g.runner.clicks >= lostClicks) g.changeClicks('runner', -lostClicks, p)
  }, child => child.event === 'forfeit')

const yagiSwapCardsTarget = ask({ card: 'project_yagi_uda', choose: 'replacement-from-hq' },
  ({ g, p, outgoing, site }: { g: Game; p: Piece; outgoing: Piece; site: Site }) => {
    const slot = outgoing.card.type === 'ice' ? msg('ice {0}', site.ice.indexOf(outgoing) + 1) : msg('root {0}', site.root.indexOf(outgoing) + 1)
    return g.pick('corp', msg('Choose a replacement from HQ'), replacements(g, outgoing), false, p, {
      verb: 'Swap in',
      hint: msg('Replace {0} in {1} · {2}.', cardName(outgoing), serverName(site.label), slot),
    })
  },
  function* ({ g, p, outgoing, site }, answer): Flow {
    const row = outgoing.card.type === 'ice' ? 'ice' : 'root'
    const position = site[row].indexOf(outgoing) + 1
    return yield* projectYagiUdaRule.resolve({ g, p, row, position, site }, g.swapCorpCard(outgoing, answer!, 'hq'))
  })

const sermonReturnCardTarget = ask({ card: 'flower_sermon', choose: 'card-to-top-of-rd' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Put on top of R&D'), g.corp.hand, false, p, { purpose: 'returnToDeck' }),
  function* ({ g }, t): Flow {
    if (t) placeOnDeck(g, t, 'top')
  })

type YagiReplacement = CardContext & { site: Site; row: 'ice' | 'root'; position: number }
const projectYagiUdaRule = cardRule('project_yagi_uda', function* (replacement: YagiReplacement): Flow {
    return yield* yagiJackOutConfirm(replacement)
  }, { owns: child => child.placed })

const yagiJackOutConfirm = ask({ card: 'project_yagi_uda', choose: 'jack-out' },
  ({ g, p, row, position, site }: YagiReplacement) => g.yes('runner', msg('Corp replaced {0} in {1}. Jack out?',
    row === 'ice' ? msg('ice {0}', position) : msg('root {0}', position), serverName(site.label)), p, 'jackOut'),
  function* ({ g }, answer): Flow {
    if (answer) yield* g.jackOut()
  })

const divestTrustConfirm = ask({ card: 'divested_trust', choose: 'forfeit-agenda' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece }) => g.yes('corp', msg('Forfeit {0} to recover {1}?', cardName(p), cardName(t)), p, 'forfeit'),
  function* (data, accepted): Flow {
    if (accepted) return yield* divestedTrustRule.resolve(data, forfeit(data.g, data.p))
  })

const divestedTrustRule = cardRule('divested_trust', function* ({ g, p, t }: { g: Game; p: Piece; t: Piece }): Flow {
    g.move(t, 'hand')
    return yield* g.gainFrom(p, 5)
  }, child => child.event === 'forfeit')

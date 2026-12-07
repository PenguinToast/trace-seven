import { ask, after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { preventScore } from '../shared/extras.ts'
import { printed } from '../../pieces.ts'
import { abilityMode, duringRun, optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import { central } from '../../state.ts'
import { arrangeRD } from '../shared/events.ts'
import { advanceable } from '../shared/resources.ts'
import { C, ability, adv, atStart, install, own, paidTrap, plus, power } from '../shared/assets.ts'
import * as corpTiming from '../shared/corpTiming.ts'

const repeatClick = 3
const bare = (g: Game, p: Piece) => !g.servers.find((s) => s.id === p.server)?.ice.length

function advancementSources(g: Game, targets: Piece[]) {
  return [...g.installed(C), ...g.rig].filter(t => adv(t) && targets.some(q => q !== t))
}

// A facedown card might be advanceable. Check the actual type only when
// the Corp picks a card, never when deciding whether to open an order menu.
function heartsReady(g: Game, p: Piece) {
  const possible = g.installed(C).filter(t => (!t.rezzed && !t.faceup) || advanceable(t))
  return possible.length > 0 && (bare(g, p) || !!advancementSources(g, possible).length)
}

export const assetCards: Record<string, Definition> = {
  wage_workers: {
    ai: { repeatClick },
    when: { action: (g) => own(g) && g.flags.actionRepeat === repeatClick },
    on: {
      action: orderAs('fixed', function* (g, p) {
        g.changeClicks('corp', 1, p)
      }),
    },
  },
  front_company: {
    turnLimits: [
      turnLimit('Remote restriction', g => g.flags.runs),
      turnLimit('Archives damage', g => g.flags['ran:archives']),
    ],
    canRez: own,
    smartRez: ({ window }) => window === 'end-window',
    runRestriction: (g, _p, server) => g.flags.runs || central(server) ? undefined
      : msg('The first run each turn cannot be made against a remote server.'),
    when: { runStart: (g, p) => g.run?.server === 'archives' && g.flags['ran:archives'] === 1 },
    on: {
      runStart: orderAs((g, p) => bare(g, p) ? undefined : 'noTargets', function* (g, p) {
        if (bare(g, p)) yield* g.damage(2, 'net', p)
      }),
    },
  },
  balanced_coverage: atStart(orderAs(g => g.corp.deck.length ? 'soloChoice' : 'unavailable', function* (g, p) {
    const t = g.corp.deck[0]
    if (!t) return
    return yield* balancedCoverageChoice({ g, p })
  })),
  behold: {
    revealFromRD: true,
    when: { access: (_g, p) => p.zone !== 'discard' },
    access: paidTrap('behold', 4, function* (g) {
      yield* g.tag(2)
    }),
  },
  federal_fundraising: {
    ai: { optionalStartDraw: true },
    ...atStart(optionalWhen((g, p) => !!g.corp.deck.length || bare(g, p), function* (g, p) {
      if (!g.corp.deck.length) return yield* offerFederalDraw({ g, p })
      return yield* federalLookConfirm({ g, p })
    })),
  },
  cybersand_harvester: {
    smartStop: ctx => !!ctx.source.counters.credit &&
      (corpTiming.threatened(ctx) || corpTiming.approachShortfall(ctx, 'credits')),

    creditFor: (g, p, use) => use === 'install',
    when: { rez: (g, p, t) => t?.card.type === 'ice' },
    on: {
      rez: orderAs('fixed', function* (g, p) {
        g.store(p, 2)
      }),
    },
    abilities: ability('Trash · take all credits', msg('Cash out'), 0, function* (g, p) {
      const n = p.counters.credit || 0
      return yield* follow(g.trash(p), cybersandHarvesterAbilitiesAfterTrash, { g, n })
    }),
  },
  b_1001: {
    ai: { spendTagToStopOtherServer: true },
    smartRez: (ctx) => ctx.game.runner.tags > 0 && corpTiming.endRunWindow(ctx) &&
      ctx.game.run?.server !== ctx.source.server,
    smartStop: ({ game, window }) =>
      !!game.run &&
      (window === 'approach-server' || game.run.flags.passedTag !== (game.flags.tagged || 0)),
    onSmartPass: ({ game }) => {
      // Count tag events so removing one tag and gaining another restores the stop.
      if (game.run) game.run.flags.passedTag = game.flags.tagged || 0
    },

    abilities: ability(
      'Remove a tag · end the run',
      msg('End the run'),
      0,
      function* (g, p) {
        return yield* follow(g.removeTags(1, p, 'endRun'), b1001AbilitiesAfterRemoveTags, { g })
      },
      (g, p) => duringRun(g) && !g.run!.ended && p.server !== g.run!.server && g.runner.tags > 0,
    ),
  },
  warm_reception: atStart(optionalWhen((g, p) =>
    !!g.corp.hand.length || (bare(g, p) && g.installed(C).some(t => t.rezzed && t !== p)), function* (g, p) {
    return yield* follow(install(g, p), warmReceptionAfterInstall, { g, p })
  })),
  working_prototype: {
    on: { rez: power },
    abilities: (...args) => [
      ...abilityMode(
        'gain',
        ability(
          'Spend 1 power · gain 3',
          msg('Gain {0}', 3),
          1,
          function* (g, p) {
            plus(p, 'power', -1)
            g.gain(C, 3)
          },
          (g, p) => p.counters.power >= 1,
        ),
      )(...args),
      ...abilityMode(
        'return-resource',
        ability(
          'Spend 5 power · gain 6 and return a resource',
          msg('Gain {0}', 6),
          1,
          function* (g, p) {
            plus(p, 'power', -5)
            g.gain(C, 6)
            return yield* workingPrototypeAbilitiesTarget({ g, p })
          },
          (g, p) => p.counters.power >= 5,
        ),
      )(...args),
    ],
  },
  charlotte_cacador: {
    fundsRez: true,
    usesAdvancementsAtTurnStart: true,
    smartStop: ctx => corpTiming.threatened(ctx) || corpTiming.approachShortfall(ctx, 'credits'),

    advanceable: true,
    ...atStart(optionalWhen((_g, p) => adv(p) > 0, function* (g, p) {
      return yield* charlotteCacadorConfirm({ g, p })
    })),
    abilities: ability(
      'Trash · gain 3',
      msg('Trash'),
      0,
      function* (g, p) {
        return yield* follow(g.trash(p), charlotteCacadorAbilitiesAfterTrash, { g })
      },
      (g, p) => adv(p) > 0,
    ),
  },
  cohort_guidance_program: {
    changesTurnStartAdvancements: g => g.corp.discard.some(t => !t.faceup),
    ...atStart(optionalWhen(g =>
      !!g.corp.hand.length || g.corp.discard.some(t => !t.faceup), function* (g, p) {
      return yield* cohortGuidanceProgramTarget({ g, p })
    })),
  },
  janaina_jk_dumont_kindelan: {
    ...atStart(orderAs('fixed', function* (g, p) {
      g.store(p, 3)
    })),
    abilities: ability('Return to HQ · take all credits and install', msg('Return'), 1, function* (g, p) {
      g.gain(C, p.counters.credit || 0)
      g.move(p, 'hand')
      yield* install(g, p)
    }),
  },
  hearts_and_minds: {
    changesTurnStartAdvancements: heartsReady,
    ...atStart(optionalWhen(heartsReady, function* (g, p) {
      return yield* heartsAndMindsTarget({ g, p })
    })),
  },
  the_powers_that_be: {
    on: {
      score: optionalWhen(g => !!g.corp.hand.length || !!g.corp.discard.length, function* (g, p) {
        yield* install(g, p, Infinity, true)
      }),
    },
  },
}

const coverageTypes = ['agenda', 'asset', 'ice', 'operation', 'upgrade', 'program', 'resource', 'hardware', 'event', 'identity']
const balancedCoverageChoice = ask('balanced_coverage', 'predict-type',
  ({ g, p }: CardContext) => g.choose(
    C,
    msg('Predict the type of the top card of R&D'),
    [...coverageTypes.map(value => ({ value, ...labeled(msg(value)) })), { value: 'decline', ...labeled(msg('Decline')) }],
    p,
    'mode',
  ),
  function* ({ g }, i): Flow {
    const t = g.corp.deck[0]
    if (i === coverageTypes.length) return
    g.log(L.event(L.msg('Top card'), L.card(t.card.title)), C)
    if (t.card.type === coverageTypes[i]) return yield* balancedRevealConfirm({ g, t })
  })

const cybersandHarvesterAbilitiesAfterTrash = after('cybersand_harvester', 'abilities-after-trash',
  function* ({ g, n }: { g: Game; n: number }): Flow {
    g.gain(C, n)
  })

const b1001AbilitiesAfterRemoveTags = after('b_1001', 'abilities-after-remove-tags',
  function* ({ g }: { g: Game }): Flow {
    g.endRun()
  })

const warmReceptionAfterInstall = after('warm_reception', 'after-install',
  function* ({ g, p }: CardContext, t: Piece | undefined): Flow {
    if (t) preventScore(g, p, t)
    if (bare(g, p)) {
      return yield* warmReceptionTarget({ g, p })
    }
  })

const workingPrototypeAbilitiesTarget = ask('working_prototype', 'abilities-target',
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Return a resource to the top of the stack'),
    g.rig.filter((t) => printed(t)?.type === 'resource'),
    false,
    p,
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.uninstall(t, 'deck')
  })

const charlotteCacadorConfirm = ask('charlotte_cacador', 'remove-advancement',
  ({ g, p }: CardContext) => g.yes(C, msg('Remove an advancement to gain 4 and draw 1?'), p, 'draw'),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      plus(p, 'advancement', -1)
      g.gain(C, 4)
      yield* g.draw(C, 1)
    }
  })

const charlotteCacadorAbilitiesAfterTrash = after('charlotte_cacador', 'abilities-after-trash',
  function* ({ g }: { g: Game }): Flow {
    g.gain(C, 3)
  })

const cohortGuidanceProgramTarget = ask('cohort_guidance_program', 'reveal-in-archives',
  ({ g, p }: CardContext) => {
    const held = g.corp.hand
    const archived = g.corp.discard.filter(t => !t.faceup)
    const fromArchives = msg('Turn a card faceup in Archives to place 1 advancement.')
    const fromHQ = msg('Trash from HQ to gain 2₡ and draw 1.')
    return g.pick(
      C,
      held.length && archived.length ? msg('Choose 1 card in HQ or Archives') : msg('Choose 1 card'),
      [...held, ...archived],
      true,
      p,
      {
        purpose: 'trash', declineLabel: 'Skip',
        visibleVerb: 'trashOrReveal',
        hint: !held.length ? fromArchives : !archived.length ? fromHQ : joinMessages([fromHQ, fromArchives], ' '),
      },
    )
  },
  function* ({ g, p }, t): Flow {
    if (t?.zone === 'hand') {
      return yield* follow(g.trash(t), cohortGuidanceProgramAfterTrash, { g })
    } else if (t) {
      t.faceup = true
      g.disclose()
      return yield* advanceRevealedTargetTarget({ g, p })
    }
  })

const heartsAndMindsTarget = ask('hearts_and_minds', 'advancement-source',
  ({ g, p }: HeartsAndMinds) => g.pick(
    C,
    msg('Move 1 advancement from a card?'),
    advancementSources(g, advancementTargets(g)),
    true,
    p,
    { purpose: 'removeAdvancement' },
  ),
  function* ({ g, p }, t): Flow {
    if (!t) return yield* extraAdvancement({ g, p })
    return yield* moveAdvancementTarget({ g, p, t })
  })

type HeartsAndMinds = CardContext
const advancementTargets = (g: Game) => g.installed(C).filter(advanceable)
const moveAdvancementTarget = ask('hearts_and_minds', 'target-moveAdvancement',
  ({ g, p, t }: HeartsAndMinds & { t: Piece }) => g.pick(C, msg('Move the advancement to'), advancementTargets(g).filter(c => c !== t), false, p, { purpose: 'advance' }),
  function* (
    { g, p, t }, q?: Piece,
  ): Flow {
    if (q) {
      plus(t, 'advancement', -1)
      g.placeAdvancement(q, 1, t)
    }
    return yield* extraAdvancement({ g, p })
  })

function* extraAdvancement({ g, p }: HeartsAndMinds): Flow {
  if (bare(g, p)) {
    return yield* placeExtraAdvancementTarget({ g, p })
  }
}

const balancedRevealConfirm = ask('balanced_coverage', 'confirm-reveal',
  ({ g, t }: { g: Game; t: Piece }) => g.yes(C, msg('Reveal for 2 credits?'), t),
  function* ({ g, t }, accepted): Flow {
    if (!accepted) return
    g.revealCards(C, [t])
    g.gain(C, 2)
  })

type Federal = CardContext
const federalLookConfirm = ask('federal_fundraising', 'confirm-look',
  ({ g, p }: CardContext) => g.yes(C, msg('Look at and arrange the top 3 of R&D?'), p),
  function* (data, accepted): Flow {
    if (!accepted) return yield* offerFederalDraw(data)
    const { g, p } = data
    const list = g.corp.deck.slice(0, 3)
    g.log(L.event(L.msg('R&D'), L.list(list.map((q) => q.card.title))), C)
    const order = arrangeRD(g, C, list, p, 'inPlace', bare(g, p) ? 'mayDraw' : undefined)
    return yield* follow(order, federalArranged, data)
  })

const federalArranged = after('federal_fundraising', 'ordered', function* (data: Federal): Flow {
  return yield* offerFederalDraw(data, data.g.corp.deck[0].card.title)
})

function* offerFederalDraw({ g, p }: Federal, known?: string): Flow {
  if (!bare(g, p)) return
  return yield* federalDrawConfirm({ g, p, known })
}

const federalDrawConfirm = ask('federal_fundraising', 'confirm-draw',
  ({ g, p, known }: { g: Game; p: Piece; known: string | undefined }) => {
    const prompt = msg('Draw {0} before your mandatory draw?', known ? cardName(known) : msg('a card'))
    return g.yes(C, prompt, p, 'draw')
  },
  function* ({ g }, accepted): Flow {
    if (accepted) return yield* g.draw(C, 1)
  })

const warmReceptionTarget = ask('warm_reception', 'derez-partner',
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Derez Warm Reception and another card?'),
    g.installed(C).filter((t) => t.rezzed && t !== p),
    true,
    p,
    { purpose: 'derez' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      p.rezzed = false
      q.rezzed = false
      return yield* follow(g.emit('derez', p), warmReceptionAfterEmit, { g, q })
    }
  })

const cohortGuidanceProgramAfterTrash = after('cohort_guidance_program', 'after-trash',
  function* ({ g }: { g: Game }): Flow {
    g.gain(C, 2)
    yield* g.draw(C, 1)
  })

const advanceRevealedTargetTarget = ask('cohort_guidance_program', 'target-advance-target',
  ({ g, p }: CardContext) => g.pick(
    C,
    msg('Place 1 advancement'),
    [...g.installed(C), ...g.rig],
    false,
    p,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const placeExtraAdvancementTarget = ask('hearts_and_minds', 'target-extra-advancement',
  ({ g, p }: HeartsAndMinds) => g.pick(C, msg('Place 1 advancement?'), advancementTargets(g), true, p, { purpose: 'advance' }),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 1, p)
  })

const warmReceptionAfterEmit = after('warm_reception', 'after-emit',
  function* ({ g, q }: { g: Game; q: Piece | undefined }): Flow {
    yield* g.emit('derez', q)
  })

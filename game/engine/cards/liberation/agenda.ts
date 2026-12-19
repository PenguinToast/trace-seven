import { spentAgenda } from '../shared/counters.ts'
import { activated, needUnused, needCards } from '../../activated.ts'
import { abilityOffer, payCredits } from '../../actionTerms.ts'
import { removeTag } from '../shared/abilityRules.ts'
import { expend } from '../shared/expend.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { needTag, psi } from '../shared/events.ts'
import { selectCards } from '../shared/selection.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { advance, agendaLimit, both, count, derez, free, iceAt, installRez, isCorp, once, paid } from '../shared/extras.ts'

const outsideHQBonus = { counters: 1, credits: 2 }
const kingmakingPoints = 1
const recoveryClicks = 1

const take: Effect = function* (g, p) {
  return yield* liberationAgendaTakeTarget({ g, p })
}

const rezzedElsewhere = (g: Game) =>
  g.installed('corp').filter(t => t.rezzed && t.server !== g.run!.server && t.card.type === 'ice')

const laboratorySite = (g: Game, p: Piece) => g.servers.find(s => p.marks['ice:' + s.id] === g.serial)

const bruiseDamage = 1
const bruise: Effect = function* (g, p) {
  return yield* seeHowTheyRunRule.resolve({ g, p }, g.tag(1))
}

const fujiiDamage = 2

const oracleOffer = abilityOffer({
  effect: msg('Shuffle this agenda into R&D'), cost: removeTag.terms.effect, cue: 'return',
}, recoveryClicks)

export const agendaCards: Record<string, Definition> = {
  salvo_testing: {
    declineRest: { timing: 'score', sameOnSelf: true },
    scoreEffect: 'corp',
    on: {
      score: function* (g, p) {
        return yield* salvoTestingOnScoreConfirm({ g, p })
      },
    },
  },
  stegodon_mk_iv: {
    turnLimits: [turnLimit('Derez for 1 credit')],
    scoreEffect: 'corp',
    mod: {
      strength: (g, p, t) => (g.run?.flags.derezzedIce && t?.card.subtypes.includes('icebreaker') ? -2 : 0),
    },
    when: { runStart: (g, p) => once(g, p) },
    on: {
      runStart: orderAs(g => rezzedElsewhere(g).length ? undefined : 'unavailable', function* (g, p) {
        return yield* stegodonMkIvOnRunStartTarget({ g, p })
      }),
    },
  },
  fujii_asset_retrieval: {
    ai: { stealDamage: { base: fujiiDamage }, scoreDamage: { base: fujiiDamage } },
    ...both(function* (g, p) {
      yield* g.damage(fujiiDamage, 'net', p)
    }),
  },
  oracle_thinktank: {
    stolenActive: true,
    scoreEffect: 'runner',
    steal: function* (g) {
      yield* g.tag(1)
    },
    abilities: activated({
      terms: oracleOffer.terms!,
      side: 'corp', clicks: recoveryClicks, printed: (g, p) => !isCorp(g, p), need: needTag,
    }, (g, p) => [
      {
        kind: 'ability',
        ...oracleOffer, pickVerb: 'Recover',
        exec: function* () {
          g.spendClicks('corp', recoveryClicks, p)
          return yield* oracleThinktankRule.resolve({ g, p }, removeTag.apply(g, p))
        },
      },
    ]),
  },
  slash_and_burn_agriculture: expend({ effect: msg('Place 2 advancement counters on 1 installed card that you can advance') }, advance(2, true)),
  lightning_laboratory: {
    declineRest: { timing: 'runStart' },
    ai: { optional: { kind: 'rezIce', count: 2 } },
    choice: (g, p) => {
      const site = p.marks.used === g.serial && laboratorySite(g, p)
      if (site) return { server: site.id, effect: msg('Derez 2 ice here at the end of this turn.') }
    },
    scoreEffect: (g, p) => p.counters.agenda > 0 || p.marks.used === g.serial,
    score: count(1),
    when: {
      runStart: (_g, p) => !p.marks.untilEndOfTurn && p.counters.agenda > 0,
      turnEnd: (g, p) => p.marks.used === g.serial && !p.marks.scheduled,
    },
    orderText: {
      delayedTurnEnd: (g, p) => {
        const site = laboratorySite(g, p)
        return site ? msg('Derez ice protecting {0}', serverName(site.label)) : msg('No effect if resolved now.')
      },
    },
    on: {
      runStart: function* (g, p) {
        const server = g.run!.server
        return yield* lightningLaboratoryOnRunStartConfirm({ g, p, server })
      },
      turnEnd: orderAs((g, p) => laboratorySite(g, p)?.ice.some(t => t.rezzed) ? undefined : 'noTargets', function* (g, p) {
        const site = laboratorySite(g, p)
        if (!site) {
          if (p.marks.untilEndOfTurn) finishLaboratory(g, p)
          return
        }
        return yield* laboratoryDerez({ g, p })
      }),
    },
  },
  see_how_they_run: {
    psi: { match: msg('Do 1 net damage'), differ: msg('Do 1 core damage'), resolve: liberationAgendaBruiseAfterPsiDifferent },
    ai: { psi: 'coreInsteadOfNet', scoreDamage: { base: bruiseDamage } }, score: bruise,
  },
  sisyphus_protocol: {
    turnLimits: [turnLimit('Repeat encounter')],
    scoreEffect: 'corp',
    when: {
      passIce: (g, p, t) =>
        !!t &&
        (t.rezzed || !!g.run?.flags['bypassedRezzed:' + t.uid]) &&
        (g.subtype(t, 'code gate') || g.subtype(t, 'sentry')) &&
        once(g, p),
    },
    on: {
      passIce: orderAs(g => g.money('corp') || g.corp.hand.length ? undefined : 'unavailable', function* (g, p, t) {
        p.marks.used = g.serial
        if (!g.money('corp') && !g.corp.hand.length) return
        return yield* sisyphusProtocolOnPassIceChoice({ g, p, t })
      }),
    },
  },
  kingmaking: {
    ai: { drawForAgenda: kingmakingPoints },
    score: function* (g, p) {
      return yield* kingmakingScoreChoice({ g, p })
    },
  },
  stoke_the_embers: {
    ai: { outsideHQBonus },
    score: function* (g, p) {
      return yield* stokeTheEmbersRule.resolve({ event: 'score', g, p }, advance(1)(g, p))
    },
    install: orderAs((_g, p) => p.marks.notHQ ? undefined : 'inert', function* (g, p) {
      if (p.marks.notHQ) return yield* stokeRevealConfirm({ g, p })
    }),
  },
  eminent_domain: {
    interrupted: (_, child) => child.origin !== 'trigger' || !child.install,
    ...expend({ effect: msg('Install and rez 1 card from HQ, paying a total of 5₡ less'), cue: 'install' }, (g, p) => eminentDomainHandAbilitiesTarget({ g, p })),
    score: function* (g, p) {
      return yield* eminentDomainScoreConfirm({ g, p })
    },
  },
  the_basalt_spire: {
    turnLimits: [agendaLimit('Archives recovery')],
    smartStop: ctx => ctx.window === 'end-window' || corpTiming.approachingCentral(ctx) ||
      corpTiming.approachShortfall(ctx, 'cards'),

    score: count(2),
    steal: orderAs(g => g.corp.discard.length ? 'recover' : 'unavailable', function* (g, p) {
      if (g.corp.discard.length) return yield* basaltRecoverConfirm({ g, p })
    }),
    abilities: paid(
      { effect: msg('Add 1 card from Archives to HQ'), cost: msg('Trash the top card of R&D'), cue: 'return' },
      msg('Trash top'),
      function* (g, p) {
        return yield* theBasaltSpireRule.resolve({ g, p }, g.trash(g.corp.deck[0]))
      },
      (g, p) => needUnused(g, p) ?? needCards(g.corp.deck, msg('R&D')),
    ),
  },
}

const liberationAgendaTakeTarget = ask({ card: 'the_basalt_spire', choose: 'recover-from-archives' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Add a card to HQ'), g.corp.discard, false, p, { purpose: 'recover' }),
  function* ({ g }, t): Flow {
    if (t) g.move(t, 'hand')
  })

const seeHowTheyRunPsi = psi('see_how_they_run')

const seeHowTheyRunRule = cardRule('see_how_they_run', function* ({ g, p }: CardContext): Flow {
    return yield* seeHowTheyRunPsi(g, p)
  }, child => child.tag)

const salvoTestingOnScoreConfirm = ask({ card: 'salvo_testing', choose: 'deal-damage' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Do 1 core damage?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) yield* g.damage(1, 'core', p)
  })

const stegodonMkIvOnRunStartTarget = ask({ card: 'stegodon_mk_iv', choose: 'derez-for-credit' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Derez to gain 1 credit'), rezzedElsewhere(g), true, p),
  function* ({ g, p }, q): Flow {
    if (q) {
      p.marks.used = g.serial
      return yield* stegodonMkIvRule.resolve({ g, p }, derez(g, q))
    }
  })

const oracleThinktankRule = cardRule('oracle_thinktank', function* ({ g, p }: CardContext): Flow {
    g.move(p, 'deck')
    g.shuffle('corp')
  }, child => child.event === 'removeTag')

const lightningLaboratoryOnRunStartConfirm = ask({ card: 'lightning_laboratory', choose: 'rez-ice-for-agenda-counter' },
  ({ g, p }: { g: Game; p: Piece; server: string }) => g.yes('corp', msg('Spend 1 counter to rez up to 2 ice for free? Derez 2 here at turn end.'), p, 'optional'),
  function* ({ g, p, server }, answer): Flow {
    if (!answer) return
    p.counters.agenda--
    g.logBoard({ kind: 'counter', uid: p.uid, counter: 'agenda', amount: -1 }, L.corp(L.text('Corp spends {counter} to rez ice for free', { counter: L.counter(1, 'agenda') }), L.card(p)))
    p.marks.used = g.serial
    spentAgenda(g)
    p.marks['ice:' + server] = g.serial
    if ((g.cardPoolVersion ?? 4) >= 7) {
      // Each run creates a separate delayed effect. Keep only its server
      // on the snapshot. The live agenda still shows pending derezzes.
      p.marks.scheduled = 1
      const key = 'pending:' + server
      p.marks[key] = (p.marks[key] || 0) + 1
      g.delayForTurn(p.snapshot({ marks: { used: g.serial, ['ice:' + server]: g.serial } }))
    }
    return yield* laboratoryRez({ g, p })
  })

const laboratoryDerez = selectCards('lightning_laboratory',
  ({ g, p }: CardContext) => {
    const site = laboratorySite(g, p)!
    return {
      side: 'corp', pieces: site.ice.filter(t => t.rezzed), count: 2,
      prompt: msg('Derez ice protecting {0}', serverName(site.label)),
      focus: p, purpose: 'derez', verb: 'Derez',
      hint: msg('Choose any 2 rezzed ice on this server.'),
    }
  },
  function* ({ g, p }: CardContext, picked: Piece[]): Flow {
    return yield* derezLaboratoryIce({ g, p, picked })
  }, 'derez-ice')

type Laboratory = { g: Game; p: Piece; picked: Piece[] }
const lightningLaboratoryRule = cardRule('lightning_laboratory', derezLaboratoryIce, child => child.event === 'derez')
function* derezLaboratoryIce(data: Laboratory): Flow {
  const ice = data.picked.shift()
  if (ice) return yield* lightningLaboratoryRule.resolve(data, derez(data.g, ice))
  finishLaboratory(data.g, data.p)
}

function finishLaboratory(g: Game, p: Piece) {
  delete p.marks.used
  if (!p.marks.untilEndOfTurn) return
  // A remote can disappear before this effect resolves. Its ID survives
  // on the snapshot even when there is no longer a server at that site.
  const site = Object.keys(p.marks).find(key => key.startsWith('ice:'))!
  const live = g.corp.scored.find(t => t.uid === p.uid)
  const pending = 'pending:' + site.slice(4)
  if (!live?.marks[pending] || --live.marks[pending]) return
  delete live.marks[pending]
  delete live.marks[site]
  if (!laboratorySite(g, live)) {
    delete live.marks.scheduled
    delete live.marks.used
  }
}

const reencounterFee = 1
type Reencounter = { g: Game; t?: Piece }
const sisyphusProtocolOnPassIceChoice = ask({ card: 'sisyphus_protocol', choose: 'reencounter-cost' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => {
    const opts = [
      { value: 'decline', ...labeled(msg('Decline')) },
      ...(g.money('corp') >= reencounterFee ? [{ value: 'pay', ...payCredits(reencounterFee) }] : []),
      ...(g.corp.hand.length ? [{ value: 'trash', ...labeled(msg('Trash 1 card from HQ')) }] : []),
    ]
    return g.choose('corp', msg('Encounter {0} again?', cardName(t!)), opts, p, 'mode')
  },
  function* ({ g, t }, answer): Flow {
    if (!answer) return
    if (g.money('corp') >= reencounterFee && answer === 1) return yield* sisyphusProtocolRule.resolve({ g, t }, g.fund('corp', reencounterFee))
    return yield* sisyphusTrashTarget({ g, t })
  })

const sisyphusTrashTarget = ask({ card: 'sisyphus_protocol', choose: 'trash-from-hq' },
  ({ g }: { g: Game; t: Piece | undefined }) => g.pick('corp', msg('Trash from HQ'), g.corp.hand, false, undefined, { purpose: 'trash' }),
  function* (data, q?: Piece): Flow {
    return yield* sisyphusProtocolRule.resolve(data, data.g.trash(q!))
  })

const sisyphusProtocolRule = cardRule('sisyphus_protocol', function* ({ g, t }: Reencounter): Flow {
  if (t?.rezzed) return yield* g.encounterIce(t)
}, child => child.pays('corp', undefined, 1) || child.trash)

const stokeRevealConfirm = ask({ card: 'stoke_the_embers', choose: 'reveal-installed-agenda' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Reveal {0}?', cardName(p)), p),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    g.revealCards('corp', [p])
    return yield* stokeTheEmbersRule.resolve({ event: 'install', g, p }, advance(outsideHQBonus.counters)(g, p))
  })

type StokeTheEmbersProgress =
  | { g: Game; p: Piece; event: 'install' }
  | { g: Game; p: Piece; event: 'score' }
const stokeTheEmbersRule = cardRule('stoke_the_embers', function* (state: StokeTheEmbersProgress): Flow {
  switch (state.event) {
    case 'install': {
      const { g, p } = state
      yield* g.gainFrom(p, outsideHQBonus.credits)
      return
    }
    case 'score': {
      const { g, p } = state
      yield* g.gainFrom(p, 3)
      return
    }
  }
}, { owns: child => child.choice === 'advance-installed-card' })

const basaltRecoverConfirm = ask({ card: 'the_basalt_spire', choose: 'recover-card' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Recover a card?'), p),
  function* ({ g, p }, accepted): Flow {
    if (accepted) return yield* take(g, p)
  })

const kingmakingScoreChoice = ask({ card: 'kingmaking', choose: 'draw-count' },
  ({ g, p }: CardContext) => g.choose('corp', msg('How many cards?'),
    (['0', '1', '2', '3'] as const).map(value => ({ value, ...labeled(msg(value)) })), p, 'draw'),
  function* ({ g, p }, answer): Flow {
    return yield* kingmakingRule.resolve({ g, p }, g.draw('corp', answer))
  })

const eminentDomainHandAbilitiesTarget = ask({ card: 'eminent_domain', choose: 'install-from-hq' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install and rez with 5 credits off'),
    installRez(g, g.corp.hand),
    false,
    p,
    { purpose: 'install' },
  ),
  function* ({ g }, t): Flow {
    if (t) yield* g.installAndRez(t, 5)
  })

const eminentDomainScoreConfirm = ask({ card: 'eminent_domain', choose: 'search-rd' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Search R&D to install and rez a card?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) {
      return yield* eminentDomainScoreTarget({ g, p })
    }
  })

const theBasaltSpireRule = cardRule('the_basalt_spire', function* ({ g, p }: CardContext): Flow {
    yield* take(g, p)
  }, child => child.trash)

function* liberationAgendaBruiseAfterPsiDifferent({ g, p }: CardContext, different: boolean): Flow {
  yield* g.damage(bruiseDamage, different ? 'core' : 'net', p)
}

const stegodonMkIvRule = cardRule('stegodon_mk_iv', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  yield* g.gainFrom(p, 1)
}, child => child.event === 'derez')

const laboratoryRez = selectCards('lightning_laboratory',
  ({ g, p }: CardContext) => ({
    side: 'corp', pieces: iceAt(g, g.run?.server).filter(t => !t.rezzed), count: 2,
    prompt: msg('Rez up to 2 pieces of ice for free'),
    focus: p, optional: true, verb: 'Rez',
    hint: msg('At turn end, choose any 2 pieces of ice on this server to derez.'),
  }),
  function* ({ g }: { g: Game }, picked: Piece[]): Flow {
    yield* g.rezFreeGroup(picked)
  }, 'rez-ice')

const kingmakingRule = cardRule('kingmaking', function* ({ g, p }: CardContext): Flow {
    return yield* kingmakingScoreTarget({ g, p })
  }, child => child.draw)

const eminentDomainScoreTarget = ask({ card: 'eminent_domain', choose: 'install-from-rd' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install and rez for free'),
    installRez(g, g.corp.deck),
    true,
    p,
    { purpose: 'install' },
  ),
  function* ({ g }, t): Flow {
    g.shuffle('corp')
    if (t) yield* free(g, t)
  })

const kingmakingScoreTarget = ask({ card: 'kingmaking', choose: 'agenda-for-score-area' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Add an agenda to your score area'),
    g.corp.hand.filter((t) => t.card.type === 'agenda' && (t.card.points ?? 0) <= kingmakingPoints),
    true,
    p,
  ),
  function* ({ g }, t): Flow {
    if (t) g.addToScore(t)
  })

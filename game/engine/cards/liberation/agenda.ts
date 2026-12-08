import { ask, after, follow, result } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { psi } from '../shared/events.ts'
import { selectCards } from '../shared/selection.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { advance, agendaLimit, both, count, derez, free, iceAt, installRez, isCorp, once, paid } from '../shared/extras.ts'

const outsideHQBonus = { counters: 1, credits: 2 }

const take: Effect = function* (g, p) {
  return yield* liberationAgendaTakeTarget({ g, p })
}

const rezzedElsewhere = (g: Game) =>
  g.installed('corp').filter(t => t.rezzed && t.server !== g.run!.server && t.card.type === 'ice')

const laboratorySite = (g: Game, p: Piece) => g.servers.find(s => p.marks['ice:' + s.id] === g.serial)

const handAbility: Definition['handAbilities'] =
  (g, p, s, phase) =>
    phase === 'action' && s === 'corp' && g.corp.clicks && g.corp.credits > 0
      ? [
          {
            kind: 'expend',
            card: p.uid,
            ...labeled(joinMessages([msg('Reveal and trash {0}', cardName(p.card.title)), msg('{0}₡', 1)])),
            exec: function* () {
              return yield* follow(g.fund(s, 1, { clicks: 1, reason: 'expend' }), handAbilityExecAfterFund, { g, p })
            },
          },
        ]
      : []

const bruiseDamage = 1
const bruise: Effect = function* (g, p) {
  return yield* follow(g.tag(1), liberationAgendaBruiseAfterTag, { g, p })
}

const fujiiDamage = 2

export const agendaCards: Record<string, Definition> = {
  salvo_testing: {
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
    abilities: (g, p, s, phase) =>
      s === 'corp' && phase === 'action' && g.corp.clicks > 0 && g.runner.tags > 0 && !isCorp(g, p)
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Remove a tag to recover Oracle Thinktank')), pickVerb: 'Recover',
              exec: function* () {
                g.spendClicks('corp', 1, p)
                return yield* follow(g.removeTags(1, p), oracleThinktankAbilitiesExecAfterRemoveTags, { g, p })
              },
            },
          ]
        : [],
  },
  slash_and_burn_agriculture: { handAbilities: handAbility },
  lightning_laboratory: {
    ai: { optional: { kind: 'rezIce', count: 2 } },
    choice: (g, p) => {
      const site = p.marks.used === g.serial && laboratorySite(g, p)
      if (site) return { server: site.id, effect: msg('Derez 2 ice here at the end of this turn.') }
    },
    scoreEffect: (g, p) => p.counters.agenda > 0 || p.marks.used === g.serial,
    score: count(1),
    when: { runStart: (g, p) => p.counters.agenda > 0, turnEnd: (g, p) => p.marks.used === g.serial },
    on: {
      runStart: function* (g, p) {
        const server = g.run!.server
        return yield* lightningLaboratoryOnRunStartConfirm({ g, p, server })
      },
      turnEnd: orderAs((g, p) => laboratorySite(g, p)?.ice.some(t => t.rezzed) ? undefined : 'noTargets', function* (g, p) {
        const site = laboratorySite(g, p)
        if (!site) return
        return yield* laboratoryDerez({ g, p })
      }),
    },
  },
  see_how_they_run: { ai: { scoreDamage: { base: bruiseDamage } }, score: bruise },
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
    score: function* (g, p) {
      return yield* kingmakingScoreChoice({ g, p })
    },
  },
  stoke_the_embers: {
    ai: { outsideHQBonus },
    score: function* (g, p) {
      return yield* follow(advance(1)(g, p), stokeTheEmbersScoreAfterAdvance1, { g, p })
    },
    install: orderAs((_g, p) => p.marks.notHQ ? undefined : 'inert', function* (g, p) {
      if (p.marks.notHQ) return yield* stokeRevealConfirm({ g, p })
    }),
  },
  eminent_domain: {
    handAbilities: handAbility,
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
      'Trash top of R&D and recover a card',
      msg('Trash top'),
      function* (g, p) {
        return yield* follow(g.trash(g.corp.deck[0]), theBasaltSpireAbilitiesAfterTrash, { g, p })
      },
      (g, p) => once(g, p) && g.corp.deck.length > 0,
    ),
  },
}

const liberationAgendaTakeTarget = ask({ card: 'the_basalt_spire', choose: 'recover-from-archives' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Add a card to HQ'), g.corp.discard, false, p, { purpose: 'recover' }),
  function* ({ g }, t): Flow {
    if (t) g.move(t, 'hand')
  })

const handAbilityExecAfterFund = after({ mechanic: 'expend', do: 'reveal-and-trash' },
  function* ({ g, p }: CardContext): Flow {
    g.revealCards('corp', [p])
    const benefit = p.id === 'eminent_domain' ? installFromHQ : advanceInstalled
    return yield* follow(g.trash(p, true), benefit, { g, p })
  })

const seeHowTheyRunPsi = psi('see_how_they_run', { match: msg('Do 1 net damage'), differ: msg('Do 1 core damage') }, liberationAgendaBruiseAfterPsiDifferent)

const liberationAgendaBruiseAfterTag = after({ card: 'see_how_they_run', do: 'psi-contest' },
  function* ({ g, p }: CardContext): Flow {
    return yield* seeHowTheyRunPsi(g, p)
  })

const salvoTestingOnScoreConfirm = ask({ card: 'salvo_testing', choose: 'deal-damage', amount: 1, damageType: 'core' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Do 1 core damage?'), p),
  function* ({ g, p }, answer): Flow {
    if (answer) yield* g.damage(1, 'core', p)
  })

const stegodonMkIvOnRunStartTarget = ask({ card: 'stegodon_mk_iv', choose: 'derez-for-credit' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Derez to gain 1 credit'), rezzedElsewhere(g), true, p),
  function* ({ g, p }, q): Flow {
    if (q) {
      p.marks.used = g.serial
      return yield* follow(derez(g, q), stegodonMkIvOnRunStartAfterDerez, { g, p })
    }
  })

const oracleThinktankAbilitiesExecAfterRemoveTags = after({ card: 'oracle_thinktank', do: 'shuffle-agenda-into-rd' },
  function* ({ g, p }: CardContext): Flow {
    g.move(p, 'deck')
    g.shuffle('corp')
  })

const lightningLaboratoryOnRunStartConfirm = ask({ card: 'lightning_laboratory', choose: 'rez-ice-for-agenda-counter' },
  ({ g, p }: { g: Game; p: Piece; server: string }) => g.yes('corp', msg('Spend 1 counter to rez up to 2 ice for free? Derez 2 here at turn end.'), p, 'optional'),
  function* ({ g, p, server }, answer): Flow {
    if (!answer) return
    p.counters.agenda--
    g.log(L.corp(L.text('Corp spends {counter} to rez ice for free', { counter: L.counter(1, 'agenda') }), L.card(p.card.title)))
    p.marks.used = g.serial
    p.marks['ice:' + server] = g.serial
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
const afterLaboratoryIce = after({ card: 'lightning_laboratory', do: 'derez-selected-ice' }, derezLaboratoryIce)
function* derezLaboratoryIce(data: Laboratory): Flow {
  const ice = data.picked.shift()
  if (ice) return yield* follow(derez(data.g, ice), afterLaboratoryIce, data)
  delete data.p.marks.used
}

type Reencounter = { g: Game; t?: Piece }
const sisyphusProtocolOnPassIceChoice = ask({ card: 'sisyphus_protocol', choose: 'reencounter-cost' },
  ({ g, p, t }: { g: Game; p: Piece; t: Piece | undefined }) => {
    const opts = [
      { value: 'decline', ...labeled(msg('Decline')) },
      ...(g.money('corp') ? [{ value: 'pay', ...labeled(msg('Pay 1 credit')) }] : []),
      ...(g.corp.hand.length ? [{ value: 'trash', ...labeled(msg('Trash from HQ')) }] : []),
    ]
    return g.choose('corp', msg('Encounter {0} again?', cardName(t!.card.title)), opts, p, 'mode')
  },
  function* ({ g, t }, answer): Flow {
    if (!answer) return
    if (g.money('corp') && answer === 1) return yield* follow(g.fund('corp', 1), sisyphusPaid, { g, t })
    return yield* sisyphusTrashTarget({ g, t })
  })

const sisyphusTrashTarget = ask({ card: 'sisyphus_protocol', choose: 'trash-from-hq' },
  ({ g }: { g: Game; t: Piece | undefined }) => g.pick('corp', msg('Trash from HQ'), g.corp.hand, false, undefined, { purpose: 'trash' }),
  function* (data, q?: Piece): Flow {
    return yield* follow(data.g.trash(q!), sisyphusPaid, data)
  })

const sisyphusPaid = after({ card: 'sisyphus_protocol', do: 'encounter-passed-ice' }, function* ({ g, t }: Reencounter): Flow {
  if (t?.rezzed) return yield* g.encounterIce(t)
})

const stokeRevealConfirm = ask({ card: 'stoke_the_embers', choose: 'reveal-installed-agenda' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Reveal Stoke the Embers?'), p),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    g.revealCards('corp', [p])
    return yield* follow(advance(outsideHQBonus.counters)(g, p), stokeBonus, { g, p })
  })

const stokeBonus = result({ card: 'stoke_the_embers', do: 'gain-credits-from-card', amount: outsideHQBonus.credits })

const basaltRecoverConfirm = ask({ card: 'the_basalt_spire', choose: 'recover-card' },
  ({ g, p }: CardContext) => g.yes('corp', msg('Recover a card?'), p),
  function* ({ g, p }, accepted): Flow {
    if (accepted) return yield* take(g, p)
  })

const kingmakingScoreChoice = ask({ card: 'kingmaking', choose: 'draw-count' },
  ({ g, p }: CardContext) => g.choose('corp', msg('How many cards?'),
    ['0', '1', '2', '3'].map(value => ({ value, ...labeled(msg(value)) })), p, 'draw'),
  function* ({ g, p }, answer): Flow {
    return yield* follow(g.draw('corp', answer), kingmakingScoreAfterDraw, { g, p })
  })

const stokeTheEmbersScoreAfterAdvance1 = result({ card: 'stoke_the_embers', do: 'gain-credits-from-card', amount: 3 })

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

const theBasaltSpireAbilitiesAfterTrash = after({ card: 'the_basalt_spire', do: 'recover-from-archives' },
  function* ({ g, p }: CardContext): Flow {
    yield* take(g, p)
  })

const advanceInstalled = after({ card: 'slash_and_burn_agriculture', do: 'advance-installed-card', amount: 2 },
  ({ g, p }: CardContext) => advance(2, true)(g, p))

const installFromHQ = after({ card: 'eminent_domain', do: 'install-and-rez-from-hq', discount: 5 },
  eminentDomainHandAbilitiesTarget)

function* liberationAgendaBruiseAfterPsiDifferent({ g, p }: CardContext, different: boolean): Flow {
  yield* g.damage(bruiseDamage, different ? 'core' : 'net', p)
}

const stegodonMkIvOnRunStartAfterDerez = result({ card: 'stegodon_mk_iv', do: 'gain-credits-from-card', amount: 1 })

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

const kingmakingScoreAfterDraw = after({ card: 'kingmaking', do: 'offer-agenda-for-score-area' },
  function* ({ g, p }: CardContext): Flow {
    return yield* kingmakingScoreTarget({ g, p })
  })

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
    g.corp.hand.filter((t) => t.card.type === 'agenda' && (t.card.points ?? 0) <= 1),
    true,
    p,
  ),
  function* ({ g }, t): Flow {
    if (t) g.addToScore(t)
  })

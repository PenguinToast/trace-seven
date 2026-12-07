import { after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { orderAs } from '../../api.ts'
import type { Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { psi } from '../shared/events.ts'
import { selectCards } from '../shared/selection.ts'
import * as corpTiming from '../shared/corpTiming.ts'
import { advance, agendaLimit, both, count, derez, free, iceAt, installRez, isCorp, once, paid } from '../shared/extras.ts'

const outsideHQBonus = { counters: 1, credits: 2 }

const take: Effect = function* (g, p) {
  return yield* follow(g.pick('corp', msg('Add a card to HQ'), g.corp.discard, false, p, { purpose: 'recover' }), liberationAgendaTakeAfterPick, { g })
}

const rezzedElsewhere = (g: Game) =>
  g.installed('corp').filter(t => t.rezzed && t.server !== g.run!.server && t.card.type === 'ice')

const laboratorySite = (g: Game, p: Piece) => g.servers.find(s => p.marks['ice:' + s.id] === g.serial)

const expendEffects: Record<string, Effect> = {
  slash_and_burn_agriculture: advance(2, true),
  eminent_domain: function* (g, p) {
    return yield* follow(g.pick(
      'corp',
      msg('Install and rez with 5 credits off'),
      installRez(g, g.corp.hand),
      false,
      p,
      { purpose: 'install' },
    ), eminentDomainHandAbilitiesAfterPick, { g })
  },
}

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

const bruise: Effect = function* (g, p) {
  return yield* follow(g.tag(1), liberationAgendaBruiseAfterTag, { g, p })
}

const fujiiDamage = 2

export const agendaCards: Record<string, Definition> = {
  salvo_testing: {
    scoreEffect: 'corp',
    on: {
      score: function* (g, p) {
        return yield* follow(g.yes('corp', msg('Do 1 core damage?'), p), salvoTestingOnScoreAfterYes, { g, p })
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
        return yield* follow(g.pick('corp', msg('Derez to gain 1 credit'), rezzedElsewhere(g), true, p), stegodonMkIvOnRunStartAfterPick, { g, p })
      }),
    },
  },
  fujii_asset_retrieval: {
    ai: { stealDamage: { base: fujiiDamage } },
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
        return yield* follow(g.yes('corp', msg('Spend 1 counter to rez up to 2 ice for free? Derez 2 here at turn end.'), p), lightningLaboratoryOnRunStartAfterYes, { g, p, server })
      },
      turnEnd: orderAs((g, p) => laboratorySite(g, p)?.ice.some(t => t.rezzed) ? undefined : 'noTargets', function* (g, p) {
        const site = laboratorySite(g, p)
        if (!site) return
        const ice = site.ice.filter(t => t.rezzed)
        return yield* follow(selectCards(g, 'corp', msg('Derez ice protecting {0}', serverName(site.label)), ice, 2, {
          focus: p, purpose: 'derez', verb: 'Derez',
          hint: msg('Choose any 2 rezzed ice on this server.'),
        }), lightningLaboratoryOnTurnEndAfterSelectCardsPicked, { g, p })
      }),
    },
  },
  see_how_they_run: { score: bruise },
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
        const opts = [
          { value: 'decline', ...labeled(msg('Decline')) },
          ...(g.money('corp') ? [{ value: 'pay', ...labeled(msg('Pay 1 credit')) }] : []),
          ...(g.corp.hand.length ? [{ value: 'trash', ...labeled(msg('Trash from HQ')) }] : []),
        ]
        if (opts.length === 1) return
        return yield* follow(g.choose('corp', msg('Encounter {0} again?', cardName(t!.card.title)), opts, p, 'mode'), sisyphusProtocolOnPassIceAfterChoose, { g, canPay: !!g.money('corp'), t })
      }),
    },
  },
  kingmaking: {
    score: function* (g, p) {
      return yield* follow(g.choose('corp', msg('How many cards?'),
        ['0', '1', '2', '3'].map(value => ({ value, ...labeled(msg(value)) })), p, 'draw'), kingmakingScoreAfterChoose, { g, p })
    },
  },
  stoke_the_embers: {
    ai: { outsideHQBonus },
    score: function* (g, p) {
      return yield* follow(advance(1)(g, p), stokeTheEmbersScoreAfterAdvance1, { g, p })
    },
    install: orderAs((_g, p) => p.marks.notHQ ? undefined : 'inert', function* (g, p) {
      if (p.marks.notHQ) return yield* follow(g.yes('corp', msg('Reveal Stoke the Embers?'), p), stokeReveal, { g, p })
    }),
  },
  eminent_domain: {
    handAbilities: handAbility,
    score: function* (g, p) {
      return yield* follow(g.yes('corp', msg('Search R&D to install and rez a card?'), p), eminentDomainScoreAfterYes, { g, p })
    },
  },
  the_basalt_spire: {
    turnLimits: [agendaLimit('Archives recovery')],
    smartStop: ctx => ctx.window === 'end-window' || corpTiming.approachingCentral(ctx) ||
      corpTiming.approachShortfall(ctx, 'cards'),

    score: count(2),
    steal: orderAs(g => g.corp.discard.length ? 'recover' : 'unavailable', function* (g, p) {
      if (g.corp.discard.length) return yield* follow(g.yes('corp', msg('Recover a card?'), p), basaltRecover, { g, p })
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

const liberationAgendaTakeAfterPick = after('liberation-agenda', 'take-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) g.move(t, 'hand')
  })

const handAbilityExecAfterFund = after('handAbility', 'exec-after-fund',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.revealCards('corp', [p])
    return yield* follow(g.trash(p, true), handAbilityExecAfterTrash, { g, p })
  })

const liberationAgendaBruiseAfterTag = after('liberation-agenda', 'bruise-after-tag',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(psi(g, p, { match: msg('Do 1 net damage'), differ: msg('Do 1 core damage') }), liberationAgendaBruiseAfterPsiDifferent, { g, p })
  })

const salvoTestingOnScoreAfterYes = after('salvo_testing', 'on-score-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) yield* g.damage(1, 'core', p)
  })

const stegodonMkIvOnRunStartAfterPick = after('stegodon_mk_iv', 'on-run-start-after-pick',
  function* ({ g, p }: { g: Game; p: Piece }, q: Piece | undefined): Flow {
    if (q) {
      p.marks.used = g.serial
      return yield* follow(derez(g, q), stegodonMkIvOnRunStartAfterDerez, { g, p })
    }
  })

const oracleThinktankAbilitiesExecAfterRemoveTags = after('oracle_thinktank', 'abilities-exec-after-remove-tags',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    g.move(p, 'deck')
    g.shuffle('corp')
  })

const lightningLaboratoryOnRunStartAfterYes = after('lightning_laboratory', 'on-run-start-after-yes',
  function* ({ g, p, server }: { g: Game; p: Piece; server: string }, answer: boolean): Flow {
    if (!answer) return
    p.counters.agenda--
    g.log(L.corp(L.text('Corp spends {counter} to rez ice for free', { counter: L.counter(1, 'agenda') }), L.card(p.card.title)))
    p.marks.used = g.serial
    p.marks['ice:' + server] = g.serial
    const ice = iceAt(g, server).filter(t => !t.rezzed)
    return yield* follow(selectCards(g, 'corp', msg('Rez up to 2 pieces of ice for free'), ice, 2, {
      focus: p, optional: true, verb: 'Rez',
      hint: msg('At turn end, choose any 2 pieces of ice on this server to derez.'),
    }), lightningLaboratoryOnRunStartAfterSelectCardsPicked, { g })
  })

const lightningLaboratoryOnTurnEndAfterSelectCardsPicked = after('lightning_laboratory', 'on-turn-end-after-select-cards-picked',
  function* ({ g, p }: { g: Game; p: Piece }, picked: Piece[]): Flow {
    return yield* derezLaboratoryIce({ g, p, picked })
  })

type Laboratory = { g: Game; p: Piece; picked: Piece[] }
const afterLaboratoryIce = after('lightning_laboratory', 'derezIce', derezLaboratoryIce)
function* derezLaboratoryIce(data: Laboratory): Flow {
  const ice = data.picked.shift()
  if (ice) return yield* follow(derez(data.g, ice), afterLaboratoryIce, data)
  delete data.p.marks.used
}

type Reencounter = { g: Game; t?: Piece }
const sisyphusProtocolOnPassIceAfterChoose = after('sisyphus_protocol', 'on-pass-ice-after-choose',
  function* ({ g, canPay, t }: Reencounter & { canPay: boolean }, answer: number): Flow {
    if (!answer) return
    if (canPay && answer === 1) return yield* follow(g.fund('corp', 1), sisyphusPaid, { g, t })
    return yield* follow(g.pick('corp', msg('Trash from HQ'), g.corp.hand, false, undefined, { purpose: 'trash' }), sisyphusTrash, { g, t })
  })

const sisyphusTrash = after('sisyphus_protocol', 'trashCost', function* (data: Reencounter, q?: Piece): Flow {
  return yield* follow(data.g.trash(q!), sisyphusPaid, data)
})

const sisyphusPaid = after('sisyphus_protocol', 'paid', function* ({ g, t }: Reencounter): Flow {
  if (t?.rezzed) return yield* g.encounterIce(t)
})

const stokeReveal = after('stoke_the_embers', 'reveal', function* ({ g, p }: { g: Game; p: Piece }, accepted: boolean): Flow {
  if (!accepted) return
  g.revealCards('corp', [p])
  return yield* follow(advance(outsideHQBonus.counters)(g, p), stokeBonus, { g, p })
})

const stokeBonus = after('stoke_the_embers', 'outsideHQ', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  return yield* g.gainFrom(p, outsideHQBonus.credits)
})

const basaltRecover = after('the_basalt_spire', 'recover', function* ({ g, p }: { g: Game; p: Piece }, accepted: boolean): Flow {
  if (accepted) return yield* take(g, p)
})

const kingmakingScoreAfterChoose = after('kingmaking', 'score-after-choose',
  function* ({ g, p }: { g: Game; p: Piece }, answer: number): Flow {
    return yield* follow(g.draw('corp', answer), kingmakingScoreAfterDraw, { g, p })
  })

const stokeTheEmbersScoreAfterAdvance1 = after('stoke_the_embers', 'score-after-advance1',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.gainFrom(p, 3)
  })

const eminentDomainHandAbilitiesAfterPick = after('eminent_domain', 'hand-abilities-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) yield* g.installAndRez(t, 5)
  })

const eminentDomainScoreAfterYes = after('eminent_domain', 'score-after-yes',
  function* ({ g, p }: { g: Game; p: Piece }, answer: boolean): Flow {
    if (answer) {
      return yield* follow(g.pick(
        'corp',
        msg('Install and rez for free'),
        installRez(g, g.corp.deck),
        true,
        p,
        { purpose: 'install' },
      ), eminentDomainScoreAfterPick, { g })
    }
  })

const theBasaltSpireAbilitiesAfterTrash = after('the_basalt_spire', 'abilities-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* take(g, p)
  })

const handAbilityExecAfterTrash = after('handAbility', 'exec-after-trash',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* expendEffects[p.id](g, p)
  })

const liberationAgendaBruiseAfterPsiDifferent = after('liberation-agenda', 'bruise-after-psi-different',
  function* ({ g, p }: { g: Game; p: Piece }, different: boolean): Flow {
    yield* g.damage(1, different ? 'core' : 'net', p)
  })

const stegodonMkIvOnRunStartAfterDerez = after('stegodon_mk_iv', 'on-run-start-after-derez',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    yield* g.gainFrom(p, 1)
  })

const lightningLaboratoryOnRunStartAfterSelectCardsPicked = after('lightning_laboratory', 'on-run-start-after-select-cards-picked',
  function* ({ g }: { g: Game }, picked: Piece[]): Flow {
    yield* g.rezFreeGroup(picked)
  })

const kingmakingScoreAfterDraw = after('kingmaking', 'score-after-draw',
  function* ({ g, p }: { g: Game; p: Piece }): Flow {
    return yield* follow(g.pick(
      'corp',
      msg('Add an agenda to your score area'),
      g.corp.hand.filter((t) => t.card.type === 'agenda' && (t.card.points ?? 0) <= 1),
      true,
      p,
    ), kingmakingScoreAfterPick, { g })
  })

const eminentDomainScoreAfterPick = after('eminent_domain', 'score-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    g.shuffle('corp')
    if (t) yield* free(g, t)
  })

const kingmakingScoreAfterPick = after('kingmaking', 'score-after-pick',
  function* ({ g }: { g: Game }, t: Piece | undefined): Flow {
    if (t) g.addToScore(t)
  })

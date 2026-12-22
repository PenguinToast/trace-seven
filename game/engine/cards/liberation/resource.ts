import { needUntagged } from '../shared/events.ts'
import { accessQuota } from '../../access.ts'
import { isTagged, needPayment } from '../../requirements.ts'
import { needUnused, needEncounter } from '../../activated.ts'
import { needStrength } from '../../breakRequirements.ts'
import { publicCondition, publicQuestion } from '../../publicQuestion.ts'
import { abilityLabels } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, joinMessages, labeled, msg } from '../../messages.ts'
import { clickAmount, combinedCost, describe, termsOffer } from '../../actionTerms.ts'
import { income, removeTag, takeTag } from '../shared/abilityRules.ts'
import { abilityMode, duringRun, optionalWhen, orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece } from '../../api.ts'
import { turnLimit } from '../../turnLimits.ts'
import {
  needRemote,
  C,
  R,
  ability,
  both,
  breachMain,
  earned,
  ice,
  loaded,
  main,
  onStart,
  once,
  own,
  ownRun,
  power,
  remote,
  trashMode,
  startCredit,
  threat,
  used,
} from '../shared/resources.ts'
import { deliberateRun, grantAccess, replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { click } from '../shared/click.ts'
import { depletePower } from '../shared/rig.ts'
import * as runnerTiming from '../shared/runnerTiming.ts'

const muralTargets = (g: Game) => g.rig.filter(t => g.subtype(t, 'trojan') && !g.subtype(t, 'virus'))

const archivesAccess = { from: 'archives', breach: 'rd', bonus: 1, threat: 3, clicks: 1, tags: 1 } as const
const archivesTag = msg('Take {0} tag', archivesAccess.tags)
const hqAccess = { from: 'hq', breach: 'rd', bonus: 1, clicks: 2 } as const
const hannah = { runClicks: 1, extraClicks: 2 }
const crewCost = 2, crewReduction = 2, crewThreshold = 0
const friendIncome = { 'remove-tag': income(R, 5), 'take-tag': income(R, 9) }
const trashCost = msg('trash this card')
const oncePerTurn = msg('Once per turn')
const breachRDInstead = msg('Breach {0} instead', msg('R&D'))

const alternateRAndD = (bonus: number): Effect =>
  function* (g, p) {
    replaceBreach(g, p, 'rd')
    grantAccess(g, bonus)
    yield* g.breach('rd')
  }

const drainCorp = publicQuestion({ card: 'amelia_earhart', choose: 'trash-to-drain-corp' }, {
  offer: ({ g, p }) => g.yes(R, msg('Trash {0} to drain 10 credits?', cardName(p)), p),
  resolve: function* ({ g, p }, answer): Flow {
    if (answer) {
      return yield* ameliaEarhartRule.resolve({ g }, g.trash(p))
    }
  },
})

const recoverTrojan = publicQuestion({ card: 'urban_art_vernissage', choose: 'return-trojan-to-grip' }, {
  publicTargets: true,
  order: g => muralTargets(g).length ? undefined : 'unavailable',
  offer: ({ g, p }) => g.pick(
    R,
    msg('Return a non-virus trojan to the grip?'),
    muralTargets(g),
    true,
    p,
    { purpose: 'recover', verb: 'To grip' },
  ),
  resolve: function* ({ g, p }, q): Flow {
    if (q) {
      return yield* urbanArtVernissageRule.resolve({ g, p }, g.uninstall(q, 'hand'))
    }
  },
})

export const resourceCards: Record<string, Definition> = {
  eru_ayase_pessoa: {
    ai: { playsTagged: true, alternateAccess: archivesAccess },
    turnLimits: [turnLimit('Archives run')],
    breachPreview: archivesAccess,
    accessBonus: (g, _p, { success, server }) =>
      success === archivesAccess.from && server === archivesAccess.breach && threat(g) >= archivesAccess.threat ? archivesAccess.bonus : 0,
    abilities: ability(
      {
        effect: msg('Run Archives'), cue: 'run', cost: archivesTag,
        detail: joinMessages([oncePerTurn, breachRDInstead, joinMessages([
          msg('Threat {0}', archivesAccess.threat), msg('Access +{0}', archivesAccess.bonus),
        ], ' → ')]),
      },
      deliberateRun(s => s.id === archivesAccess.from, { additionalCost: archivesTag, oncePerTurn: true },
        (g, p) => eruAyasePessoaRule.resolve({ g, p }, g.tag(archivesAccess.tags, true))),
      archivesAccess.clicks,
      needUnused,
    ),
    when: {
      replaceBreach: (g, p) => ownRun(g, p) && g.run?.server === archivesAccess.from,
      breach: (g) => threat(g) >= archivesAccess.threat && g.run?.server === archivesAccess.from && !!g.run.flags['breaching:rd'],
    },
    on: {
      replaceBreach: alternateRAndD(0),
      breach: orderAs('fixed', function* (g) {
        grantAccess(g, archivesAccess.bonus)
      }),
    },
  },
  hannah_wheels_pilintra: {
    ai: { clearTag: { clicks: 1, credits: 0 } },
    turnLimits: [turnLimit('Remote run')],
    abilities: both(
      abilityMode(
        'run',
        ability(
          {
            effect: msg('Run a remote'), cue: 'run', regainClicks: true,
            detail: joinMessages([oncePerTurn, msg('Take 1 tag if the run is unsuccessful.')]),
          },
          runOn('hannah_wheels_pilintra', s => remote(s.id), {
            prompt: msg('Run a remote'),
            refund: hannah.runClicks,
            oncePerTurn: true,
          }),
          hannah.runClicks,
          (g, p) => needUnused(g, p) ?? needRemote(g),
        ),
      ),
      abilityMode(
        'extra-clicks',
        ability(
          describe(abilityLabels.hannah_wheels_pilintra['extra-clicks'], {
            effect: msg('Gain {0} and remove 1 tag', clickAmount(hannah.extraClicks)), cue: 'trash', cost: trashCost,
          }),
          function* (g, p) {
            return yield* hannahWheelsPilintraRule.resolve({ g, p }, g.trash(p))
          },
          1,
        ),
      ),
    ),
    when: { runEnd: ownRun },
    on: {
      runEnd: orderAs(g => g.run?.successful ? 'inert' : undefined, function* (g) {
        if (!g.run!.successful && !g.run!.flags.noSuccess && !g.run!.flags.vanished) yield* g.tag(1)
      }),
    },
  },
  lago_paranoa_shelter: {
    ai: { optional: { kind: 'millToDraw', mill: 1 } },
    turnLimits: [turnLimit('Draw on root install', g => g.flags.installedRoot)],
    when: { install: (g, p, t) => t?.owner === C && !!t.server && !ice(t) && g.flags.installedRoot === 1 },
    on: {
      install: function* (g, p) {
        if (g.runner.deck.length) return yield* shelterDiscardConfirm({ g, p })
      },
    },
  },
  debbie_downtown_moreira: {
    install: orderAs(g => threat(g) >= 4 ? 'fixed' : 'noTargets', function* (g, p) {
      if (threat(g) >= 4) g.store(p, 2, 'install')
    }),
    when: { played: (g, p, t) => t?.card.type === 'event' && g.subtype(t, 'run') },
    on: { played: startCredit },
    creditFor: (g, p) => duringRun(g) && ownRun(g, p),
    abilities: click(
      { effect: msg('Run any server'), cue: 'run', detail: msg('You can spend hosted credits during this run.') },
      msg('Run'),
      runOn('debbie_downtown_moreira', undefined, { prompt: msg('Run a server') }),
      undefined, { dynamic: 'resource-action' },
    ),
  },
  beatriz_friere_gonzalez: {
    quickAbility: { badge: msg('Run HQ') },
    ai: { alternateAccess: hqAccess },
    breachPreview: hqAccess,
    accessBonus: (g, p, { success, server }) =>
      success === hqAccess.from && server === hqAccess.breach && g.run?.source === p ? hqAccess.bonus : 0,
    abilities: ability(
      {
        effect: msg('Run HQ'), cue: 'run',
        detail: joinMessages([breachRDInstead, msg('Access +{0}', hqAccess.bonus)]),
      },
      runAt(hqAccess.from),
      hqAccess.clicks,
    ),
    when: { replaceBreach: (g, p) => ownRun(g, p) && g.run?.server === hqAccess.from },
    on: { replaceBreach: alternateRAndD(hqAccess.bonus) },
  },
  urban_art_vernissage: {
    creditFor: (_g, _p, k) => k === 'install',
    ...onStart(recoverTrojan),
  },
  arruaceiras_crew: {
    turnLimits: [turnLimit('Strength reduction')],
    smartStop: runnerTiming.canAffectIce,
    iceRemoval: (g, p, ice) => ({
      threshold: g.money(R) >= crewCost && !g.mod('cannotTrash', ice) ? crewThreshold : undefined,
      reduction: once(g, p) ? crewReduction : 0,
    }),
    abilities: both(
      abilityMode(
        'weaken',
        ability(
          describe(abilityLabels.arruaceiras_crew.weaken, {
            effect: msg('Ice gets −{0} strength', crewReduction), cue: 'weaken', cost: msg('Take 1 tag'),
            detail: joinMessages([oncePerTurn, msg('Until this encounter ends')]),
          }),
          function* (g, p) {
            used(g, p)
            return yield* arruaceirasCrewRule.resolve({ cost: 'tag', g }, g.tag(1, true))
          },
          0,
          (g, p) => needEncounter(g) ?? needUnused(g, p),
        ),
      ),
      abilityMode(
        'trash',
        ability(
          {
            effect: msg('Trash the encountered ice'), cue: 'trash',
            cost: combinedCost(msg('Pay {0}₡', crewCost), trashCost),
            detail: msg('Strength {0} or less', crewThreshold),
          },
          function* (g, p) {
            const t = g.run!.ice!
            return yield* arruaceirasCrewRule.resolve({ cost: 'credits', g, p, t }, g.fund(R, crewCost))
          },
          0,
          (g, p) => needEncounter(g) ?? needStrength(g, p, crewThreshold) ?? needPayment(g, R, crewCost),
        ),
      ),
    ),
  },
  friend_of_a_friend: {
    runnerPayoff: { credits: true },
    ai: { clearTag: { clicks: -1, credits: friendIncome['remove-tag'].amount } },
    abilities: both(
      trashMode('remove-tag', { ...friendIncome['remove-tag'].terms, detail: removeTag.terms.effect },
        (state, payment) => friendOfAFriendRule.resolve(state, payment), 1),
      trashMode('take-tag', { ...friendIncome['take-tag'].terms, detail: takeTag.terms.effect },
        ({ ability, g }, payment) => friendOfAFriendRule.resolve({ ability, g }, payment), 1, needUntagged),
    ),
  },
  manuel_lattes_de_moura: {
    ai: { playsTagged: true, access: { when: 'tagged', cards: 1 } },
    accessBonus: (_g, _p, { tagged }) => Number(tagged),
    when: { breach: (g) => isTagged(g) && breachMain(g) },
    on: {
      breach: orderAs('fixed', function* (g) {
        grantAccess(g)
      }),
    },
    mod: {
      trashResource: (g, p, t) => (p === t && threat(g) >= 3 ? 1 : 0),
    },
  },
  amelia_earhart: {
    chargeBefore: (_g, p, window) => window === 'start-window' && p.counters.power === 2,
    when: {
      runEnd: (g) => main(g.run!.server) && g.run!.accessed >= 3,
      turnStart: publicCondition((g, p) => own(g, p) && power(p) >= 3),
    },
    on: {
      runEnd: earned,
      turnStart: drainCorp,
    },
  },
  juli_moreira_lee: {
    turnLimits: [turnLimit('Click refund', g => g.flags.resourceActions)],
    install: loaded(4, 'power'),
    when: { action: (g, p) => own(g, p) && !!g.flags.resourceAction && g.flags.resourceActions === 1 && !depletePower.need(p) },
    on: {
      action: function* (g, p) {
        g.changeClicks('runner', 1, p)
        yield* depletePower.pay(g, p)
      },
    },
  },
  pretty_mary_da_silva: {
    ai: { access: { server: 'rd', when: 'multiaccess', cards: 1 } },
    extraOnMultiAccess: true,
    when: {
      accessCount: (g) => !!g.run?.flags['breaching:rd'] && accessQuota(g, 'rd') >= 2,
    },
    on: {
      accessCount: function* (g, p) {
        return yield* prettyMaryDaSilvaOnAccessCountConfirm({ g, p })
      },
    },
  },
  valentina_ferreira_carvalho: {
    runnerPayoff: { credits: true },
    when: { removeTag: (g) => !g.flags.corpRemovedTag },
    on: {
      removeTag: orderAs('fixed', function* (g) {
        g.gain(R, 1)
      }),
    },
    install: optionalWhen((g, p) => threat(g) >= 3 && own(g, p), function* (g, p) {
      return yield* valentinaFerreiraCarvalhoInstallChoice({ g, p })
    }),
  },
}

const eruAyasePessoaRule = cardRule('eru_ayase_pessoa', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  yield* g.makeRun(archivesAccess.from, p)
}, child => child.tag)

const hannahWheelsPilintraRule = cardRule('hannah_wheels_pilintra', function* ({ g, p }: CardContext): Flow {
    g.changeClicks('runner', hannah.extraClicks, p)
    yield* g.removeTags(1, p)
  }, child => child.trash)

type ArruaceirasCrewProgress =
  | { g: Game; cost: 'tag' }
  | { g: Game; p: Piece; t: Piece; cost: 'credits' }
  | { g: Game; target: Piece; cost: 'trash' }
const arruaceirasCrewRule = cardRule('arruaceiras_crew', function* (state: ArruaceirasCrewProgress): Flow {
  switch (state.cost) {
    case 'tag': {
      const { g } = state
      g.boost(g.run!.ice!, -crewReduction)
      return
    }
    case 'credits': {
      const { g, p, t } = state
      return yield* arruaceirasCrewRule.resolve({ cost: 'trash', g, target: t }, g.trash(p))
    }
    case 'trash': {
      const { g, target } = state
      yield* g.trash(target, true)
      return
    }
  }
}, child =>
  child.tag ? { cost: 'tag' } :
  child.paying ? { cost: 'credits' } :
  child.trash ? { cost: 'trash' } :
  false)

type FriendOfAFriendProgress =
  | CardContext & { ability: 'remove-tag' }
  | { g: Game; ability: 'take-tag' }
const friendOfAFriendRule = cardRule('friend_of_a_friend', function* (state: FriendOfAFriendProgress): Flow {
  friendIncome[state.ability].apply(state.g)
  if (state.ability === 'remove-tag') yield* removeTag.apply(state.g, state.p)
  else yield* takeTag.apply(state.g)
}, child => child.trash)

const prettyMaryDaSilvaOnAccessCountConfirm = ask({ card: 'pretty_mary_da_silva', choose: 'extra-rd-access' },
  ({ g, p }: CardContext) => g.yes(R, msg('Access an additional R&D card?'), p),
  function* ({ g }, answer): Flow {
    if (answer) grantAccess(g)
  })

const valentinaIncome = income(R, 2)
const valentinaFerreiraCarvalhoInstallChoice = ask({ card: 'valentina_ferreira_carvalho', choose: 'gain-credits-or-remove-tag' },
  ({ g, p }: CardContext) => {
    const choices = [
      { value: 'gain', ...termsOffer(valentinaIncome.terms) },
      ...(g.runner.tags ? [{ value: 'remove-tag', ...labeled(removeTag.terms.effect) }] : []),
      { value: 'decline', ...labeled(msg('Decline')) },
    ]
    return g.choose(R, cardName(p), choices, p)
  },
  function* ({ g, p }, answer): Flow {
    if (answer === 0) valentinaIncome.apply(g)
    if (answer === 1 && g.runner.tags) yield* removeTag.apply(g, p)
  })

const urbanArtVernissageRule = cardRule('urban_art_vernissage', function* ({ g, p }: { g: Game; p: Piece }): Flow {
  g.store(p, 2)
}, child => child.uninstall)

const ameliaEarhartRule = cardRule('amelia_earhart', function* ({ g }: { g: Game }): Flow {
  g.gain('corp', -10)
}, child => child.trash)

const shelterDiscardConfirm = ask({ card: 'lago_paranoa_shelter', choose: 'trash-top-of-stack-to-draw' },
  ({ g, p }: CardContext) => g.yes(R, msg('Trash the top of your stack to draw a card?'), p, 'optional'),
  function* ({ g }, accepted): Flow {
    if (accepted) return yield* lagoParanoaShelterRule.resolve({ g }, g.trash(g.runner.deck[0]))
  })

const lagoParanoaShelterRule = cardRule('lago_paranoa_shelter', function* ({ g }: { g: Game }): Flow {
  yield* g.draw('runner', 1)
}, { owns: child => child.trash })

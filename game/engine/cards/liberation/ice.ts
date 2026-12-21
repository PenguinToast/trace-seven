import { affordableSite } from '../../installPlan.ts'
import { isTagged, needRemovableTag, tagCount } from '../../requirements.ts'
import { def } from '../../pieces.ts'
import { activated } from '../../activated.ts'
import { clickAmount, describe, termsOffer } from '../../actionTerms.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import { publicQuestion } from '../../publicQuestion.ts'
import { choiceLabels, liabilityLabels } from '../modeLabels.ts'
import { derez } from '../shared/extras.ts'
import { expend } from '../shared/expend.ts'
import { publishRez } from '../../effects.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, catalogKey, labeled, msg, serverName } from '../../messages.ts'
import { choiceLabel, primaryIceKinds, primaryIceSets } from '../../gameplayMessages.ts'
import { turnLimit } from '../../turnLimits.ts'
import { risk } from '../../encounterData.ts'
import { orderAs } from '../../api.ts'
import type { CardContext, Definition, Effect, Flow, Game, Piece, RezPayment, RuleChoice, Run, Site } from '../../api.ts'
import {
  arrow,
  adv,
  attacked,
  click,
  canPayIceDamage,
  core,
  defenses,
  eSub,
  grantSub,
  eligible,
  end,
  gain,
  gainThen,
  is,
  loseClickAndCredit,
  loss,
  mayDraw,
  net,
  oncePass,
  payOr,
  spendOr,
  tag,
  threat,
  trash,
  trashProgram,
  trashResourceOrHardware,
  trashHandFor,
  trashNonSpecialist,
  upAll,
  when,
} from '../shared/ice.ts'

const knightThreat = 4
const phoneutriaPass = { tagAtGrip: 4 }
const liability: Definition['additionalRezCost'] = function* (g, p) {
  // Counting as tagged does not supply a counter to remove as a cost.
  const canRemove = g.timingVersion < 11 ? isTagged(g) : !needRemovableTag(g)
  if (!canRemove) return publishRez({ kind: 'bad-publicity' })
  return yield* onLiabilityChoice({ g, p })
}

const onLiabilityChoice = ask({ mechanic: 'rez', choose: 'bad-publicity-or-remove-tag' },
  ({ g, p }: CardContext) => g.choose(
    'corp',
    cardName(p),
    [
      { value: 'publicity', ...labeled(liabilityLabels.publicity) },
      { value: 'tag', ...labeled(liabilityLabels.tag) },
    ],
    p,
  ),
  function* (_, answer): Flow<RezPayment> {
    return publishRez({ kind: answer === 1 ? 'remove-tag' : 'bad-publicity' })
  })

const trashForEnd = risk({ end: 'conditional' }, trashHandFor('boto', msg('Trash a card from HQ to end the run')))

const attini = (arrow: number) => payOr('attini', arrow, 2, 'net1')

const sorocaban = (type: 'program' | 'resource' | 'hardware'): Effect =>
  risk({ trash: true }, function* (g, p) {
    if (g.run?.boosts['spent:' + p.uid] && (g.legacyChoices || def(p).singleRigTrash && g.run.phase === 'encounter-ice')) return
    return yield* liberationIceSorocabanTarget({ g, p, type })
  })

const multi = (t: string, fx: Effect) => when((g, p) => g.subtype(p, t), fx)

const returnDescent = publicQuestion({ card: 'descent', choose: 'return-to-hq' }, {
  canAsk: g => g.active === 'corp',
  order: g => g.active === 'corp' ? undefined : 'inert',
  offer: ({ g, p }) => g.yes('corp', msg('Add {0} to HQ?', cardName(p)), p),
  resolve: function* ({ g, p }, accepted): Flow {
    if (accepted) return yield* g.uninstall(p, 'hand')
  },
})

const micToll = 1
const micOffer = termsOffer({
  effect: msg('End the run'), cost: trashSelf.cost,
  detail: msg('The Runner may spend {0} to continue.', clickAmount(micToll)),
})

export const iceCards: Record<string, Definition> = {
  ablative_barrier: {
    rez: when(
      (g, p) => attacked(g, p) && threat(g) >= 3,
      function* (g, p) {
        return yield* ablativeBarrierRezTarget({ g, p })
      },
    ),
    subs: [end],
  },
  jaguarundi: {
    demandsRunnerClicks: g => threat(g) >= 4,
    when: { encounter: g => threat(g) >= 4 },
    encounter: spendOr('jaguarundi', 'tag'),
    subs: [tag(), when((g) => isTagged(g), core())],
  },
  m_i_c: {
    demandsRunnerClicks: () => true,
    smartStop: ({ game, window }) => {
      // Demand a click after the Runner spends on a break and before other subs resolve.
      return (
        window === 'approach-server' || (window === 'encounter-ice' && !!game.run?.subs.some((s) => s.broken))
      )
    },

    abilities: activated({
      terms: micOffer.terms,
      need: (g, p) => attacked(g, p) ? undefined : msg('Only during a run on this server.'),
    }, (g, p) => [
      {
        kind: 'ability',
        card: p.uid,
        ...micOffer,
        exec: function* () {
          return yield* mICRule.resolve({ g, p }, trashSelf.pay(g, p))
        },
      },
    ]),
    subs: [click, click, end],
  },
  attini: { blocksSubSpending: g => threat(g) >= 3, subs: [attini(1), attini(2), attini(3)] },
  phoneutria: {
    ai: { passIce: phoneutriaPass },
    when: { passIce: (g, p, t) => p === t },

    on: { passIce: oncePass(when((g) => g.runner.hand.length >= phoneutriaPass.tagAtGrip, tag())) },
    subs: [net(1), net(1)],
  },
  tatu_bola: {
    ai: { passIce: { swap: true } },
    when: { passIce: (g, p, t) => p === t },

    on: {
      passIce: oncePass(function* (g, p) {
        return yield* tatuBolaOnPassIceTarget({ g, p })
      }),
    },
    subs: [end],
  },
  starlit_knight: {
    ai: { stopPerTagAtThreat: knightThreat },
    when: { encounter: g => threat(g) >= knightThreat },
    encounter: function* (g, p) {
      for (let i = tagCount(g); i > 0; i--) grantSub(g, p, eSub)
    },
    subs: [tag(), tag()],
  },
  virtual_service_agent: {
    ai: { runTag: 'passWithoutDecoder' },
    when: {
      passIce: (g, p, t) => p === t && g.run?.ice === p && !!g.run.subs.length &&
        !is(g.run.subs.find(s => s.native)?.by, 'decoder'),
    },
    on: { passIce: tag() },
    subs: [loss(1)],
  },
  tree_line: {
    ...expend({ effect: msg('Place 3 advancement counters on 1 installed piece of ice') }, function* (g, p) {
      return yield* treeLineTarget({ g, p })
    }),
    advanceable: true,
    strength: (g, p) => adv(p, g),
    subs: [gainThen(1, end)],
  },
  valentao: {
    additionalRezCost: liability,
    subs: [gain(2), loss(2), when((g) => g.corp.credits > g.runner.credits, end)],
  },
  lycian_multi_munition: {
    demandsRunnerClicks: (g, p) => g.subtype(p, 'code gate'),
    rezMarkPrefix: 'gained:',
    choice: (_g, p) => {
      const types = primaryIceKinds.filter(t => p.marks['gained:' + t])
      if (types.length) return { value: joinMessages(types.map(t => msg(t)), ' + '), effect: msg('Gains these subtypes until derezzed.') }
    },
    rez: function* (g, p) {
      return yield* lycianMultiMunitionRezChoice({ g, p })
    },
    on: { turnEnd: function* (g, p) { yield* derez(g, p) } },
    subs: [
      multi('code gate', loseClickAndCredit),
      multi('sentry', trashProgram),
      multi('barrier', gainThen(1, end)),
    ],
  },
  sorocaban_blade: { singleRigTrash: true, subs: (['resource', 'hardware', 'program'] as const).map(sorocaban) },
  boto: { trashHQ: end, strength: (g) => (threat(g) >= 4 ? 2 : 0), subs: [net(2), trashForEnd, trashForEnd] },
  cloud_eater: {
    when: { encounterEnd: (g, p, t) => p === t },

    rez: orderAs('fixed', function* (g, p) {
      p.marks.rez = g.serial
    }),
    on: {
      encounterEnd: oncePass(function* (g, p) {
        if (p.marks.rez !== g.serial) return
        if (cloudEaterOptions(g).length === 1) return yield* trash(g, p)
        return yield* cloudEaterOnEncounterEndChoice({ g, p })
      }),
    },
    subs: [trash, tag(2), net(3)],
  },
  tributary: {
    turnLimits: [turnLimit('Move ice', g => g.flags.runs)],
    when: { runStart: (g, p) => g.flags.runs === 1 },
    on: {
      runStart: function* (g, p) {
        const run = g.run!
        const origin = g.servers.find((s) => s.id === p.server)!,
          destination = g.servers.find((s) => s.id === run.server)!
        return yield* tributaryOnRunStartConfirm({ g, p, destination, origin, run })
      },
    },
    subs: [
      arrow(function* (g, p) {
        return yield* tributaryRule.resolve({ g, p, arrow: 1 }, mayDraw()(g, p))
      }, child => !!child.card || child.install || child.choosing('install-ice-from-hq', 'different-server')),
      upAll(2),
    ],
  },
  capacitor: {
    strength: (g) => (isTagged(g) ? 2 : 0),
    subs: [
      risk({ credit: true }, function* (g) {
        g.gain('corp', tagCount(g))
      }),
      end,
    ],
  },
  piranhas: {
    additionalRezCost: liability,
    subs: [mayDraw(), net(1), when((g) => g.corp.hand.length > g.runner.hand.length, end)],
  },
  seraph: {
    encounter: function* (g, p) {
      if (seraphOptions(g).length === 1) return yield* loss(seraphLoss)(g, p)
      return yield* seraphEncounterChoice({ g, p })
    },
    subs: [loss(3), net(2), tag()],
  },
  descent: {
    ...expend({ effect: msg('Draw 1 card'), detail: msg('Reveal up to 2 agendas in HQ and/or Archives and shuffle them into R&D'), cue: 'draw' }, function* (g, p) {
      return yield* descentRule.resolve({ g, p }, g.draw('corp', 1))
    }),
    on: {
      turnStart: returnDescent,
    },
    subs: [end],
  },
  hammer: {
    maxPrintedBreak: (g, p, t) =>
      is(t, 'killer')
        ? Infinity
        : 1 + g.run!.subs.filter((s) => s.native && s.broken && is(s.by, 'killer')).length,
    subs: [tag(), trashResourceOrHardware, trashNonSpecialist],
  },
  logjam: {
    advanceable: true,
    strength: (g, p) => adv(p, g),
    rez: orderAs('fixed', function* (g, p) {
      const types = new Set(g.corp.discard.filter((q) => q.faceup).map((q) => q.card.type))
      g.placeAdvancement(p, 1 + types.size, p)
    }),
    subs: [gainThen(2, end), end, end],
  },
}

const liberationIceSorocabanTarget = ask({ card: 'sorocaban_blade', choose: 'installed-card-to-trash' },
  ({ g, p, type }: { g: Game; p: Piece; type: string }) => g.pick('corp', msg('Trash one installed {0}', msg(catalogKey(type))), eligible(g, type), false, p, { purpose: 'trash' }),
  function* ({ g, p }, q): Flow {
    if (!q) return
    // Older saves already consumed the limit before the prevention window.
    if (g.legacyChoices && g.run) g.run.boosts['spent:' + p.uid] = 1
    yield* g.trash(q)
  })

const otherInstallServers = (g: Game, p: Piece, q: Piece, discount = 0) =>
  g.installServers(q).filter(s => s.id !== p.server && affordableSite(g, q, s.id, discount))

const ablativeBarrierRezTarget = ask({ card: 'ablative_barrier', choose: 'install-non-agenda' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install a non-agenda card'),
    [...g.corp.hand, ...g.corp.discard].filter((t) => !is(t, 'agenda') && g.canInstall(t) && otherInstallServers(g, p, t).length),
    true,
    p,
    { installDiscount: 0 },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* installElsewhereServer({ g, p, q })
  })

const demandClick = spendOr('m_i_c', 'end', micToll)
const mICRule = cardRule('m_i_c', function* ({ g, p }: CardContext): Flow {
    yield* demandClick(g, p)
  }, child => child.trash)

const tatuBolaOnPassIceTarget = ask({ card: 'tatu_bola', choose: 'swap-with-ice-from-hq' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Swap {0} with ice from HQ to gain 4₡?', cardName(p)),
    g.corp.hand.filter((t) => is(t, 'ice')),
    true,
    p,
    { verb: 'Swap in', declineLabel: msg('Keep {0}', cardName(p)),
      hint: msg('{0} returns to HQ. The new ice goes in its place, unrezzed, at no cost.', cardName(p)) },
  ),
  function* ({ g, p }, q): Flow {
    if (!q) return
    return yield* tatuBolaRule.resolve({ g }, g.swapCorpCard(p, q, 'hq'))
  })

const treeLineTarget = ask({ card: 'tree_line', choose: 'advance-ice' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Place 3 advancements on ice'), defenses(g), false, p, { purpose: 'advance' }),
  function* ({ g, p }, q): Flow {
    if (q) g.placeAdvancement(q, 3, p)
  })

const lycianMultiMunitionRezChoice = ask({ card: 'lycian_multi_munition', choose: 'ice-subtypes' },
  ({ g, p }: CardContext) => g.choose(
    'corp',
    msg('Choose ice subtypes'),
    primaryIceSets.map(types => ({
      value: types.toSorted().join('/'), ...choiceLabel({ kind: 'iceTypes', types }),
    })),
    p,
  ),
  function* ({ g, p }, answer): Flow {
    const types = primaryIceSets[answer]
    g.logBoard({ kind: 'subtype', uid: p.uid }, L.line('corp', 'ice', L.text('{card} gains {types}', { card: L.card(p), types: L.join(types.map(type => L.msg(type)), ', ') })))
    for (const name of primaryIceKinds) p.marks['gained:' + name] = Number(types.includes(name))
  })

const canPayIceTag = (g: Game) => g.cardPoolVersion < 6 || !g.mod('preventTagCost')
const cloudEaterOptions = (g: Game): RuleChoice[] => [
  { value: 'trash', ...describe(choiceLabels.cloud_eater.trash, {
    cue: 'trash', effect: msg('Trash an installed Runner card'),
    detail: msg(g.installed('runner').length ? 'Corp chooses' : 'No eligible installed card'),
  }) },
  ...(canPayIceTag(g) ? [{ value: 'tags', ...labeled(choiceLabels.cloud_eater.tags), subEffect: { tag: true as const } }] : []),
  ...(canPayIceDamage(g, 3, 'net') ? [{ value: 'net', ...labeled(choiceLabels.cloud_eater.net), subEffect: { damage: 3 } }] : []),
]
const cloudEaterOnEncounterEndChoice = ask({ card: 'cloud_eater', choose: 'trash-tags-or-damage' },
  ({ g, p }: CardContext) => g.choose(
    'runner',
    cardName(p),
    cloudEaterOptions(g),
    p,
    'mode',
  ),
  function* ({ g, p }, n): Flow {
    const mode = cloudEaterOptions(g)[n].value
    if (mode === 'trash') yield* trash(g, p)
    else if (mode === 'tags') yield* g.tag(2, true, p)
    else yield* g.damage(3, 'net', p, true)
  })

const tributaryOnRunStartConfirm = ask({ card: 'tributary', choose: 'move-to-outermost-position' },
  ({ g, p, destination, origin }: { g: Game; p: Piece; destination: Site; origin: Site; run: Run }) => g.yes('corp', {
    prompt: msg('Make {1} the first ice the Runner approaches on {0}?', serverName(destination.label), cardName(p)),
    yes: origin === destination ? msg('Move outermost') : msg('Move to {0}', serverName(destination.label)), no: msg('Leave in place'),
  }, p),
  function* ({ g, p, origin, destination, run }, answer): Flow {
    if (!answer) return
    const moved = destination.ice.at(-1) !== p
    origin.ice.splice(origin.ice.indexOf(p), 1)
    destination.ice.push(p)
    p.server = destination.id
    run.position = destination.ice.length
    if (moved) g.logBoard({ kind: 'move', uid: p.uid }, L.line('corp', 'ice',
      L.text('{card} moves to {server}', { card: L.card(p), server: L.server(destination) }), msg('Outermost')))
  })

const tributaryRule = cardRule('tributary', function* ({ g, p }: CardContext & { arrow: 1 }): Flow {
  return yield* tributarySubsTarget({ g, p })
}, (child, state) =>
  child.firing && (child.choice === 'draw' && child.position.choice.mechanic === 'ice' && child.selection.p === state.p || child.draw) && { arrow: 1 })

const tributarySubsTarget = ask({ card: 'tributary', choose: 'install-ice-from-hq' },
  ({ g, p }: CardContext) => g.pick(
    'corp',
    msg('Install ice protecting another server'),
    g.corp.hand.filter((t) => is(t, 'ice') && otherInstallServers(g, p, t, Infinity).length),
    true,
    p,
    { installDiscount: Infinity },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* installElsewhereServer({ g, p, q, discount: Infinity })
  })

const seraphLoss = 3
const seraphOptions = (g: Game): RuleChoice[] => [
  { value: 'credits', ...describe(choiceLabels.seraph.credits, { effect: msg('Lose {0}₡', seraphLoss) }) },
  ...(canPayIceDamage(g, 2, 'net') ? [{ value: 'net', ...labeled(choiceLabels.seraph.net), subEffect: { damage: 2 } }] : []),
  ...(canPayIceTag(g) ? [{ value: 'tag', ...labeled(choiceLabels.seraph.tag), subEffect: { tag: true as const } }] : []),
]
const seraphEncounterChoice = ask({ card: 'seraph', choose: 'credits-damage-or-tag' },
  ({ g, p }: CardContext) => g.choose(
    'runner',
    cardName(p),
    seraphOptions(g),
    p,
    'mode',
  ),
  function* ({ g, p }, n): Flow {
    const mode = seraphOptions(g)[n].value
    if (mode === 'credits') yield* loss(seraphLoss)(g, p)
    else if (mode === 'net') yield* g.damage(2, 'net', p, true)
    else yield* g.tag(1, true, p)
  })

const descentRule = cardRule('descent', function* ({ g, p }: CardContext): Flow {
    return yield* descentAgenda({ g, p, moved: 0 })
  }, child => child.draw)

const installElsewhereServer = ask({ mechanic: 'install', choose: 'different-server' },
  ({ g, p, q, discount }: { g: Game; p: Piece; q: Piece; discount?: number }) => {
    const sites = otherInstallServers(g, p, q, discount)
    return g.installDestination(q, msg('Choose another server'), sites, discount)
  },
  function* (
    { g, q, discount }, server,
  ): Flow {
    return yield* g.install(q, server, discount)
  })

type Descent = { g: Game; p: Piece; moved: number }
function* descentAgenda(data: Descent): Flow {
  return yield* descentRevealTarget(data)
}

const descentRevealTarget = ask({ card: 'descent', choose: 'agenda-to-shuffle-into-rd' },
  ({ g, p }: Descent) => g.pick(
    'corp', msg('Reveal an agenda to shuffle into R&D'),
    [...g.corp.hand, ...g.corp.discard].filter((t) => is(t, 'agenda')), true, p, { purpose: 'recycle' },
  ),
  function* (data, q?: Piece): Flow {
    const { g } = data
    if (q) {
      g.revealCards('corp', [q], { hideOrigin: true })
      g.move(q, 'deck', 'corp', 'shuffle')
      if (++data.moved < 2) return yield* descentAgenda(data)
    }
    if (data.moved) g.shuffle('corp')
  })

const tatuBolaRule = cardRule('tatu_bola', function* ({ g }: { g: Game }): Flow {
  g.gain('corp', 4)
}, { owns: child => child.placed })

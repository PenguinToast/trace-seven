import { ask, after, follow, resolved } from '../../effects.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { selectCards } from '../shared/selection.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  actionChange,
  advanceable,
  agenda,
  drawWarning,
  hasTag,
  defineInstall,
  installHQ,
  defineModes,
  reveal,
  sample,
  defineSearch,
  threat,
} from '../shared/events.ts'

const interfered = (g: Game) => !!(g.flags.lastSteal || g.flags.lastTrash)
const mindscapingCap = 3
const mindscapingDamage = (g: Game) => Math.min(g.runner.tags, mindscapingCap)

type ThreatCost = { g: Game; fee: number; reason: 'giveTags' | 'removeClick' | 'shuffle' | 'gainClick' }
function* payAtThreat(g: Game, p: Piece, fee: number, reason: ThreatCost['reason']): Flow<boolean> {
  if (threat(g) < 3 || g.money(C) < fee) return false
  return yield* acceptThreatCostConfirm({ g, p, fee, reason })
}
const acceptThreatCostConfirm = ask('threat', 'confirm-pay',
  ({ g, p, fee, reason }: ThreatCost & { p: Piece }) => g.yes(C, msg('Pay {0} credits to {1}?', fee, threatBenefits[reason]), p),
  function* ({ g, fee, reason }, accepted): Flow<boolean> {
    if (!accepted) return false
    return yield* follow(g.fund(C, fee, { reason }), paidThreatCost, {})
  })
const paidThreatCost = after('threat', 'paid', function* (): Flow<boolean> { return true })

export const operationCards: Record<string, Definition> = {
  greasing_the_palm: {
    play: function* (g, p) {
      return yield* follow(g.gainFrom(p, 5), greasingThePalmPlayAfterGainFrom, { g, p })
    },
  },
  mindscaping: {
    ai: { tagDamage: { max: mindscapingCap, perTag: true } },
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < mindscapingDamage(g) },
    play: function* (g, p) {
      yield* mindscapingModes(g, p, 1)
    },
  },
  oppo_research: {
    canPlay: interfered,
    play: function* (g, p) {
      return yield* follow(g.tag(2), oppoResearchPlayAfterTag, { g, p })
    },
  },
  your_digital_life: {
    play: function* (g, p) {
      yield* g.gainFrom(p, g.corp.hand.length)
    },
  },
  armed_asset_protection: {
    play: function* (g, p) {
      const types = new Set(g.corp.discard.filter((t) => t.faceup).map((t) => t.card.type))
      yield* g.gainFrom(p, 3 + types.size + (types.has('agenda') ? 2 : 0))
    },
  },
  pivot: {
    play: function* (g) {
      return yield* follow(pivotSearch({ g }), pivotPlayAfterSearch, { g })
    },
  },
  active_policing: {
    canPlay: interfered,
    play: function* (g, p) {
      return yield* follow(installHQ({ g }), activePolicingPlayAfterInstall, { g, p })
    },
  },
  corporate_hospitality: {
    play: function* (g, p) {
      g.gain(C, 6)
      return yield* follow(g.draw(C, 2), corporateHospitalityPlayAfterDraw, { g, p })
    },
  },
  bring_them_home: {
    canPlay: interfered,
    play: function* (g, p) {
      const list = sample(g, g.runner.hand, 2)
      reveal(g, list)
      if (list.length === 2 && g.random(2)) list.reverse()
      for (const t of list) g.move(t, 'deck')
      if (g.runner.hand.length)
        return yield* follow(payAtThreat(g, p, 2, 'shuffle'), shuffleAnother, { g })
    },
  },
  sudden_commandment: {
    play: function* (g, p) {
      const first = g.flags.mandates === 1
      return yield* follow(g.draw(C, 2), suddenCommandmentPlayAfterDraw, { g, p, first })
    },
  },
  business_as_usual: {
    play: function* (g, p) {
      return yield* businessAsUsualPlayChoice({ g, p })
    },
  },
}

const greasingThePalmPlayAfterGainFrom = after('greasing_the_palm', 'play-after-gain-from',
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(greasingInstall({ g }), greasingThePalmPlayAfterInstall, { g, p })
  })

const mindscapingAfterDraw = after('mindscaping', 'after-draw',
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(g.emit('agendaOpCredit', p), mindscapingAfterEmit, { g })
  })

const oppoResearchPlayAfterTag = after('oppo_research', 'play-after-tag',
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(payAtThreat(g, p, 5, 'giveTags'), oppoResearchPlayAfterPayAtThreat, { g })
  })

const pivotPlayAfterSearch = after('pivot', 'play-after-search',
  function* ({ g }: { g: Game }): Flow {
    if (threat(g) < 3) return
    return yield* pivotPlayTarget({ g })
  })

const activePolicingPlayAfterInstall = after('active_policing', 'play-after-install',
  function* ({ g, p }: CardContext): Flow {
    actionChange(g, p, -1)
    return yield* follow(payAtThreat(g, p, 2, 'removeClick'), activePolicingPlayAfterPayAtThreat, { g, p })
  })

const corporateHospitalityPlayAfterDraw = after('corporate_hospitality', 'play-after-draw',
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(g.emit('agendaOpCredit', p), corporateHospitalityPlayAfterEmit, { g })
  })

const suddenCommandmentPlayAfterDraw = after('sudden_commandment', 'play-after-draw',
  function* ({ g, p, first }: { g: Game; p: Piece; first: boolean }): Flow {
    return yield* suddenCommandmentPlayTarget({ g, p, first })
  })

const shuffleAnother = after('bring_them_home', 'shuffle-another', function* ({ g }: { g: Game }, paid: boolean): Flow {
  if (!paid) return
  const set = sample(g, g.runner.hand, 1)
  reveal(g, set)
  g.move(set[0], 'deck')
  g.shuffle(R, { from: 'hand', count: 1 })
})

const virusTargets = (g: Game) => [...g.installed(C), ...g.rig].filter(t => t.counters.virus > 0)
function businessLabel(g: Game, i: number) {
  if (i === 1) return virusTargets(g).length
    ? msg('Remove all virus counters from 1 card') : msg('Remove virus counters (none on the board)')
  return g.installed(C).some(advanceable)
    ? msg('Place 1 advancement on each of up to 2 cards') : msg('Place advancements (no eligible cards)')
}

type BusinessChoice = { g: Game; p: Piece; remaining: number }
const businessAsUsualPlayChoice = ask('business_as_usual', 'choice-first',
  ({ g, p }: CardContext) => g.choose(
    C,
    threat(g) >= 3 ? msg('Choose one effect. Then you may use the other.') : msg('Choose one effect'),
    [
      { value: 'advance', ...labeled(businessLabel(g, 0)) },
      { value: 'remove-virus', ...labeled(businessLabel(g, 1)) },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, i): Flow {
    return yield* follow(businessEffect(g, p, i), offerOtherEffect, { g, p, remaining: 1 - i })
  })

function* businessEffect(g: Game, p: Piece, i: number): Flow {
  if (i === 1) return yield* clearVirusesTarget({ g })
  return yield* businessAdvancements({ g, p })
}

const businessAdvancements = selectCards('business_as_usual',
  ({ g, p }: CardContext) => ({
    side: C, pieces: g.installed(C).filter(advanceable), count: 2,
    prompt: msg('Add an advancement counter'),
    optional: true, purpose: 'advance', verb: 'Advance',
  }),
  function* ({ g, p }: CardContext, cards: Piece[]): Flow {
    for (const t of cards) g.placeAdvancement(t, 1, p)
  })

const clearVirusesTarget = ask('business_as_usual', 'target-clear-viruses',
  ({ g }: { g: Game }) => g.pick(
    C, msg('Remove all virus counters from which card?'), virusTargets(g), false, undefined, { verb: 'Clear viruses' },
  ),
  function* (_, q): Flow {
    if (q) delete q.counters.virus
  })

const greasingThePalmPlayAfterInstall = after('greasing_the_palm', 'play-after-install',
  function* ({ g, p }: CardContext, q: Piece | undefined): Flow {
    if (!q || !hasTag(g)) return
    return yield* removeTagConfirm({ g, p, q })
  })

type Advancement = { g: Game; p: Piece; q: Piece }
const removeTagConfirm = ask('greasing_the_palm', 'confirm-remove-tag',
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(C, msg('Remove 1 tag to place 1 advancement counter on {0}?', cardName(q.card.title)), p),
  function* (data, accepted): Flow {
    if (accepted) return yield* follow(data.g.removeTags(1, data.p), advanceInstalled, data)
  })
const advanceInstalled = after('greasing_the_palm', 'advance', function* ({ g, p, q }: Advancement): Flow {
  g.placeAdvancement(q, 1, p)
})

const mindscapingAfterEmit = after('mindscaping', 'after-emit',
  function* ({ g }: { g: Game }): Flow {
    return yield* mindscapingTarget({ g })
  })

const oppoResearchPlayAfterPayAtThreat = after('oppo_research', 'play-after-pay-at-threat',
  function* ({ g }: { g: Game }, answer: boolean): Flow {
    if (answer) yield* g.tag(2)
  })

const pivotPlayTarget = ask('pivot', 'play-target',
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Play or install from HQ?'),
    g.corp.hand.filter((t) => g.canPlay(t) || g.canInstall(t)),
    true,
    undefined,
    { purpose: 'install', hint: msg('Use any eligible card in HQ and pay its usual costs.'), declineLabel: 'Finish Pivot' },
  ),
  function* ({ g }, q): Flow {
    if (q) {
      if (q.card.type === 'operation') yield* g.play(q)
      else yield* g.install(q)
    }
  })

const activePolicingPlayAfterPayAtThreat = after('active_policing', 'play-after-pay-at-threat',
  function* ({ g, p }: CardContext, answer: boolean): Flow {
    if (answer) actionChange(g, p, -1)
  })

const corporateHospitalityPlayAfterEmit = after('corporate_hospitality', 'play-after-emit',
  function* ({ g }: { g: Game }): Flow {
    return yield* corporateHospitalityPlayTarget({ g })
  })

const suddenCommandmentPlayTarget = ask('sudden_commandment', 'play-target',
  ({ g }: { g: Game; p: Piece; first: boolean }) => g.pick(
    C,
    msg('Play a non-terminal operation?'),
    g.corp.hand.filter((t) => g.canPlay(t) && !g.subtype(t, 'terminal')),
    true,
    undefined,
    { purpose: 'playOperation' },
  ),
  function* ({ g, p, first }, q): Flow {
    return yield* follow(q ? g.play(q) : resolved(), suddenCommandmentPlayAfterPlay, { g, p, first })
  })

const offerOtherEffect = after('business_as_usual', 'offer-other', function* (choice: BusinessChoice): Flow {
  if (threat(choice.g) >= 3) return yield* otherEffectConfirm(choice)
})
const otherEffectConfirm = ask('business_as_usual', 'confirm-second',
  ({ g, p, remaining }: { g: Game; p: Piece; remaining: number }) => g.yes(C, msg('Threat 3 · {0}?', businessLabel(g, remaining)), p),
  function* ({ g, p, remaining }, accepted): Flow {
    if (accepted) return yield* businessEffect(g, p, remaining)
  })

const mindscapingTarget = ask('mindscaping', 'top-of-rd',
  ({ g }: { g: Game }) => g.pick(C, msg('Put on top of R&D'), g.corp.hand, false, undefined, { purpose: 'returnToDeck', verb: 'Put on top' }),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'deck')
  })

const corporateHospitalityPlayTarget = ask('corporate_hospitality', 'play-target',
  ({ g }: { g: Game }) => g.pick(C, msg('Return a card to HQ'), g.corp.discard, false, undefined, { purpose: 'recover' }),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'hand')
  })

const suddenCommandmentPlayAfterPlay = after('sudden_commandment', 'play-after-play',
  function* ({ g, p, first }: { g: Game; p: Piece; first: boolean }): Flow {
    if (first) return yield* follow(payAtThreat(g, p, 3, 'gainClick'), gainClick, { g, p })
  })

const gainClick = after('sudden_commandment', 'gain-click',
  function* ({ g, p }: CardContext, paid: boolean): Flow {
    if (paid) g.changeClicks('corp', 1, p)
  })

const mindscapingModes = defineModes('mindscaping', (g, p) => ({
  'gain-4-credits-draw-2-return-1-to-r-d': {
    ...labeled(msg('Gain 4₡, draw 2, then put 1 on top of R&D')),
    warning: drawWarning(g, 2),
    effect: function* (g) {
      g.gain(C, 4)
      return yield* follow(g.draw(C, 2), mindscapingAfterDraw, { g, p })
    },
  },
  'deal-net-damage-per-tag-up-to-3': {
    ...labeled(msg('Deal {0} net damage', mindscapingDamage(g))),
    warning: () => g.runner.tags ? undefined : msg('No tags'),
    effect: function* (g, p) {
      yield* g.damage(mindscapingDamage(g), 'net', p)
    },
  },
}))

const threatBenefits = {
  shuffle: msg('shuffle another card away'),
  giveTags: msg('give 2 more tags'),
  removeClick: msg('remove another click'),
  gainClick: msg('gain a click'),
}
const pivotSearch = defineSearch('pivot', C, ({ g }) => ({
  matches: t => agenda(t) || t.card.type === 'operation',
  prompt: msg('Reveal an agenda or operation from R&D'),
  hint: threat(g) >= 3 ? msg('Add it to HQ. Then you may play or install any eligible card from HQ.') : msg('Add it to HQ and shuffle R&D.'),
}))

const greasingInstall = defineInstall('greasing_the_palm', C, ({ g }) => ({
  cards: g.corp.hand, prompt: msg('Install a card from HQ?'),
  hint: hasTag(g) ? msg('Then you may remove 1 tag to place an advancement counter on it.') : undefined,
}))

import { ask, after, follow, resolved, result } from '../../effects.ts'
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
const terminalTags = { base: 2, extra: 2, cost: 5 }
const mindscapingCap = 3
const mindscapingDamage = (g: Game) => Math.min(g.runner.tags, mindscapingCap)

type ThreatCost = { g: Game; fee: number; reason: 'giveTags' | 'removeClick' | 'shuffle' | 'gainClick' }
function* payAtThreat(g: Game, p: Piece, fee: number, reason: ThreatCost['reason']): Flow {
  if (threat(g) < 3 || g.money(C) < fee) return
  return yield* acceptThreatCostConfirm({ g, p, fee, reason })
}
const acceptThreatCostConfirm = ask({ mechanic: 'threat', choose: 'pay-for-bonus' },
  ({ g, p, fee, reason }: ThreatCost & { p: Piece }) => g.yes(C, msg('Pay {0} credits to {1}?', fee, threatBenefits[reason]), p),
  function* ({ g, p, fee, reason }, accepted): Flow {
    if (!accepted) return
    const payment = g.fund(C, fee, { reason })
    switch (reason) {
      case 'giveTags': return yield* follow(payment, giveAdditionalTags, { g })
      case 'removeClick': return yield* follow(payment, removeAdditionalClick, { g, p })
      case 'shuffle': return yield* follow(payment, shuffleAnother, { g })
      case 'gainClick': return yield* follow(payment, gainClick, { g, p })
    }
  })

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
    ai: { terminalTags },
    canPlay: interfered,
    play: function* (g, p) {
      return yield* follow(g.tag(terminalTags.base), oppoResearchPlayAfterTag, { g, p })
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
        return yield* payAtThreat(g, p, 2, 'shuffle')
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

const greasingThePalmPlayAfterGainFrom = after({ card: 'greasing_the_palm', do: 'offer-install-from-hq' },
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(greasingInstall({ g }), greasingThePalmPlayAfterInstall, { g, p })
  })

const mindscapingAfterDraw = after({ card: 'mindscaping', do: 'trigger-agenda-operation-credit' },
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(g.emit('agendaOpCredit', p), mindscapingAfterEmit, { g })
  })

const oppoResearchPlayAfterTag = after({ card: 'oppo_research', do: 'offer-additional-tags' },
  function* ({ g, p }: CardContext): Flow {
    return yield* payAtThreat(g, p, terminalTags.cost, 'giveTags')
  })

const pivotPlayAfterSearch = after({ card: 'pivot', do: 'offer-hq-play-or-install-at-threat' },
  function* ({ g }: { g: Game }): Flow {
    if (threat(g) < 3) return
    return yield* pivotPlayTarget({ g })
  })

const activePolicingPlayAfterInstall = after({ card: 'active_policing', do: 'remove-click-and-offer-another' },
  function* ({ g, p }: CardContext): Flow {
    actionChange(g, p, -1)
    return yield* payAtThreat(g, p, 2, 'removeClick')
  })

const corporateHospitalityPlayAfterDraw = after({ card: 'corporate_hospitality', do: 'trigger-agenda-operation-credit' },
  function* ({ g, p }: CardContext): Flow {
    return yield* follow(g.emit('agendaOpCredit', p), corporateHospitalityPlayAfterEmit, { g })
  })

const suddenCommandmentPlayAfterDraw = after({ card: 'sudden_commandment', do: 'offer-nonterminal-operation' },
  function* ({ g, p, first }: { g: Game; p: Piece; first: boolean }): Flow {
    return yield* suddenCommandmentPlayTarget({ g, p, first })
  })

const shuffleAnother = after({ card: 'bring_them_home', do: 'shuffle-random-grip-card-into-stack', amount: 1 }, function* ({ g }: { g: Game }): Flow {
  const set = sample(g, g.runner.hand, 1)
  reveal(g, set)
  g.move(set[0], 'deck')
  g.shuffle(R, { from: 'hand', count: 1 })
})

const virusTargets = (g: Game) => [...g.installed(C), ...g.rig].filter(t => t.counters.virus > 0)
const businessEffects = ['advance', 'remove-virus'] as const
type BusinessEffect = typeof businessEffects[number]
function businessLabel(g: Game, effect: BusinessEffect) {
  if (effect === 'remove-virus') return virusTargets(g).length
    ? msg('Remove all virus counters from 1 card') : msg('Remove virus counters (none on the board)')
  return g.installed(C).some(advanceable)
    ? msg('Place 1 advancement on each of up to 2 cards') : msg('Place advancements (no eligible cards)')
}

type BusinessChoice = CardContext & { remaining: BusinessEffect }
const businessAsUsualPlayChoice = ask({ card: 'business_as_usual', choose: 'advance-or-clear-virus-counters' },
  ({ g, p }: CardContext) => g.choose(
    C,
    threat(g) >= 3 ? msg('Choose one effect. Then you may use the other.') : msg('Choose one effect'),
    businessEffects.map(value => ({ value, ...labeled(businessLabel(g, value)) })),
    p,
    'mode',
  ),
  function* ({ g, p }, i): Flow {
    const effect = businessEffects[i]
    const remaining = effect === 'advance' ? 'remove-virus' : 'advance'
    return yield* follow(businessEffect(g, p, effect), offerOtherEffect, { g, p, remaining })
  })

function* businessEffect(g: Game, p: Piece, effect: BusinessEffect): Flow {
  if (effect === 'remove-virus') return yield* clearVirusesTarget({ g })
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

const clearVirusesTarget = ask({ card: 'business_as_usual', choose: 'clear-virus-counters' },
  ({ g }: { g: Game }) => g.pick(
    C, msg('Remove all virus counters from which card?'), virusTargets(g), false, undefined, { verb: 'Clear viruses' },
  ),
  function* (_, q): Flow {
    if (q) delete q.counters.virus
  })

const greasingThePalmPlayAfterInstall = after({ card: 'greasing_the_palm', do: 'offer-advancement-for-tag' },
  function* ({ g, p }: CardContext, q: Piece | undefined): Flow {
    if (!q || !hasTag(g)) return
    return yield* removeTagConfirm({ g, p, q })
  })

const removeTagConfirm = ask({ card: 'greasing_the_palm', choose: 'remove-tag-to-advance' },
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(C, msg('Remove 1 tag to place 1 advancement counter on {0}?', cardName(q.card.title)), p),
  function* (data, accepted): Flow {
    if (accepted) return yield* follow(data.g.removeTags(1, data.p), advanceInstalled, { g: data.g, p: data.p, target: data.q })
  })
const advanceInstalled = result({ card: 'greasing_the_palm', do: 'place-advancement', amount: 1 })

const mindscapingAfterEmit = after({ card: 'mindscaping', do: 'return-hq-card-to-top-of-rd' },
  function* ({ g }: { g: Game }): Flow {
    return yield* mindscapingTarget({ g })
  })

const giveAdditionalTags = result({ card: 'oppo_research', do: 'give-tags', amount: terminalTags.extra })

const pivotPlayTarget = ask({ card: 'pivot', choose: 'play-or-install-from-hq' },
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

const removeAdditionalClick = after({ card: 'active_policing', do: 'remove-click', side: 'runner', amount: 1 },
  function* ({ g, p }: CardContext): Flow {
    actionChange(g, p, -1)
  })

const corporateHospitalityPlayAfterEmit = after({ card: 'corporate_hospitality', do: 'recover-from-archives' },
  function* ({ g }: { g: Game }): Flow {
    return yield* corporateHospitalityPlayTarget({ g })
  })

const suddenCommandmentPlayTarget = ask({ card: 'sudden_commandment', choose: 'play-nonterminal-operation' },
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

const offerOtherEffect = after({ card: 'business_as_usual', do: 'offer-unused-effect-at-threat' }, function* (choice: BusinessChoice): Flow {
  if (threat(choice.g) >= 3) return yield* otherEffectConfirm(choice)
})
const otherEffectConfirm = ask({ card: 'business_as_usual', choose: 'use-other-effect' },
  ({ g, p, remaining }: BusinessChoice) => g.yes(C, msg('Threat 3 · {0}?', businessLabel(g, remaining)), p),
  function* ({ g, p, remaining }, accepted): Flow {
    if (accepted) return yield* businessEffect(g, p, remaining)
  })

const mindscapingTarget = ask({ card: 'mindscaping', choose: 'card-for-top-of-rd' },
  ({ g }: { g: Game }) => g.pick(C, msg('Put on top of R&D'), g.corp.hand, false, undefined, { purpose: 'returnToDeck', verb: 'Put on top' }),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'deck')
  })

const corporateHospitalityPlayTarget = ask({ card: 'corporate_hospitality', choose: 'card-to-recover' },
  ({ g }: { g: Game }) => g.pick(C, msg('Return a card to HQ'), g.corp.discard, false, undefined, { purpose: 'recover' }),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'hand')
  })

const suddenCommandmentPlayAfterPlay = after({ card: 'sudden_commandment', do: 'offer-click-for-first-mandate' },
  function* ({ g, p, first }: { g: Game; p: Piece; first: boolean }): Flow {
    if (first) return yield* payAtThreat(g, p, 3, 'gainClick')
  })

const gainClick = result({ card: 'sudden_commandment', do: 'gain-clicks', side: 'corp', amount: 1 })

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

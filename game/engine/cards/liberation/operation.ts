import { tagCount } from '../../requirements.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { setCounters } from '../shared/counters.ts'
import { describe, gainCredits } from '../../actionTerms.ts'
import { choiceLabels } from '../modeLabels.ts'
import { ask, resolved, cardRule } from '../../effects.ts'
import { cardAlias, cardName, labeled, msg } from '../../messages.ts'
import { selectCards } from '../shared/selection.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  actionChange,
  advanceable,
  agenda,
  drawWarning,
  defineInstall,
  installHQ,
  defineModes,
  reveal,
  sample,
  defineSearch,
  threat,
} from '../shared/events.ts'

const needInterference = (g: Game) => g.flags.lastSteal || g.flags.lastTrash
  ? undefined : msg('Play only if the Runner stole or trashed a Corp card during their last turn.')
const terminalTags = { kind: 'terminalTags', base: 2, extra: 2, cost: 5 } as const
const mindscapingCap = 3
const mindscapingDraw = 2
const mindscapingCredits = 4
const mindscapingDamage = (g: Game) => Math.min(tagCount(g), mindscapingCap)

function threatOffer(
  card: string, reason: keyof typeof threatBenefits, pay: (source: CardContext, payment: Flow) => Flow,
): (g: Game, p: Piece, fee: number) => Flow {
  const confirm = ask({ card, choose: 'pay-for-bonus' },
    ({ g, p, fee }: CardContext & { fee: number }) => g.yes(C, msg('Pay {0} credits to {1}?', fee, threatBenefits[reason]), p,
      reason === 'giveTags' ? 'optional' : undefined),
    function* ({ g, p, fee }, accepted): Flow {
      if (accepted) return yield* pay({ g, p }, g.fund(C, fee, { reason }))
    })
  return function* (g, p, fee): Flow {
    if (threat(g) >= 3 && g.money(C) >= fee) return yield* confirm({ g, p, fee })
  }
}

const oppoBonus = threatOffer('oppo_research', 'giveTags',
  ({ g }, payment) => oppoResearchRule.resolve({ cost: 'credits', g }, payment))
const policingBonus = threatOffer('active_policing', 'removeClick',
  ({ g, p }, payment) => activePolicingRule.resolve({ action: 'payment', g, p }, payment))
const bringHomeBonus = threatOffer('bring_them_home', 'shuffle',
  ({ g }, payment) => bringThemHomeRule.resolve({ g }, payment))
const commandmentBonus = threatOffer('sudden_commandment', 'gainClick',
  ({ g, p }, payment) => suddenCommandmentRule.resolve({ action: 'payment', g, p }, payment))

const mindscapingModes = defineModes('mindscaping', 'play', (g, p) => ({
  'gain-4-credits-draw-2-return-1-to-r-d': {
    during: child => child.card === 'mindscaping' || child.choice === 'card-for-top-of-rd',
    ...describe(choiceLabels.mindscaping['gain-4-credits-draw-2-return-1-to-r-d'], {
      ...gainCredits(mindscapingCredits), detail: msg('Draw {0} cards, then put 1 from HQ on top of R&D.', mindscapingDraw),
    }),
    warning: drawWarning(g, mindscapingDraw),
    effect: function* (g) {
      g.gain(C, mindscapingCredits)
      return yield* mindscapingRule.resolve({ action: 'draw', g, p }, g.draw(C, mindscapingDraw))
    },
  },
  'deal-net-damage-per-tag-up-to-3': {
    during: child => child.damage,
    ...labeled(msg('Deal {0} net damage', mindscapingDamage(g))),
    warning: () => tagCount(g) ? undefined : msg('No tags'),
    effect: function* (g, p) {
      yield* g.damage(mindscapingDamage(g), 'net', p)
    },
  },
}))

export const operationCards: Record<string, Definition> = {
  greasing_the_palm: {
    play: function* (g, p) {
      return yield* greasingThePalmRule.resolve({ action: 'income', g, p }, g.gainFrom(p, 5))
    },
  },
  mindscaping: {
    modes: mindscapingModes,
    ai: { tagDamage: { max: mindscapingCap, perTag: true } },
    damageThreat: { requiresTag: true, applies: g => g.runner.hand.length < mindscapingDamage(g) },
    play: function* (g, p) {
      yield* mindscapingModes(g, p, 1)
    },
  },
  oppo_research: {
    ai: { optional: terminalTags },
    playRestriction: needInterference,
    play: function* (g, p) {
      return yield* oppoResearchRule.resolve({ cost: 'tags', g, p }, g.tag(terminalTags.base))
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
      return yield* pivotRule.resolve({ g }, pivotSearch({ g }))
    },
  },
  active_policing: {
    playRestriction: needInterference,
    play: function* (g, p) {
      return yield* activePolicingRule.resolve({ action: 'install', g, p }, installHQ({ g }))
    },
  },
  corporate_hospitality: {
    play: function* (g, p) {
      g.gain(C, 6)
      return yield* corporateHospitalityRule.resolve({ action: 'draw', g, p }, g.draw(C, 2))
    },
  },
  bring_them_home: {
    playRestriction: needInterference,
    play: function* (g, p) {
      const list = sample(g, g.runner.hand, 2)
      reveal(g, list)
      if (list.length === 2 && g.random(2)) list.reverse()
      for (const t of list) g.move(t, 'deck')
      if (g.runner.hand.length)
        return yield* bringHomeBonus(g, p, 2)
    },
  },
  sudden_commandment: {
    play: function* (g, p) {
      const first = g.flags.mandates === 1
      return yield* suddenCommandmentRule.resolve({ action: 'draw', g, p, first }, g.draw(C, 2))
    },
  },
  business_as_usual: {
    ai: { clearVirusTarget: true },
    play: function* (g, p) {
      return yield* businessAsUsualPlayChoice({ g, p })
    },
  },
}

type GreasingThePalmProgress =
  | CardContext & { action: 'income' }
  | CardContext & { action: 'install'; installed: Piece | null }
  | { g: Game; p: Piece; target: Piece; action: 'remove-tag' }
const greasingThePalmRule = cardRule('greasing_the_palm', function* (state: GreasingThePalmProgress): Flow {
  switch (state.action) {
    case 'income': {
      const { g, p } = state
      return yield* greasingThePalmRule.resolve({ action: 'install', installed: null, g, p }, greasingInstall({ g }))
    }
    case 'install': {
      const { g, p } = state
      const q = state.installed ?? undefined
      if (!q || !g.runner.tags) return
      return yield* removeTagConfirm({ g, p, q })
    }
    case 'remove-tag': {
      const { g, p, target } = state
      g.placeAdvancement(target, 1, p)
      return
    }
  }
}, { owns: child =>
  child.event === 'agendaOpCredit' ? { action: 'income' } :
  child.choice === 'install-card' || child.install ? { action: 'install' } :
  child.event === 'removeTag' ? { action: 'remove-tag' } :
  false }, undefined, (state, event) => {
  if (state.action === 'install' && event.kind === 'installed') state.installed = event.card
})

type MindscapingProgress =
  | CardContext & { action: 'draw' }
  | { g: Game; action: 'income' }
const mindscapingRule = cardRule('mindscaping', function* (state: MindscapingProgress): Flow {
  switch (state.action) {
    case 'draw': {
      const { g, p } = state
      return yield* mindscapingRule.resolve({ action: 'income', g }, g.emit('agendaOpCredit', p))
    }
    case 'income': {
      const { g } = state
      return yield* mindscapingTarget({ g })
    }
  }
}, { owns: child =>
  child.draw ? { action: 'draw' } :
  child.event === 'agendaOpCredit' ? { action: 'income' } :
  false })

type OppoResearchProgress =
  | CardContext & { cost: 'tags' }
  | { g: Game; cost: 'credits' }
const oppoResearchRule = cardRule('oppo_research', function* (state: OppoResearchProgress): Flow {
  switch (state.cost) {
    case 'tags': {
      const { g, p } = state
      return yield* oppoBonus(g, p, terminalTags.cost)
    }
    case 'credits': {
      const { g } = state
      yield* g.tag(terminalTags.extra)
      return
    }
  }
}, child =>
  child.paying ? { cost: 'credits' } :
  child.tag ? { cost: 'tags' } :
  false)

const pivotRule = cardRule('pivot', function* ({ g }: { g: Game }): Flow {
    if (threat(g) < 3) return
    return yield* pivotPlayTarget({ g })
  }, { owns: child => child.choice === 'search-deck' })

type ActivePolicingProgress =
  | CardContext & { action: 'install' }
  | CardContext & { action: 'payment' }
const activePolicingRule = cardRule('active_policing', function* (state: ActivePolicingProgress): Flow {
  switch (state.action) {
    case 'install': {
      const { g, p } = state
      actionChange(g, p, -1)
      return yield* policingBonus(g, p, 2)
    }
    case 'payment': {
      const { g, p } = state
      actionChange(g, p, -1)
      return
    }
  }
}, { owns: child =>
  child.paying ? { action: 'payment' } :
  child.choice === 'install-card' || child.install ? { action: 'install' } :
  false })

type CorporateHospitalityProgress =
  | CardContext & { action: 'draw' }
  | { g: Game; action: 'income' }
const corporateHospitalityRule = cardRule('corporate_hospitality', function* (state: CorporateHospitalityProgress): Flow {
  switch (state.action) {
    case 'draw': {
      const { g, p } = state
      return yield* corporateHospitalityRule.resolve({ action: 'income', g }, g.emit('agendaOpCredit', p))
    }
    case 'income': {
      const { g } = state
      return yield* corporateHospitalityPlayTarget({ g })
    }
  }
}, { owns: child =>
  child.draw ? { action: 'draw' } :
  child.event === 'agendaOpCredit' ? { action: 'income' } :
  false })

type SuddenCommandmentProgress =
  | { g: Game; p: Piece; first: boolean; action: 'draw' }
  | { g: Game; p: Piece; first: boolean; action: 'play' }
  | { g: Game; p: Piece; action: 'payment' }
const suddenCommandmentRule = cardRule('sudden_commandment', function* (state: SuddenCommandmentProgress): Flow {
  switch (state.action) {
    case 'draw': {
      const { g, p, first } = state
      return yield* suddenCommandmentPlayTarget({ g, p, first })
    }
    case 'play': {
      const { g, p, first } = state
      if (first) return yield* commandmentBonus(g, p, 3)
      return
    }
    case 'payment': {
      const { g, p } = state
      g.changeClicks('corp', 1, p)
      return
    }
  }
}, { owns: child =>
  child.paying ? { action: 'payment' } :
  child.draw ? { action: 'draw' } :
  child.mechanic === 'play' || child.choice === 'variable-cost' ? { action: 'play' } :
  false })

const bringThemHomeRule = cardRule('bring_them_home', function* ({ g }: { g: Game }): Flow {
  const set = sample(g, g.runner.hand, 1)
  reveal(g, set)
  g.move(set[0], 'deck')
  g.shuffle(R, { from: 'hand', count: 1 })
}, child => child.paying)

const virusTargets = (g: Game) => [...g.installed(C), ...g.rig].filter(t => t.counters.virus > 0)
const businessEffects = ['advance', 'remove-virus'] as const
type BusinessEffect = typeof businessEffects[number]
function businessOffer(g: Game, value: BusinessEffect) {
  const remove = value === 'remove-virus'
  const eligible = remove ? virusTargets(g).length > 0 : g.installed(C).some(advanceable)
  const effect = remove ? choiceLabels.business_as_usual['remove-virus'] : msg('Place 1 advancement on each of up to 2 cards')
  if (eligible) return labeled(effect)
  const empty = remove ? choiceLabels.business_as_usual['remove-virus-none'] : msg('Place advancements (no eligible cards)')
  return describe(empty, { effect, detail: msg('No eligible cards') })
}

type BusinessChoice = CardContext & { remaining: BusinessEffect }
const businessAsUsualPlayChoice = ask({ card: 'business_as_usual', choose: 'advance-or-clear-virus-counters' },
  ({ g, p }: CardContext) => g.choose(
    C,
    threat(g) >= 3 ? msg('Choose one effect. Then you may use the other.') : msg('Choose one effect'),
    businessEffects.map(value => ({ value, ...businessOffer(g, value) })),
    p,
    'mode',
  ),
  function* ({ g, p }, i): Flow {
    const effect = businessEffects[i]
    const remaining = effect === 'advance' ? 'remove-virus' : 'advance'
    return yield* businessAsUsualRule.resolve({ g, p, remaining }, businessEffect(g, p, effect))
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
    C, msg('Remove all virus counters from which card?'), virusTargets(g), false, undefined, { verb: 'Clear viruses', purpose: 'purge' },
  ),
  function* ({ g }, q): Flow {
    if (q) {
      setCounters(g, q, 'virus', 0)
      delete q.counters.virus
    }
  })

const removeTagConfirm = ask({ card: 'greasing_the_palm', choose: 'remove-tag-to-advance' },
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(C, msg('Remove 1 tag to place 1 advancement counter on {0}?', cardName(q)), p),
  function* (data, accepted): Flow {
    if (accepted) return yield* greasingThePalmRule.resolve({ action: 'remove-tag', g: data.g, p: data.p, target: data.q }, data.g.removeTags(1, data.p))
  })

const pivotPlayTarget = ask({ card: 'pivot', choose: 'play-or-install-from-hq' },
  ({ g }: { g: Game }) => g.pick(
    C,
    msg('Play or install from HQ?'),
    g.corp.hand.filter((t) => g.canPlay(t) || g.canInstall(t)),
    true,
    undefined,
    { purpose: 'install', hint: msg('Use any eligible card in HQ and pay its usual costs.'), declineLabel: msg('Finish {0}', cardAlias('Pivot')) },
  ),
  function* ({ g }, q): Flow {
    if (q) {
      if (q.card.type === 'operation') yield* g.play(q)
      else yield* g.install(q)
    }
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
    return yield* suddenCommandmentRule.resolve({ action: 'play', g, p, first }, q ? g.play(q) : resolved())
  })

const businessAsUsualRule = cardRule('business_as_usual', function* (choice: BusinessChoice | CardContext & { remaining: null }): Flow {
  if (choice.remaining && threat(choice.g) >= 3) return yield* otherEffectConfirm(choice)
}, {
  owns: child => child.choosing('clear-virus-counters', 'select-cards'),
  allows: (child, state) => child.choice === 'clear-virus-counters' ? state.remaining !== 'remove-virus' :
    child.choice === 'select-cards' && state.remaining !== 'advance',
})
const otherEffectConfirm = ask({ card: 'business_as_usual', choose: 'use-other-effect' },
  ({ g, p, remaining }: BusinessChoice) => g.yes(C, msg('Threat 3 · {0}?', businessOffer(g, remaining).labelMessage), p),
  function* ({ g, p, remaining }, accepted): Flow {
    if (accepted) return yield* businessAsUsualRule.resolve({ g, p, remaining: null }, businessEffect(g, p, remaining))
  })

const mindscapingTarget = ask({ card: 'mindscaping', choose: 'card-for-top-of-rd' },
  ({ g }: { g: Game }) => g.pick(C, msg('Put on top of R&D'), g.corp.hand, false, undefined, { purpose: 'returnToDeck', verb: 'Put on top' }),
  function* ({ g }, q): Flow {
    if (q) placeOnDeck(g, q, 'top')
  })

const corporateHospitalityPlayTarget = ask({ card: 'corporate_hospitality', choose: 'card-to-recover' },
  ({ g }: { g: Game }) => g.pick(C, msg('Return a card to HQ'), g.corp.discard, false, undefined, { purpose: 'recover' }),
  function* ({ g }, q): Flow {
    if (q) g.move(q, 'hand')
  })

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
  hint: g.runner.tags ? msg('Then you may remove 1 tag to place an advancement counter on it.') : undefined,
}))

import { cardTypeOptions, chooseCardType } from '../shared/typeChoices.ts'
import { isTagged } from '../../requirements.ts'
import { pointValue } from '../../playerStats.ts'
import { suggestAmount } from '../shared/amountSuggestions.ts'
import { choiceLabels } from '../modeLabels.ts'
import { abilityOffer, describe, gainCredits, preventDamage } from '../../actionTerms.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { prevented, priced } from '../../pieces.ts'
import { activated } from '../../activated.ts'
import { playActionReason } from '../../playPlan.ts'
import { choosePrints } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  advance,
  advanceable,
  amounts,
  drawWarning,
  incomeMode,
  needTag,
  needFirstAction,
  needLastSuccess,
  ice,
  defineInstall,
  installHQ,
  installRemote,
  defineModes,
  reveal,
  needThreat,
  types,
} from '../shared/events.ts'

const successDamage = { threat: 4, damage: 4, preventCost: 8 }
const measuredResponseRestriction = (g: Game) => needLastSuccess(g) ?? needThreat(g, successDamage.threat)
const preventionCost = successDamage.preventCost
const cash = 5, cashClicks = 1
const cashFromArchives = (price: number) => abilityOffer({
  ...gainCredits(cash), regainClicks: true,
  detail: msg('Remove this operation from the game.'),
}, cashClicks, msg('Pay {0}₡', price)).terms!

const keyPerformanceIndicatorsModes = defineModes('key_performance_indicators', 'play', (g, p) => ({
  'draw-and-shuffle': {
    during: child => child.card === 'key_performance_indicators' || child.choice === 'hq-card-for-rd',
    ...labeled(choiceLabels.key_performance_indicators['draw-and-shuffle']),
    warning: drawWarning(g, 1),
    effect: function* (g) {
      return yield* keyPerformanceIndicatorsRule.resolve({ g }, g.draw(C, 1))
    },
  },
  'install-ice-for-free': {
    during: child => child.install || child.choice === 'install-card',
    ...labeled(choiceLabels.key_performance_indicators['install-ice-for-free']),
    warning: () => g.corp.hand.some(t => ice(t) && g.canInstall(t, Infinity)) ? undefined : msg('No eligible ice'),
    effect: function* (g) {
      yield* kpiInstall({ g })
    },
  },
  'place-1-advancement-counter': {
    during: child => child.choice === 'place-advancement',
    ...labeled(choiceLabels.key_performance_indicators['place-1-advancement-counter']),
    warning: () => g.installed(C).some(advanceable) ? undefined : msg('No target'),
    effect: advance(1),
  },
  'gain-2-credits': incomeMode(C, 2),
}))

export const operationCards: Record<string, Definition> = {
  nanomanagement: {
    play: function* (g, p) {
      g.changeClicks('corp', 2, p)
    },
  },
  top_down_solutions: {
    play: function* (g) {
      return yield* topDownSolutionsRule.resolve({ action: 'draw', g }, g.draw(C, 2))
    },
  },
  peer_review: {
    play: function* (g, p) {
      return yield* peerReviewRevealHandTarget({ g, p })
    },
  },
  bigger_picture: {
    playRestriction: needTag,
    play: function* (g, p) {
      return yield* biggerPictureResolveModeChoice({ g, p })
    },
  },
  ip_enforcement: {
    ai: { tagTarget: 'stolenAgenda' },
    variableCost: (g, p, mod, waiveAdditional) => {
      const max = Math.min(waiveAdditional ? Infinity : g.runner.tags, g.money(C, 'play', p) - mod)
      // X matches printed points, which can differ from the Runner's score.
      const candidates = g.runner.scored.flatMap(t => {
        const x = t.card.points
        return x != null && x >= 0 && x <= max ? [{ x, value: pointValue(g, t) }] : []
      })
      const suggested = candidates.sort((a, b) => b.value - a.value || a.x - b.x)[0]?.x ?? 0
      return { max, suggested, purpose: 'recoverAgenda',
        prompt: waiveAdditional ? msg('spend how many credits?') : msg('Pay X credits and remove X tags') }
    },
    payExtra: function* (g, p) {
      yield* g.removeTags(p.marks.x, p)
    },
    play: function* (g, p) {
      const agendaPoints = p.marks.x
      return yield* enforcementUninstallTarget({ g, p, agendaPoints })
    },
  },
  touch_ups: {
    play: function* (g, p) {
      return yield* touchUpsAdvanceTarget({ g, p })
    },
  },
  key_performance_indicators: {
    modes: keyPerformanceIndicatorsModes,
    play: function* (g, p) {
      yield* keyPerformanceIndicatorsModes(g, p, 2)
    },
  },
  measured_response: {
    ai: { successDamage },
    playRestriction: measuredResponseRestriction,
    damageThreat: {
      applies: g => !measuredResponseRestriction(g) && g.runner.hand.length < successDamage.damage,
      preventCost: preventionCost,
    },
    play: function* (g, p) {
      if (g.money(R) >= preventionCost) return yield* measuredResponsePreventConfirm({ g, p })
      yield* g.damage(successDamage.damage, 'meat', p)
    },
  },
  petty_cash: {
    ai: { firstAction: true },
    playRestriction: needFirstAction,
    play: function* (g, p) {
      return yield* pettyCashRule.resolve({ g, p }, g.gainFrom(p, cash))
    },
    discardAbilities: activated({
      kind: 'play', clicks: cashClicks, need: playActionReason,
      publicTerms: (g, p) => cashFromArchives(g.playCost(p)),
    }, (g, p) => {
      const price = g.playCost(p)
      return [priced({
        kind: 'play',
        card: p.uid,
        id: p.id,
        dynamic: 'discard-action',
        ...labeled(msg('Play {0} from Archives', cardName(p))),
        terms: cashFromArchives(price),
        exec: function* () {
          g.spendClicks('corp', cashClicks, p)
          yield* g.play(p, true)
        },
      }, price)]
    }),
  },
}

type TopDownSolutionsProgress =
  | { g: Game; action: 'install'; firstInstalled: true }
  | { g: Game; action: 'draw' }
  | { g: Game; action: 'install'; installed: Piece | null }
const topDownSolutionsRule = cardRule('top_down_solutions', function* (state: TopDownSolutionsProgress): Flow {
  switch (state.action) {
    case 'draw': {
      const { g } = state
      return yield* topDownSolutionsRule.resolve({ action: 'install', installed: null, g }, installHQ({ g }))
    }
    case 'install': {
      const { g } = state
      if ('installed' in state && state.installed)
        return yield* topDownSolutionsRule.resolve({ g, action: 'install', firstInstalled: true }, installHQ({ g }))
      return
    }
  }
}, { owns: child =>
  child.draw ? { action: 'draw' } :
  child.choice === 'install-card' || child.install ? { action: 'install' } :
  false }, undefined, (state, event) => {
  if ('installed' in state && event.kind === 'installed') state.installed = event.card
})

const peerReviewRevealHandTarget = ask({ card: 'peer_review', choose: 'card-to-keep-hidden' },
  ({ g }: CardContext) => g.pick(C, msg('Keep one card hidden'), g.corp.hand),
  function* ({ g, p }, q): Flow {
    reveal(
      g,
      g.corp.hand.filter((t) => t !== q),
    )
    return yield* peerReviewRule.resolve({ g }, g.gainFrom(p, 7))
  })

const creditsPerTag = 5
const biggerPictureResolveModeChoice = ask({ card: 'bigger_picture', choose: 'tag-or-take-credits' },
  ({ g, p }: CardContext) => g.choose(
    C,
    msg('Add a tag or take credits from the Runner?'),
    [
      { value: 'tag', ...labeled(choiceLabels.bigger_picture.tag) },
      { value: 'take', ...describe(choiceLabels.bigger_picture.take, {
        effect: msg('Remove tags'), detail: msg('Take up to {0}₡ from the Runner per tag removed.', creditsPerTag),
      }) },
    ],
    p,
    'mode',
  ),
  function* ({ g, p }, answer): Flow {
    if (!answer) yield* g.tag(1)
    else {
      return yield* biggerPictureRemoveTagsChoice({ g, p })
    }
  })

const enforcementUninstallTarget = ask({ card: 'ip_enforcement', choose: 'stolen-agenda-to-install' },
  ({ g, agendaPoints }: { g: Game; p: Piece; agendaPoints: number }) => g.pick(
    C,
    msg('Install a stolen agenda'),
    g.runner.scored.filter((t) => t.card.points === agendaPoints),
    false,
    undefined,
    { purpose: 'install' },
  ),
  function* ({ g, p }, q): Flow {
    if (q) return yield* ipEnforcementRule.resolve({ action: 'uninstall', g, p, q }, g.uninstall(q, 'other'))
  })

const touchUpsAdvanceTarget = ask({ card: 'touch_ups', choose: 'card-to-advance' },
  ({ g }: CardContext) => g.pick(
    C,
    msg('Place 2 advancement counters'),
    g.installed(C).filter(advanceable),
    false,
    undefined,
    { purpose: 'advance' },
  ),
  function* ({ g, p }, q): Flow {
    if (!q) return
    g.placeAdvancement(q, 2, p)
    return yield* touchUpsRevealGripChoice({ g })
  })

const keyPerformanceIndicatorsRule = cardRule('key_performance_indicators', function* ({ g }: { g: Game }): Flow {
    return yield* kpiShuffleBackTarget({ g })
  }, child => child.draw)

const pettyCashRule = cardRule('petty_cash', function* ({ g, p }: CardContext): Flow {
    if (p.marks.replay) g.changeClicks('corp', cashClicks, p)
  }, { owns: child => child.event === 'agendaOpCredit' })

const peerReviewRule = cardRule('peer_review', function* ({ g }: { g: Game }): Flow {
    yield* installRemote(g)
  }, { owns: child => child.event === 'agendaOpCredit' })

const biggerPictureRemoveTagsChoice = ask({ card: 'bigger_picture', choose: 'tags-to-remove' },
  ({ g }: CardContext) => {
    const choices = amounts(g.runner.tags).map(a => ({
      ...a, ...labeled(a.mode === 0 ? msg('Keep all tags') : msg('Remove {0} · take {1}₡', a.mode, Math.min(g.runner.credits, creditsPerTag * a.mode))),
    }))
    const preferred = Math.min(g.runner.tags, Math.ceil(g.runner.credits / creditsPerTag))
    return g.choose(C, msg('How many tags will you remove?'), suggestAmount(choices, preferred), undefined, 'removeTags')
  },
  function* ({ g, p }, tagsRemoved): Flow {
    return yield* biggerPictureRule.resolve({ g, p, tagsRemoved }, g.removeTags(tagsRemoved, p))
  })

type IpEnforcementProgress =
  | { g: Game; p: Piece; q: Piece; action: 'uninstall' }
  | { g: Game; p: Piece; q: Piece; action: 'install' }
const ipEnforcementRule = cardRule('ip_enforcement', function* (state: IpEnforcementProgress): Flow {
  switch (state.action) {
    case 'uninstall': {
      const { g, p, q } = state
      return yield* ipEnforcementRule.resolve({ action: 'install', g, p, q }, g.install(q))
    }
    case 'install': {
      const { g, p, q } = state
      if (isTagged(g)) g.placeAdvancement(q, 1, p)
      return
    }
  }
}, child =>
  child.uninstall ? { action: 'uninstall' } :
  child.install ? { action: 'install' } :
  false)

const touchUpsRevealGripChoice = ask({ card: 'touch_ups', choose: 'runner-card-type' },
  ({ g }: { g: Game }) => (g.cardPoolVersion ?? 4) >= 6
    ? g.choose(C, chooseCardType, cardTypeOptions)
    : g.choose(C, msg('Choose a Runner card type'), types.map(value => ({ value, ...labeled(msg(value)) }))),
  function* ({ g }, answer): Flow {
    const { value: type, labelMessage } = cardTypeOptions[answer]
    if ((g.cardPoolVersion ?? 4) >= 6) g.log(L.corp(labelMessage))
    reveal(g, g.runner.hand)
    // Revealed cards are known for this choice, without making the grip public afterwards.
    if (g.runner.hand.some(c => c.card.type === type)) return yield* touchUpsShuffleCard({ g, type, chosen: [] })
  })

const kpiShuffleBackTarget = ask({ card: 'key_performance_indicators', choose: 'hq-card-for-rd' },
  ({ g }: { g: Game }) => g.pick(C, msg('Choose 1 card in HQ to shuffle into R&D'), g.corp.hand, false, undefined, { purpose: 'recycle', verb: 'Shuffle in' }),
  function* ({ g }, q): Flow {
    if (q) {
      g.move(q, 'deck')
      g.shuffle(C, { from: 'hand', count: 1 })
    }
  })

const biggerPictureRule = cardRule('bigger_picture', function* ({ g, p, tagsRemoved }: { g: Game; p: Piece; tagsRemoved: number }): Flow {
    const before = g.runner.credits
    g.gain(R, -creditsPerTag * tagsRemoved)
    yield* g.gainFrom(p, before - g.runner.credits)
  }, child => child.event === 'removeTag')

const measuredResponsePreventConfirm = ask({ card: 'measured_response', choose: 'pay-to-prevent-meat-damage' },
  ({ g, p }: CardContext) => g.yes(R, {
    prompt: msg('Prevent 4 meat damage? You have {0} in grip.', g.runner.hand.length),
    yesTerms: preventDamage(successDamage.damage, { cost: msg('{0}₡', preventionCost), avoids: 'meat' }),
    yes: msg('Pay {0}₡', preventionCost), no: g.runner.hand.length < successDamage.damage ? msg('Take 4 · flatline') : msg('Take {0}', successDamage.damage),
  }, p),
  function* ({ g, p }, pay): Flow {
    if (pay) return yield* measuredResponseRule.resolve({ g, p }, g.fund(R, preventionCost))
    yield* g.damage(successDamage.damage, 'meat', p)
  })

const measuredResponseRule = cardRule('measured_response', function* ({ g, p }: CardContext): Flow {
    prevented(g, p, L.text('Prevented {damage}', { damage: L.damage(successDamage.damage, 'meat') }), R)
  }, child => child.paying)

type TouchUps = { g: Game; type: string; chosen: Piece[] }
const touchUpsCandidates = ({ g, type, chosen }: TouchUps) =>
  g.runner.hand.filter(c => c.card.type === type && !chosen.includes(c))

const touchUpsShuffleCard = ask({ card: 'touch_ups', choose: 'grip-cards-to-shuffle-into-stack' },
  (data: TouchUps) => {
    const { chosen } = data
    const candidates = touchUpsCandidates(data)
    const hint = chosen.length ? msg('{0} selected. Choose one more or finish.', cardName(chosen[0])) : undefined
    return choosePrints(C, msg('Shuffle up to 2 cards into the stack?'), candidates, undefined,
      msg(chosen.length ? 'Shuffle 1' : 'Shuffle none'), { hint })
  },
  function* (data, i): Flow {
    const { g, chosen } = data
    const candidates = touchUpsCandidates(data)
    if (i !== candidates.length) {
      chosen.push(candidates[i])
      if (chosen.length < 2 && candidates.length > 1) return yield* touchUpsShuffleCard(data)
    }
    for (const card of chosen) g.move(card, 'deck')
    if (chosen.length) g.shuffle(R, { from: 'hand', count: chosen.length })
  })

const kpiInstall = defineInstall('key_performance_indicators', C, ({ g }) => ({
  cards: g.corp.hand.filter(ice), discount: Infinity, optional: false,
}))

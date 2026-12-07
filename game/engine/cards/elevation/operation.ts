import { ask, after, follow } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { prevented, priced } from '../../pieces.ts'
import { choosePrints } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  advance,
  advanceable,
  amounts,
  drawWarning,
  gain,
  hasTag,
  ice,
  defineInstall,
  installHQ,
  installRemote,
  defineModes,
  reveal,
  threat,
  types,
} from '../shared/events.ts'

const canPlayMeasuredResponse = (g: Game) => threat(g) >= 4 && !!g.flags.lastSuccess
const preventionCost = 8

export const operationCards: Record<string, Definition> = {
  nanomanagement: {
    play: function* (g, p) {
      g.changeClicks('corp', 2, p)
    },
  },
  top_down_solutions: {
    play: function* (g) {
      return yield* follow(g.draw(C, 2), topDownFirstInstall, { g })
    },
  },
  peer_review: {
    play: function* (g, p) {
      return yield* peerReviewRevealHandTarget({ g, p })
    },
  },
  bigger_picture: {
    canPlay: hasTag,
    play: function* (g, p) {
      return yield* biggerPictureResolveModeChoice({ g, p })
    },
  },
  ip_enforcement: {
    variableCost: (g, p, mod) => ({
      max: Math.min(g.runner.tags, g.money(C, 'play', p) - mod),
      prompt: msg('Pay X credits and remove X tags'), purpose: 'recoverAgenda',
    }),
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
    play: function* (g, p) {
      yield* keyPerformanceIndicatorsModes(g, p, 2)
    },
  },
  measured_response: {
    canPlay: canPlayMeasuredResponse,
    damageThreat: {
      applies: g => canPlayMeasuredResponse(g) && g.runner.hand.length < 4,
      preventCost: preventionCost,
    },
    play: function* (g, p) {
      if (g.money(R) >= preventionCost) return yield* measuredResponsePreventConfirm({ g, p })
      yield* g.damage(4, 'meat', p)
    },
  },
  petty_cash: {
    canPlay: (g) => !g.flags.acted,
    play: function* (g, p) {
      return yield* follow(g.gainFrom(p, 5), pettyCashGainClick, { g, p })
    },
    discardAbilities: (g, p) =>
      g.canPlay(p) && g.corp.clicks > 0
        ? [
            priced({
              kind: 'play',
              card: p.uid,
              id: p.id,
              dynamic: 'discard-action',
              ...labeled(msg('Play Petty Cash from Archives')),
              exec: function* () {
                g.spendClicks('corp', 1, p)
                yield* g.play(p, true)
              },
            }, g.playCost(p)),
          ]
        : [],
  },
}

const topDownFirstInstall = after({ card: 'top_down_solutions', do: 'install-from-hq', limit: 2 },
  function* ({ g }: { g: Game }): Flow {
    return yield* follow(installHQ({ g }), topDownSecondInstall, { g })
  })

const peerReviewRevealHandTarget = ask({ card: 'peer_review', choose: 'card-to-keep-hidden' },
  ({ g }: CardContext) => g.pick(C, msg('Keep one card hidden'), g.corp.hand),
  function* ({ g, p }, q): Flow {
    reveal(
      g,
      g.corp.hand.filter((t) => t !== q),
    )
    return yield* follow(g.gainFrom(p, 7), peerReviewInstallRemote, { g })
  })

const biggerPictureResolveModeChoice = ask({ card: 'bigger_picture', choose: 'tag-or-take-credits' },
  ({ g, p }: CardContext) => g.choose(
    C,
    msg('Add a tag or take credits from the Runner?'),
    [
      { value: 'tag', ...labeled(msg('Give 1 tag')) },
      { value: 'take', ...labeled(msg('Remove tags · take up to 5₡ each')) },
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
    if (q) return yield* follow(g.uninstall(q, 'other'), enforcementInstall, { g, p, q })
  })

const touchUpsAdvanceTarget = ask({ card: 'touch_ups', choose: 'card-to-advance', amount: 2 },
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

const kpiChooseCard = after({ card: 'key_performance_indicators', do: 'shuffle-hq-card-into-rd' },
  function* ({ g }: { g: Game }): Flow {
    return yield* kpiShuffleBackTarget({ g })
  })

const pettyCashGainClick = after({ card: 'petty_cash', do: 'gain-click-if-played-from-archives', side: 'corp', amount: 1 },
  function* ({ g, p }: CardContext): Flow {
    if (p.marks.replay) g.changeClicks('corp', 1, p)
  })

const topDownSecondInstall = after({ card: 'top_down_solutions', do: 'install-another-from-hq-if-installed', limit: 1 },
  function* ({ g }: { g: Game }, answer: Piece | undefined): Flow {
    if (answer) yield* installHQ({ g })
  })

const peerReviewInstallRemote = after({ card: 'peer_review', do: 'install-in-remote' },
  function* ({ g }: { g: Game }): Flow {
    yield* installRemote(g)
  })

const biggerPictureRemoveTagsChoice = ask({ card: 'bigger_picture', choose: 'tags-to-remove' },
  ({ g }: CardContext) => {
    const choices = amounts(g.runner.tags).map(a => ({
      ...a, ...labeled(a.mode === 0 ? msg('Keep all tags') : msg('Remove {0} · take {1}₡', a.mode, Math.min(g.runner.credits, 5 * a.mode))),
    }))
    return g.choose(C, msg('How many tags will you remove?'), choices, undefined, 'removeTags')
  },
  function* ({ g, p }, tagsRemoved): Flow {
    return yield* follow(g.removeTags(tagsRemoved, p), biggerPictureTakeCredits, { g, p, tagsRemoved })
  })

const enforcementInstall = after({ card: 'ip_enforcement', do: 'install-stolen-agenda' },
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    return yield* follow(g.install(q), enforcementAdvance, { g, p, q })
  })

const touchUpsRevealGripChoice = ask({ card: 'touch_ups', choose: 'runner-card-type' },
  ({ g }: { g: Game }) => g.choose(C, msg('Choose a Runner card type'),
    types.map(value => ({ value, ...labeled(msg(value)) }))),
  function* ({ g }, answer): Flow {
    const type = types[answer]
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

const biggerPictureTakeCredits = after({ card: 'bigger_picture', do: 'take-credits-per-tag', amount: 5 },
  function* ({ g, p, tagsRemoved }: { g: Game; p: Piece; tagsRemoved: number }): Flow {
    const before = g.runner.credits
    g.gain(R, -5 * tagsRemoved)
    yield* g.gainFrom(p, before - g.runner.credits)
  })

const enforcementAdvance = after({ card: 'ip_enforcement', do: 'advance-if-tagged', amount: 1 },
  function* ({ g, p, q }: { g: Game; p: Piece; q: Piece }): Flow {
    if (g.runner.tags) g.placeAdvancement(q, 1, p)
  })

const keyPerformanceIndicatorsModes = defineModes('key_performance_indicators', (g, p) => ({
  'draw-and-shuffle': {
    ...labeled(msg('Draw 1, then shuffle 1 from HQ into R&D')),
    warning: drawWarning(g, 1),
    effect: function* (g) {
      return yield* follow(g.draw(C, 1), kpiChooseCard, { g })
    },
  },
  'install-ice-for-free': {
    ...labeled(msg('Install ice from HQ for free')),
    warning: () => g.corp.hand.some(t => ice(t) && g.canInstall(t, Infinity)) ? undefined : msg('No eligible ice'),
    effect: function* (g) {
      yield* kpiInstall({ g })
    },
  },
  'place-1-advancement-counter': {
    ...labeled(msg('Place 1 advancement')),
    warning: () => g.installed(C).some(advanceable) ? undefined : msg('No target'),
    effect: advance(1),
  },
  'gain-2-credits': { ...labeled(msg('Gain 2₡')), effect: gain(C, 2) },
}))

const measuredResponsePreventConfirm = ask({ card: 'measured_response', choose: 'pay-to-prevent-meat-damage' },
  ({ g, p }: CardContext) => g.yes(R, {
    prompt: msg('Prevent 4 meat damage? You have {0} in grip.', g.runner.hand.length),
    yes: msg('Pay {0}₡', preventionCost), no: g.runner.hand.length < 4 ? msg('Take 4 · flatline') : msg('Take {0}', 4),
  }, p),
  function* ({ g, p }, pay): Flow {
    if (pay) return yield* follow(g.fund(R, preventionCost), measuredResponsePaid, { g, p })
    yield* g.damage(4, 'meat', p)
  })

const measuredResponsePaid = after({ card: 'measured_response', do: 'prevent-damage', damageType: 'meat', amount: 4 },
  function* ({ g, p }: CardContext): Flow {
    prevented(g, p, L.text('Prevented {damage}', { damage: L.damage(4, 'meat') }), R)
  })

type TouchUps = { g: Game; type: string; chosen: Piece[] }
const touchUpsCandidates = ({ g, type, chosen }: TouchUps) =>
  g.runner.hand.filter(c => c.card.type === type && !chosen.includes(c))

const touchUpsShuffleCard = ask({ card: 'touch_ups', choose: 'grip-cards-to-shuffle-into-stack', limit: 2 },
  (data: TouchUps) => {
    const { chosen } = data
    const candidates = touchUpsCandidates(data)
    const hint = chosen.length ? msg('{0} selected. Choose one more or finish.', cardName(chosen[0].card.title)) : undefined
    return choosePrints(C, msg('Shuffle up to 2 cards into the stack?'), candidates, undefined,
      chosen.length ? 'Shuffle 1' : 'Shuffle none', { hint })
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

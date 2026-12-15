import { activated, needCounter } from '../../activated.ts'
import { attachInstalled } from '../../pieces.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { choiceLabels } from '../modeLabels.ts'
import { ask, cardRule } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { describe } from '../../actionTerms.ts'
import { grantAccess, bypass, replaceBreach, secondRemoteRun } from '../shared/runs.ts'
import { derez } from '../shared/extras.ts'
import { selectCards } from '../shared/selection.ts'
import { publicCard } from '../../projection.ts'
import { encountersThisRun, isRunSource, runLimit } from '../../runLimits.ts'
import { choosePrints, duringRun, optionalWhen, orderAs, registry } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  agenda,
  centralSite,
  counter,
  draw,
  freeRun,
  gain,
  needUntagged,
  hwProg,
  defineInstall,
  defineModes,
  prog,
  remote,
  remove,
  reveal,
  runAt,
  runOn,
  sample,
  defineSearch,
  site,
  threat,
  trashHand,
} from '../shared/events.ts'

const bahiaBandsModes = defineModes('bahia_bands', 'success', (g, p) => ({
  'draw-2-cards': { during: child => child.draw, ...labeled(msg('Draw 2 cards')), effect: draw(R, 2) },
  'install-at-a-1-credit-discount': {
    during: child => child.install || child.choice === 'install-card',
    ...labeled(choiceLabels.bahia_bands['install-at-a-1-credit-discount']),
    warning: () => g.runner.hand.some(t => g.canInstall(t, 1)) ? undefined : msg('Nothing to install'),
    effect: function* (g) {
      yield* bahiaInstall({ g })
    },
  },
  'remove-1-tag': {
    during: child => child.event === 'removeTag',
    ...labeled(msg('Remove 1 tag')),
    warning: () => g.runner.tags ? undefined : msg('No tags'),
    effect: function* (g, p) {
      yield* g.removeTags(1, p)
    },
  },
  'get-4-credits-for-trashing': {
    ...labeled(choiceLabels.bahia_bands['get-4-credits-for-trashing']),
    effect: function* (g, p) {
      g.store(p, 4, 'play')
    },
  },
}))

const privilegedAccessModes = defineModes('privileged_access', 'tag', (g, p) => ({
  'install-a-resource': {
    during: child => child.install || child.choice === 'install-card' && child.position.choice.cardType === 'resource',
    ...labeled(choiceLabels.privileged_access['install-a-resource']),
    warning: () => g.runner.discard.some(t => t.card.type === 'resource' && g.canInstall(t, 2)) ? undefined : msg('No eligible resource'),
    effect: function* () {
      yield* privilegedResource({ g })
    },
  },
  'install-a-program': {
    during: child => child.install || child.choice === 'install-card' && child.position.choice.cardType === 'program',
    ...labeled(choiceLabels.privileged_access['install-a-program']),
    warning: () => g.runner.discard.some(t => prog(t) && g.canInstall(t)) ? undefined : msg('No eligible program'),
    effect: function* () {
      yield* privilegedProgram({ g })
    },
  },
}), {
  first: () => msg('Choose the order. You can skip either install.'),
})

const strikeFund = { credits: 4 }

const spreeOffer = describe('Spend 1 power counter to move an installed trojan', {
  effect: msg('Host 1 installed trojan program on a piece of ice protecting the attacked server'),
  cost: L.counter(1, 'power'), cue: 'host',
})

export const eventCards: Record<string, Definition> = {
  strike_fund: {
    ai: { refill: strikeFund },
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: gain(R, strikeFund.credits),
    trash: trashHand('strike_fund', msg('Gain 2₡ for trashing Strike Fund?'), { type: 'gain', amount: 2 }),
  },
  the_price: {
    play: function* (g, p) {
      const set = g.runner.deck.slice(0, 4)
      return yield* thePriceRule.resolve({ g, p, set }, g.trashMany(set, R))
    },
  },
  chrysopoeian_skimming: {
    play: function* (g, p) {
      return yield* chrysopoeianSkimmingPlayTarget({ g, p })
    },
  },
  s_dobrado: {
    ai: { optional: { kind: 'bypass', cost: { clicks: 1 } } },
    runLimits: [
      runLimit('First ice bypass', encountersThisRun, isRunSource),
      runLimit('Second ice bypass', g => encountersThisRun(g) >= 2, (g, p) => isRunSource(g, p) && threat(g) >= 4),
    ],
    play: runOn('s_dobrado', centralSite),
    when: {
      encounter: (g, p) => isRunSource(g, p) && (encountersThisRun(g) === 1 ||
        (encountersThisRun(g) === 2 && threat(g) >= 4)),
    },
    orderText: { encounter: g => encountersThisRun(g) === 1
      ? msg('Bypass this ice for free.') : msg('Spend 1 click to bypass this ice.') },
    on: {
      encounter: optionalWhen(g => encountersThisRun(g) === 1 || g.runner.clicks > 0, function* (g, p) {
        if (encountersThisRun(g) === 1) bypass(g, p)
        else return yield* sDobradoBypassConfirm({ g, p })
      }),
    },
  },
  joy_ride: {
    readsStackOnSuccess: g => g.run?.server === 'rd',
    orderText: { success: msg('Draw 5 cards.') },
    when: { success: (g) => g.run?.server === 'rd' },
    play: runAt('rd'),
    on: { success: orderAs('runnerDraw', draw(R, 5)) },
  },
  bahia_bands: {
    modes: bahiaBandsModes,
    readsStackOnSuccess: () => true,
    creditFor: (_g, _p, k) => k === 'trash',
    play: freeRun,
    on: {
      success: function* (g, p) {
        yield* bahiaBandsModes(g, p, 2)
      },
    },
  },
  eye_for_an_eye: {
    ai: { access: { server: 'hq', when: 'source', cards: 1, requiresUntagged: true } },
    tagsBeforeAccess: success => success === 'hq',
    accessBonus: (_g, _p, { success }) => success === 'hq' ? 1 : 0,
    when: { success: (g) => g.run?.server === 'hq' },
    playRestriction: needUntagged,
    play: runAt('hq'),
    on: {
      success: function* (g) {
        return yield* eyeForAnEyeRule.resolve({ event: 'success', g }, g.tag(1))
      },
    },
    accessAbilities: (g, p, t) =>
      g.runner.hand.length > g.mod('trashGrip', t)
        ? [
            {
              kind: 'choice',
              ...labeled(msg('Trash a card from your grip to trash this card · Eye for an Eye')),
              pickVerb: 'Trash this + 1 from grip',
              exec: function* () {
                return yield* eyeForAnEyeAccessAbilitiesExecTarget({ g, t })
              },
            },
          ]
        : [],
  },
  privileged_access: {
    interrupted: (_, child) => {
      if (child.origin !== 'trigger') return true
      if (child.trigger === 'replaceBreach') return child.tag
      return true
    },
    modes: privilegedAccessModes,
    breachPreview: { from: 'archives' },
    playRestriction: needUntagged,
    play: runAt('archives'),
    when: { tag: (_g, p, source) => p === source, replaceBreach: g => g.run?.server === 'archives' },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        yield* g.tag(1, false, p)
      },
      tag: function* (g, p) {
        if (threat(g) >= 3) yield* privilegedAccessModes(g, p, 2)
        else yield* privilegedAccessModes.fixed(g, p, 'install-a-resource')
      },
    },
  },
  meeting_of_minds: {
    play: function* (g, p) {
      return yield* meetingOfMindsPlayChoice({ g, p })
    },
  },
  window_of_opportunity: {
    choice: (g, p) => {
      const card = g.installed(C).find(t => p.marks[t.uid] && !t.rezzed)
      if (card) return { card, effect: msg('The Corp may rez this ice for free when the run ends.') }
    },
    play: function* (g, p) {
      return yield* windowOfOpportunityRule.resolve({ g, p }, windowInstall({ g }))
    },
    on: {
      runStart: orderAs(g => site(g)?.ice.some(t => t.rezzed) ? undefined : 'noTargets', function* (g, p) {
        return yield* windowOfOpportunityOnRunStartTarget({ g, p })
      }),
      runEnd: orderAs((g, p) => g.installed(C).some(t => p.marks[t.uid] && !t.rezzed) ? undefined : 'unavailable', function* (g, p) {
        const q = g.installed(C).find((t) => p.marks[t.uid] && !t.rezzed)
        if (q) return yield* windowRezConfirm({ g, p, q })
      }),
    },
  },
  burner: {
    breachPreview: { from: 'hq', revealsPile: true },
    play: runAt('hq'),
    when: { replaceBreach: g => g.run?.server === 'hq' },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        const list = sample(g, g.corp.hand, 3)
        reveal(g, list)
        if (list.length) return yield* chooseBurner({ g, list })
      },
    },
  },
  spree: {
    smartStop: ({ game: g, window }) => {
      const ice = g.run?.ice
      return (
        window === 'approach-ice' &&
        !!ice &&
        g.rig.some(
          (p) =>
            g.subtype(p, 'trojan') &&
            p.host !== ice &&
            (ice.rezzed || registry[p.id].installBefore === 'rez'),
        )
      )
    },

    play: runOn('spree', undefined, { before: function (_g, p) { counter(p, 3, 'power') } }),
    abilities: activated({
      terms: spreeOffer.terms,
      need: (g, p) => needCounter(p, 'power')
        ?? (site(g)?.ice.length ? undefined : msg('No eligible ice'))
        ?? (g.rig.some(t => g.subtype(t, 'trojan')) ? undefined : msg('Requires an installed trojan.')),
    }, (g, p) => [
      {
        kind: 'ability',
        ...spreeOffer,
        exec: function* () {
          return yield* spreeAbilitiesExecTarget({ g, p })
        },
      },
    ]),
  },
  trick_shot: {
    ai: { access: { server: 'rd', when: 'source', cards: 1 } },
    accessBonus: (_g, p, { success }) => success === 'rd' && !p.marks.again ? 1 : 0,
    creditFor: duringRun,
    play: runAt('rd', { before(g, p) { g.store(p, 4, 'play') } }),
    when: {
      runEnd: (g, p) => g.run?.source === p && !p.marks.again && g.servers.some(remote),
      success: (g, p) => !p.marks.again && g.run?.server === 'rd',
    },
    on: {
      runEnd: secondRemoteRun,
      success: orderAs('fixed', function* (g, p) {
        g.store(p, 2)
        grantAccess(g)
      }),
    },
  },
  ashen_epilogue: {
    play: function* (g, p) {
      for (const q of [...g.runner.hand, ...g.runner.discard]) g.move(q, 'deck')
      g.shuffle(R)
      for (const q of g.runner.deck.slice(0, 5)) remove(g, q)
      return yield* ashenEpilogueRule.resolve({ g, p }, g.draw(R, 5))
    },
  },
}

const thePriceRule = cardRule('the_price', function* ({ g, p, set }: { g: Game; p: Piece; set: Piece[] }): Flow {
    yield* priceInstall({ g, p, set })
  }, { owns: child => child.trash })

const chrysopoeianSkimmingPlayTarget = ask({ card: 'chrysopoeian_skimming', choose: 'reveal-agenda-or-allow-rd-peek' },
  ({ g, p }: CardContext) => g.pick(C, msg('Reveal an agenda from HQ?'), g.corp.hand.filter(agenda), true, p, {
    verb: 'Reveal',
    declineLabel: 'Allow R&D peek',
    hint: msg('If you reveal it, the Runner gains 1 click and draws 1 card. Otherwise they look at the top 3 cards of R&D.'),
  }),
  function* ({ g, p }, q): Flow {
    if (q) {
      g.revealCards(C, [q])
      g.changeClicks(R, 1, p)
      yield* g.draw(R, 1)
    } else
      g.report(
        { kind: 'reveal', side: R },
        L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(g.corp.deck.slice(0, 3))),
        R,
      )
  })

type EyeForAnEyeProgress =
  | { g: Game; event: 'success' }
  | { g: Game; target: Piece; event: 'access' }
const eyeForAnEyeRule = cardRule('eye_for_an_eye', function* (state: EyeForAnEyeProgress): Flow {
  switch (state.event) {
    case 'success': {
      const { g } = state
      if (g.run?.server === 'hq') grantAccess(g)
      return
    }
    case 'access': {
      const { g, target } = state
      yield* g.trash(target, true)
      return
    }
  }
}, child =>
  child.tag ? { event: 'success' } :
  child.trash ? { event: 'access' } :
  false)

const eyeForAnEyeAccessAbilitiesExecTarget = ask({ card: 'eye_for_an_eye', choose: 'trash-from-grip' },
  ({ g, t }: { g: Game; t: Piece }) => g.pick(R, msg('Trash 1 from your grip to trash {0}', cardName(t)), g.runner.hand, false, undefined, { purpose: 'trash' }),
  function* ({ g, t }, q): Flow {
    if (q) {
      return yield* eyeForAnEyeRule.resolve({ event: 'access', g, target: t }, g.trash(q))
    }
  })

const meetingOfMindsPlayChoice = ask({ card: 'meeting_of_minds', choose: 'resource-subtype' },
  ({ g, p }: CardContext) => g.choose(
    R,
    msg('Choose a subtype. You can fetch one resource, then reveal cards for 1₡ each.'),
    [
      { value: 'connection', ...labeled(msg('Connection')) },
      { value: 'virtual', ...labeled(msg('Virtual')) },
    ],
    p,
  ),
  function* ({ g, p }, answer): Flow {
    const subtype = answer ? 'virtual' : 'connection'
    return yield* meetingOfMindsPlayConfirm({ g, p, subtype })
  })

const windowOfOpportunityRule = cardRule('window_of_opportunity', function* ({ g, p }: CardContext): Flow {
    yield* windowRun(g, p)
  }, { owns: child => child.choice === 'install-card' || child.install })

const windowOfOpportunityOnRunStartTarget = ask({ card: 'window_of_opportunity', choose: 'derez-protecting-ice' },
  ({ g }: CardContext) => g.pick(R, msg('Derez 1 ice on {0}', serverName(site(g)!.label)), site(g)!.ice.filter(t => t.rezzed), false, undefined, {
    purpose: 'derez', hint: msg('The Corp may pay to rez it again on approach, or rez it for free when the run ends.'),
  }),
  function* ({ g, p }, q): Flow {
    if (q) {
      p.marks[q.uid] = 1
      yield* derez(g, q, p)
    }
  })

const spreeAbilitiesExecTarget = ask({ card: 'spree', choose: 'trojan-to-move' },
  ({ g }: CardContext) => g.pick(
    R,
    msg('Move a trojan to ice on {0}', serverName(site(g)!.label)),
    g.rig.filter((t) => g.subtype(t, 'trojan')),
    false,
    undefined,
    { verb: 'Move', hint: msg('Then choose its host. The trojan keeps its counters.') },
  ),
  function* ({ g, p }, q): Flow {
    if (q) {
      counter(p, -1, 'power')
      return yield* spreeAbilitiesExecTargetPrompt({ g, p, q })
    }
  })

const ashenEpilogueRule = cardRule('ashen_epilogue', function* ({ g, p }: CardContext): Flow {
    remove(g, p)
  }, { owns: child => child.draw })

const meetingOfMindsPlayConfirm = ask({ card: 'meeting_of_minds', choose: 'search-stack-for-resource' },
  ({ g, p, subtype }: { g: Game; p: Piece; subtype: 'connection' | 'virtual' }) => g.yes(R, msg('Search your stack for a {0} resource before revealing from your grip?', msg(subtype)), p),
  function* ({ g, subtype }, answer): Flow {
    if (!answer) return yield* revealResources({ g, subtype })
    const find = meetingSearch({ g, subtype })
    return yield* meetingOfMindsRule.resolve({ g, subtype }, find)
  })

const spreeAbilitiesExecTargetPrompt = ask({ card: 'spree', choose: 'host-ice' },
  ({ g, q }: { g: Game; p: Piece; q: Piece }) => g.pick(R, msg('Host {0} on which ice?', cardName(q)), site(g)!.ice,
    false, undefined, { purpose: 'hostOnIce' }),
  function* ({ g, p, q }, host): Flow {
    if (host) {
      attachInstalled(q, host)
      const trojan = publicCard(q) ? L.card(q) : L.msg('a trojan')
      const ice = publicCard(host) ? L.card(host) : L.msg('ice on {0}', L.server(site(g)!))
      g.logBoard({ kind: 'move', uid: q.uid }, L.runner(L.text('Runner spends {counter} to move {card} to {card2}',
        { counter: L.counter(1, 'power'), card: trojan, card2: ice }), L.card(p)))
    }
  })

const meetingOfMindsRule = cardRule('meeting_of_minds', revealResources, { owns: child => child.choice === 'search-deck' })
function* revealResources({ g, subtype }: { g: Game; subtype: 'virtual' | 'connection' }): Flow {
  return yield* meetingReveal({ g, subtype })
}

const meetingReveal = selectCards('meeting_of_minds',
  ({ g, subtype }: { g: Game; subtype: 'virtual' | 'connection' }) => ({
    side: R, pieces: g.runner.hand.filter((q) => g.subtype(q, subtype)), count: g.runner.hand.length,
    prompt: msg('Reveal {0} cards for 1₡ each', msg(subtype)),
    optional: true, verb: 'Reveal', gain: 1, hint: msg('Show them to the Corp. They stay in your grip.'),
  }),
  function* ({ g }: { g: Game }, list: Piece[]): Flow {
    reveal(g, list)
    g.gain(R, list.length)
  })

const sDobradoBypassConfirm = ask({ card: 's_dobrado', choose: 'spend-click-to-bypass' },
  ({ g, p }: CardContext) => g.yes(R, msg('Spend 1 click to bypass {0}?', cardName(g.run!.ice!)), p, 'optional'),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    g.changeClicks(R, -1, p, 'included')
    bypass(g, p, L.amount('clicks', L.clicks(1)), { kind: 'clicks', side: 'runner', amount: -1 })
  })

const windowRezConfirm = ask({ card: 'window_of_opportunity', choose: 'rez-for-free' },
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(C, msg('Rez {0} for free?', cardName(q)), p),
  function* ({ g, q }, accepted): Flow {
    if (accepted) yield* g.rez(q, Infinity)
  })

type Burner = { g: Game; list: Piece[]; placed?: { piece: Piece; bottom: boolean } }
type Placement = Burner & { q: Piece }

const chooseBurner = ask({ card: 'burner', choose: 'card-to-place-in-rd' },
  ({ placed, list }: Burner) => {
    const total = placed ? 2 : Math.min(2, list.length)
    const hint = !placed ? msg('Choose a card, then put it on top or bottom. Any card left over stays in HQ.')
      : placed.bottom ? msg('{0} is on the bottom of R&D.', cardName(placed.piece))
        : msg('{0} is on the top of R&D.', cardName(placed.piece))
    return choosePrints(R, msg('Move a card to R&D · {0} of {1}', placed ? 2 : 1, total), list, undefined, undefined, { hint })
  },
  function* (data, index): Flow {
    const q = data.list.splice(index, 1)[0]
    return yield* burnerPlacement({ ...data, q })
  })

const burnerPlacement = ask({ card: 'burner', choose: 'top-or-bottom-of-rd' },
  ({ g, q, placed }: Placement) => {
    const prior = placed && cardName(placed.piece)
    const top = msg('Top'), bottom = msg('Bottom')
    return g.choose(R, msg('Where in R&D should {0} go?', cardName(q)), [
      { value: 'top', ...(prior && !placed.bottom
        ? describe(msg('Top · above {0}', prior), { effect: top, detail: msg('Above {0}', prior) }) : labeled(top)) },
      { value: 'bottom', ...(prior && placed.bottom
        ? describe(msg('Bottom · below {0}', prior), { effect: bottom, detail: msg('Below {0}', prior) }) : labeled(bottom)) },
    ])
  },
  function* ({ g, list, q, placed }, toBottom): Flow {
    placeOnDeck(g, q, toBottom ? 'bottom' : 'top', 'runner')
    if (!list.length || placed) return
    return yield* chooseBurner({ g, list, placed: { piece: q, bottom: !!toBottom } })
  })

const meetingSearch = defineSearch('meeting_of_minds', R, ({ g, subtype }: { g: Game; subtype: 'virtual' | 'connection' }) => ({
  matches: q => q.card.type === 'resource' && g.subtype(q, subtype),
  prompt: msg('Find a {0} resource', msg(subtype)),
}))

const windowInstall = defineInstall('window_of_opportunity', R, ({ g }) => ({
  cards: g.runner.hand.filter(hwProg), prompt: msg('Install a program or hardware before the run?'),
  hint: msg('Then choose a server and derez 1 ice there if you can.'),
}))

const priceInstall = defineInstall('the_price', R, ({ g, p, set }: { g: Game; p: Piece; set: Piece[] }) => ({
  cards: set.filter(t => t.zone === 'discard'), discount: 3, source: p,
  prompt: msg('Install one of the cards just trashed?'),
}))

const bahiaInstall = defineInstall('bahia_bands', R, ({ g }) => ({
  cards: g.runner.hand, discount: 1, optional: false,
}))

const privilegedResource = defineInstall({ card: 'privileged_access', cardType: 'resource' }, R, ({ g }) => ({
  cards: g.runner.discard.filter(q => q.card.type === 'resource'), discount: 2,
  prompt: msg('Install a resource from your heap?'),
}))

const privilegedProgram = defineInstall({ card: 'privileged_access', cardType: 'program' }, R, ({ g }) => ({
  cards: g.runner.discard.filter(prog), prompt: msg('Install a program from your heap?'),
}))

const windowRun = runOn('window_of_opportunity', undefined, { prompt: msg('Where will you run and derez ice?') })

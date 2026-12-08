import { ask, after, follow, result } from '../../effects.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg, serverName } from '../../messages.ts'
import { choiceLabel } from '../../gameplayMessages.ts'
import { bypass, replaceBreach, secondRemoteRun } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'
import { publicCard } from '../../projection.ts'
import { encountersThisRun, isRunSource, runLimit } from '../../runLimits.ts'
import { choosePrints, duringRun, optionalWhen, orderAs, registry } from '../../api.ts'
import type { CardContext, Definition, Flow, Game, Piece } from '../../api.ts'
import {
  C,
  R,
  agenda,
  bottom,
  centralSite,
  counter,
  draw,
  freeRun,
  gain,
  hasTag,
  hwProg,
  defineInstall,
  defineModes,
  prog,
  rehostTrojan,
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

export const eventCards: Record<string, Definition> = {
  strike_fund: {
    when: { selfTrash: (_g, p) => !!p.marks.trashedFromHandOrDeck },
    play: gain(R, 4),
    trash: trashHand('strike_fund', msg('Gain 2₡ for trashing Strike Fund?'), { type: 'gain', amount: 2 }),
  },
  the_price: {
    play: function* (g, p) {
      const set = g.runner.deck.slice(0, 4)
      return yield* follow(g.trashMany(set, R), thePricePlayAfterTrashMany, { g, p, set })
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
    canPlay: (g) => !hasTag(g),
    play: runAt('hq'),
    on: {
      success: function* (g) {
        return yield* follow(g.tag(1), eyeForAnEyeOnSuccessAfterTag, { g })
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
    breachPreview: { from: 'archives' },
    canPlay: (g) => !hasTag(g),
    play: runAt('archives'),
    when: { tag: (_g, p, source) => p === source, replaceBreach: g => g.run?.server === 'archives' },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        yield* g.tag(1, false, p)
      },
      tag: function* (g, p) {
        if (threat(g) >= 3) yield* privilegedAccessModes(g, p, 2)
        else yield* privilegedAccessModes.build(g, p)['install-a-resource'].effect(g, p)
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
      return yield* follow(windowInstall({ g }), windowOfOpportunityPlayAfterInstall, { g, p })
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
    abilities: (g, p, s) =>
      s === R && p.counters.power > 0 && site(g)?.ice.length && g.rig.some((t) => g.subtype(t, 'trojan'))
        ? [
            {
              kind: 'ability',
              ...labeled(msg('Spend 1 power counter to move an installed trojan')),
              exec: function* () {
                return yield* spreeAbilitiesExecTarget({ g, p })
              },
            },
          ]
        : [],
  },
  trick_shot: {
    ai: { access: { server: 'rd', when: 'source', cards: 1 } },
    accessBonus: (_g, p, { success }) => success === 'rd' && !p.marks.again ? 1 : 0,
    creditFor: duringRun,
    play: runAt('rd', function* (g, p) { g.store(p, 4) }),
    when: {
      runEnd: (g, p) => g.run?.source === p && !p.marks.again && g.servers.some(remote),
      success: (g, p) => !p.marks.again && g.run?.server === 'rd',
    },
    on: {
      runEnd: secondRemoteRun,
      success: orderAs('fixed', function* (g, p) {
        g.store(p, 2)
        g.run!.extra++
      }),
    },
  },
  ashen_epilogue: {
    play: function* (g, p) {
      for (const q of [...g.runner.hand, ...g.runner.discard]) g.move(q, 'deck')
      g.shuffle(R)
      for (const q of g.runner.deck.slice(0, 5)) remove(g, q)
      return yield* follow(g.draw(R, 5), ashenEpiloguePlayAfterDraw, { g, p })
    },
  },
}

const thePricePlayAfterTrashMany = after({ card: 'the_price', do: 'install-set-aside-card' },
  function* ({ g, p, set }: { g: Game; p: Piece; set: Piece[] }): Flow {
    yield* priceInstall({ g, p, set })
  })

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
        L.event(L.text('Top of {server}', { server: L.msg('R&D') }), L.list(g.corp.deck.slice(0, 3).map(c => c.card.title))),
        R,
      )
  })

const eyeForAnEyeOnSuccessAfterTag = after({ card: 'eye_for_an_eye', do: 'increase-hq-access', amount: 1 },
  function* ({ g }: { g: Game }): Flow {
    if (g.run?.server === 'hq') g.run.extra++
  })

const eyeForAnEyeAccessAbilitiesExecTarget = ask({ card: 'eye_for_an_eye', choose: 'trash-from-grip' },
  ({ g, t }: { g: Game; t: Piece }) => g.pick(R, msg('Trash 1 from your grip to trash {0}', cardName(t.card.title)), g.runner.hand, false, undefined, { purpose: 'trash' }),
  function* ({ g, t }, q): Flow {
    if (q) {
      return yield* follow(g.trash(q), eyeForAnEyeAccessAbilitiesExecAfterTrash, { g, target: t })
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

const windowOfOpportunityPlayAfterInstall = after({ card: 'window_of_opportunity', do: 'run-server' },
  function* ({ g, p }: CardContext): Flow {
    yield* windowRun(g, p)
  })

const windowOfOpportunityOnRunStartTarget = ask({ card: 'window_of_opportunity', choose: 'derez-protecting-ice' },
  ({ g }: CardContext) => g.pick(R, msg('Derez 1 ice on {0}', serverName(site(g)!.label)), site(g)!.ice.filter(t => t.rezzed), false, undefined, {
    purpose: 'derez', hint: msg('The Corp may pay to rez it again on approach, or rez it for free when the run ends.'),
  }),
  function* ({ g, p }, q): Flow {
    if (q) {
      p.marks[q.uid] = 1
      q.rezzed = false
      yield* g.emit('derez', q)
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

const ashenEpiloguePlayAfterDraw = after({ card: 'ashen_epilogue', do: 'remove-from-game' },
  function* ({ g, p }: CardContext): Flow {
    remove(g, p)
  })

const eyeForAnEyeAccessAbilitiesExecAfterTrash = result({ card: 'eye_for_an_eye', do: 'trash-faceup' })

const meetingOfMindsPlayConfirm = ask({ card: 'meeting_of_minds', choose: 'search-stack-for-resource' },
  ({ g, p, subtype }: { g: Game; p: Piece; subtype: 'connection' | 'virtual' }) => g.yes(R, msg('Search your stack for a {0} resource before revealing from your grip?', msg(subtype)), p),
  function* ({ g, subtype }, answer): Flow {
    if (!answer) return yield* revealResources({ g, subtype })
    const find = meetingSearch({ g, subtype })
    return yield* follow(find, meetingOfMindsPlayAfterSearch, { g, subtype })
  })

const spreeAbilitiesExecTargetPrompt = ask({ card: 'spree', choose: 'host-ice' },
  ({ g, q }: { g: Game; p: Piece; q: Piece }) => g.pick(R, msg('Host {0} on which ice?', cardName(q.card.title)), site(g)!.ice,
    false, undefined, { purpose: 'hostOnIce' }),
  function* ({ g, p, q }, host): Flow {
    if (host) {
      rehostTrojan(q, host)
      const trojan = publicCard(q) ? L.card(q.card.title) : L.msg('a trojan')
      const ice = publicCard(host) ? L.card(host.card.title) : L.msg('ice on {0}', L.server(site(g)!))
      g.log(L.runner(L.text('Runner spends {counter} to move {card} to {card2}',
        { counter: L.counter(1, 'power'), card: trojan, card2: ice }), L.card(p.card.title)))
    }
  })

const meetingOfMindsPlayAfterSearch = after({ card: 'meeting_of_minds', do: 'reveal-matching-resources' }, revealResources)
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
  ({ g, p }: CardContext) => g.yes(R, msg('Spend 1 click to bypass {0}?', cardName(g.run!.ice!.card.title)), p, 'optional'),
  function* ({ g, p }, accepted): Flow {
    if (!accepted) return
    g.changeClicks(R, -1, p, 'included')
    bypass(g, p, L.amount('clicks', L.clicks(1)))
  })

const windowRezConfirm = ask({ card: 'window_of_opportunity', choose: 'rez-for-free' },
  ({ g, p, q }: { g: Game; p: Piece; q: Piece }) => g.yes(C, msg('Rez {0} for free?', cardName(q.card.title)), p),
  function* ({ g, q }, accepted): Flow {
    if (accepted) yield* g.rez(q, Infinity)
  })

type Burner = { g: Game; list: Piece[]; placed?: { piece: Piece; bottom: boolean } }
type Placement = Burner & { q: Piece }

const chooseBurner = ask({ card: 'burner', choose: 'card-to-place-in-rd' },
  ({ placed, list }: Burner) => {
    const total = placed ? 2 : Math.min(2, list.length)
    const hint = !placed ? msg('Choose a card, then put it on top or bottom. Any card left over stays in HQ.')
      : placed.bottom ? msg('{0} is on the bottom of R&D.', cardName(placed.piece.card.title))
        : msg('{0} is on the top of R&D.', cardName(placed.piece.card.title))
    return choosePrints(R, msg('Move a card to R&D · {0} of {1}', placed ? 2 : 1, total), list, undefined, undefined, { hint })
  },
  function* (data, index): Flow {
    const q = data.list.splice(index, 1)[0]
    return yield* burnerPlacement({ ...data, q })
  })

const burnerPlacement = ask({ card: 'burner', choose: 'top-or-bottom-of-rd' },
  ({ g, q, placed }: Placement) => g.choose(R, msg('Where in R&D should {0} go?', cardName(q.card.title)), [
    { value: 'top', ...(placed && !placed.bottom
        ? choiceLabel({ kind: 'placement', bottom: false, card: placed.piece.card.title }) : { ...labeled(msg('Top')) }) },
    { value: 'bottom', ...(placed?.bottom
        ? choiceLabel({ kind: 'placement', bottom: true, card: placed.piece.card.title }) : { ...labeled(msg('Bottom')) }) },
  ]),
  function* ({ g, list, q, placed }, toBottom): Flow {
    if (toBottom) bottom(g, q)
    else g.move(q, 'deck')
    if (!list.length || placed) return
    return yield* chooseBurner({ g, list, placed: { piece: q, bottom: !!toBottom } })
  })

const bahiaBandsModes = defineModes('bahia_bands', (g, p) => ({
  'draw-2-cards': { ...labeled(msg('Draw 2 cards')), effect: draw(R, 2) },
  'install-at-a-1-credit-discount': {
    ...labeled(msg('Install from your grip for 1₡ less')),
    warning: () => g.runner.hand.some(t => g.canInstall(t, 1)) ? undefined : msg('Nothing to install'),
    effect: function* (g) {
      yield* bahiaInstall({ g })
    },
  },
  'remove-1-tag': {
    ...labeled(msg('Remove 1 tag')),
    warning: () => g.runner.tags ? undefined : msg('No tags'),
    effect: function* (g, p) {
      yield* g.removeTags(1, p)
    },
  },
  'get-4-credits-for-trashing': {
    ...labeled(msg('4₡ for trash costs this run')),
    effect: function* (g, p) {
      g.store(p, 4)
    },
  },
}))

const privilegedAccessModes = defineModes('privileged_access', (g, p) => ({
  'install-a-resource': {
    ...labeled(msg('Install a resource from the heap for 2₡ less')),
    warning: () => g.runner.discard.some(t => t.card.type === 'resource' && g.canInstall(t, 2)) ? undefined : msg('No eligible resource'),
    effect: function* () {
      yield* privilegedResource({ g })
    },
  },
  'install-a-program': {
    ...labeled(msg('Install a program from the heap')),
    warning: () => g.runner.discard.some(t => prog(t) && g.canInstall(t)) ? undefined : msg('No eligible program'),
    effect: function* () {
      yield* privilegedProgram({ g })
    },
  },
}), {
  first: () => msg('Choose the order. You can skip either install.'),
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

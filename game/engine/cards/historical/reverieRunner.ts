import { afterPayout, hostedCredits } from '../shared/hostedCredits.ts'
import { psiEffect } from '../shared/psi.ts'
import { boardCosts } from '../../actionTerms.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { cardPool } from '../../cardPool.ts'
import { registry, type CardContext, type Game, type Piece, type Definition, type Effect } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { optionalQuestion } from '../../publicQuestion.ts'
import { abilityCost } from '../shared/abilityRules.ts'
import { msg, labeled, cardName, joinMessages } from '../../messages.ts'
import { counter } from '../../logMessages.ts'
import { canDeclineTrashDiscount, discountTarget } from '../../pieces.ts'
import { needCounter } from '../../activated.ts'
import { central } from '../../state.ts'
import { C, R } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { defineInstall, defineRDOrder, link, psi, remote } from '../shared/events.ts'
import { source } from '../shared/gateway.ts'
import { mayGain } from '../shared/optionalRewards.ts'
import { paid, click, turn } from '../shared/rig.ts'
import { runAt, runOn, replaceBreach } from '../shared/runs.ts'
import { selectCards } from '../shared/selection.ts'

type Target = CardContext & { t: Piece }
const trash = msg('Trash this card'),
  draw = (n: number) => msg('Draw {0} cards', n),
  cash = (n: number) => msg('Gain {0} credits', n)
const firstSuccess = (g: Game) => g.flags.success === 1
const kyubanPass = { credits: 2 }
const turnStart = (g: Game) => g.active === R
const divide = cardRule('divide_and_conquer', ({ g }: CardContext) => g.breach('rd', undefined, true), {
  owns: child => child.mechanic === 'breach-server' && 'server' in child.selection && child.selection.server === 'hq',
})
const pig = cardRule(
  'guinea_pig',
  function* ({ g, p }: CardContext) {
    g.gain(R, 10, p)
  },
  { owns: child => child.trash },
)
type Patch = Target & { discount?: number; removeAfter?: boolean }
const patchDiscount = 2
const usePatch = cardRule(
  'patchwork',
  function* ({ g, t, discount, removeAfter }: Patch) {
    if (discount !== undefined) return yield* g.install(t, undefined, discount + patchDiscount)
    t.marks.patched = 1
    if (g.canPlay(t)) return yield* g.play(t, removeAfter)
    delete t.marks.patched
    delete g.flags['cardClicks:' + t.uid]
  },
  child => child.trash,
)
const patch = ask(
  { card: 'patchwork', choose: 'discount' },
  ({ g, p, t, discount }: Patch) =>
    g.pick(
      R,
      joinMessages([msg('Trash a card from the grip'), cardName(t), msg('−{0}', msg('{0}₡', patchDiscount))]),
      g.runner.hand.filter(q => discountTarget(g, t, q)),
      canDeclineTrashDiscount(g, t, discount),
      p,
    ),
  function* (d, q) {
    const { g, p, t, discount, removeAfter } = d
    if (q) {
      p.marks.used = g.serial
      return yield* usePatch.resolve(d, g.trashCosts([q]))
    }
    t.marks.declinedTrashDiscount = 1
    if (discount !== undefined) return yield* g.install(t, undefined, discount)
    return yield* g.play(t, removeAfter)
  },
)
const sabotage = cardRule(
  'hijacked_router',
  function* ({ g, p }: CardContext) {
    g.gain(C, -Math.min(3, g.corp.credits), p)
  },
  child => child.trash,
)
const router = ask(
  { card: 'hijacked_router', choose: 'credits' },
  ({ g, p }: CardContext) =>
    g.yes(R, { prompt: cardName(p), yesTerms: { cost: trash, effect: msg('Corp loses {0} credits', 3) } }, p),
  function* (d, yes) {
    if (yes) return yield* sabotage.resolve(d, d.g.trashCosts([d.p]))
  },
)
const districtCards = (g: Game) => g.runner.discard.filter(t => t.card.faction === g.runner.identity.card.faction)
const district = ask(
  { card: 'district_99', choose: 'grip' },
  ({ g, p }: CardContext) => g.pick(R, msg('Grip'), districtCards(g), false, p),
  function* ({ g }, t) {
    if (t) g.move(t, 'hand')
  },
)
const takeTag = cardRule(
  'liza_talking_thunder_prominent_legislator',
  ({ g, p }: CardContext) => g.tag(1, false, p),
  child => child.draw,
)
const bury = ask(
  { card: 'paragon', choose: 'bottom' },
  ({ g, t }: Target) => g.yes(R, msg('Bottom of stack'), t),
  function* ({ g, t }, yes) {
    if (yes && g.runner.deck[0] === t) g.runner.deck.push(g.runner.deck.shift()!)
  },
)
const paragon = ask(
  { card: 'paragon', choose: 'look' },
  ({ g, p }: CardContext) => g.yes(R, joinMessages([cash(1), msg('Top of stack')]), p),
  function* ({ g, p }, yes) {
    if (!yes) return
    g.gain(R, 1, p)
    const t = g.runner.deck[0]
    if (t) {
      g.lookAtTop(R, [t])
      return yield* bury({ g, p, t })
    }
  },
)
const deposit = ask(
  { card: 'bankroll', choose: 'store' },
  ({ g, p }: CardContext) => g.yes(R, msg('+{0}', msg('{0}₡', 1)), p),
  function* ({ g, p }, yes) {
    if (yes) g.store(p, 1)
  },
)
const pocket = cardRule(
  'bankroll',
  function* ({ g, p, n }: CardContext & { n: number }) {
    g.gain(R, n, p)
  },
  child => child.trash,
)
const thunder = defineInstall('thunder_art_gallery', R, ({ g, p }: CardContext) => ({
  source: p,
  cards: g.runner.hand,
  discount: 1,
  optional: true,
}))
const firstTag = (g: Game) => g.flags.tagEscapes === 1
const gallery: Effect = (g, p) => thunder({ g, p })
const reorder = defineRDOrder('insight', C, { inPlace: true })
const insightRule = cardRule(
  'insight',
  function* ({ g, p }: CardContext) {
    g.revealCards(C, g.corp.deck.slice(0, 4), { by: p })
  },
  { owns: child => child.choice === 'arrange-rd' },
)
const insight = ask(
  { card: 'insight', choose: 'reorder' },
  ({ g, p }: CardContext) => g.yes(C, msg('Apply order'), p),
  function* ({ g, p }, yes) {
    const top = g.corp.deck.slice(0, 4)
    if (yes) {
      g.lookAtTop(C, top)
      return yield* insightRule.resolve({ g, p }, reorder({ g, source: p, top }))
    }
    g.revealCards(C, top, { by: p })
  },
)
const three = (g: Game, p: Piece) => needCounter(p, 'power', 3)
const startClick = cardRule(
  'algernon',
  function* ({ g, p }: CardContext) {
    p.marks.used = g.serial
    g.delayForTurn(p)
    g.changeClicks(R, 1, p)
  },
  child => child.paying,
)
const clickCost = abilityCost(2)
const algernon = optionalQuestion({ card: 'algernon', choose: 'click' }, {
  ready: clickCost.ready,
  offer: ({ g, p }) => g.yes(R, { prompt: cardName(p), yesTerms: { effect: msg('Gain 1 click'), cost: clickCost.cost } }, p),
  resolve: function* (d, yes) {
    if (yes) return yield* startClick.resolve(d, clickCost.pay(d))
  },
})
const reboot = selectCards(
  'reboot',
  ({ g, p }: CardContext) => ({
    side: R,
    prompt: msg('Install facedown'),
    pieces: g.runner.discard,
    count: 5,
    optional: true,
    verb: 'Install',
    focus: p,
  }),
  function* ({ g, p }, list) {
    return yield* g.installFacedown(list, p)
  },
)
const office = ask(
  { card: 'office_supplies', choose: 'income' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      cardName(p),
      [
        { value: 'gain', ...labeled(cash(4)) },
        { value: 'draw', ...labeled(draw(4)) },
      ],
      p,
    ),
  function* ({ g, p }, i) {
    if (i) return yield* g.draw(R, 4)
    g.gain(R, 4, p)
  },
)
const guestIDs = (g: Game) =>
  cardPool(g).all
    .filter(
      c =>
        registry[c.id] &&
        c.type === 'identity' &&
        c.subtypes.includes('g mod') &&
        c.faction !== g.runner.identity.card.faction,
    )
    .sort((a, b) => a.id.localeCompare(b.id))
const guest = ask(
  { card: 'dj_fenris', choose: 'identity' },
  ({ g, p }: CardContext) =>
    g.choose(
      R,
      msg('Identity'),
      guestIDs(g).map(c => ({ value: c.id, ...labeled(cardName(c)) })),
      p,
    ),
  function* ({ g, p }, i) {
    g.hostIdentity(p, guestIDs(g)[i].id)
  },
)
const laborPick = selectCards(
  'labor_rights',
  ({ g, p }: CardContext) => ({
    side: R,
    prompt: msg('Shuffle into stack'),
    pieces: g.runner.discard,
    count: 3,
    verb: 'Shuffle',
    focus: p,
  }),
  function* ({ g }, list) {
    for (const t of list) g.move(t, 'deck')
    g.shuffle(R)
    return yield* g.draw(R, 1)
  },
)
const labor = cardRule('labor_rights', laborPick, child => child.trash)
const funded = cardRule(
  'crowdfunding',
  ({ g, p }: CardContext) => afterPayout(g, 'crowdfunding', p),
  child => child.trash,
)
const crowd = ask(
  { card: 'crowdfunding', choose: 'recur' },
  ({ g, p }: CardContext) => g.yes(R, msg('Install {0}?', cardName(p)), p),
  function* ({ g, p }, yes) {
    if (yes) return yield* g.install(p, undefined, Infinity)
  },
)
const canCrowdfund = (g: Game, p: Piece) => p.zone === 'discard' && turnStart(g) && g.flags.success >= 3

export const reverieRunner: Record<string, Definition> = {
  nathaniel_gnat_hall_one_of_a_kind: {
    runnerPayoff: { credits: true },
    ...turn(function* (g, p) {
      if (g.runner.hand.length <= 2) g.gain(R, 1, p)
    }),
  },
  divide_and_conquer: {
    play: runAt('archives'),
    when: { afterAttackedBreach: (g, p) => source(g, p) && g.run!.server === 'archives' },
    on: { afterAttackedBreach: (g, p) => divide.resolve({ g, p }, g.breach('hq', undefined, true)) },
  },
  guinea_pig: { runnerPayoff: { credits: true }, play: (g, p) => pig.resolve({ g, p }, g.trashMany(g.runner.hand.slice(), R)) },
  patchwork: {
    mod: { mu: () => 1, playCost: (_g, _p, t) => (t?.marks.patched ? -patchDiscount : 0) },
    discountByTrash: {
      amount: patchDiscount,
      available: (g, p) => p.marks.used !== g.serial,
      offer: (g, p, t, discount, removeAfter) => patch({ g, p, t, discount, removeAfter }),
    },
  },
  hijacked_router: {
    tracksNewRemote: true,
    when: { install: (_g, _p, t) => !!t?.marks.createdRemote, success: g => g.run!.server === 'archives' },
    on: {
      install: function* (g, p) {
        if (g.corp.credits) g.gain(C, -1, p)
      },
      success: (g, p) => router({ g, p }),
    },
  },
  district_99: {
    when: { trash: (g, _p, t) => !!t?.marks.trashBatch && g.flags['firstEquipment:' + t.uid] === t.marks.trashBatch },
    on: { trash: mayGain('power') },
    abilities: click(
      { effect: msg('Grip'), ...boardCosts.counter(3, 'power') },
      undefined,
      function* (g, p) {
        addCounters(g, p, 'power', -3)
        return yield* district({ g, p })
      },
      (g, p) => three(g, p) ?? (districtCards(g).length ? undefined : msg('No eligible card')),
    ),
  },
  liza_talking_thunder_prominent_legislator: {
    runnerPayoff: { draw: true },
    when: {
      success: g =>
        central(g.run!.server) &&
        ['archives', 'hq', 'rd'].reduce((n, s) => n + (g.flags['success:' + s] || 0), 0) === 1,
    },
    on: { success: (g, p) => takeTag.resolve({ g, p }, g.draw(R, 2)) },
  },
  hot_pursuit: {
    runnerPayoff: { credits: true },
    play: runAt('hq'),
    when: { success: (g, p) => source(g, p) && g.run!.server === 'hq' },
    on: {
      success: function* (g, p) {
        g.gain(R, 9, p)
        return yield* g.tag(1, false, p)
      },
    },
  },
  paragon: { runnerPayoff: { credits: true }, mod: { mu: () => 1 }, when: { success: firstSuccess }, on: { success: (g, p) => paragon({ g, p }) } },
  bankroll: {
    on: { success: (g, p) => deposit({ g, p }) },
    abilities: paid(
      publicQuote((_g, p) => ({ cost: trash, effect: cash(p.counters.credit || 0) })),
      (g, p) => pocket.resolve({ g, p, n: p.counters.credit || 0 }, g.trashCosts([p])),
    ),
  },
  thunder_art_gallery: {
    when: { avoidedTag: firstTag, removeTag: g => !g.flags.corpRemovedTag && firstTag(g) },
    on: { avoidedTag: gallery, removeTag: gallery },
  },
  miss_bones: {
    install: function* (g, p) {
      g.store(p, 12, 'install')
    },
    creditFor: (_g, _p, purpose, t) => purpose === 'trash' && t?.zone === 'installed',
    empty: (g, p) => g.trash(p),
  },
  akiko_nisei_head_case: {
    when: { breach: g => !!g.run?.flags['breaching:rd'] },
    on: { breach: psi('akiko_nisei_head_case') },
    psi: {
      match: msg('Access 1 additional card'),
      differ: msg('No effect'),
      resolve: psiEffect('extraAccess'),
    },
  },
  insight: { play: (g, p) => insight({ g, p }) },
  minds_eye: {
    mod: { mu: () => 1 },
    when: { success: g => g.run?.server === 'rd' },
    on: { success: mayGain('power') },
    abilities: click(
      { effect: msg('Breach R&D'), ...boardCosts.counter(3, 'power') },
      undefined,
      function* (g, p) {
        addCounters(g, p, 'power', -3)
        return yield* g.breach('rd', 'off-run', true)
      },
      three,
    ),
  },
  mache: {
    runnerPayoff: { draw: true },
    when: { accessTrash: (g, _p, t) => g.flags.accessTrash === 1 && !!t?.card.trash },
    on: { accessTrash: (g, p, t) => mayGain('power', t!.card.trash!)(g, p) },
    abilities: paid(
      { effect: draw(1), cost: counter(3, 'power') },
      function* (g, p) {
        addCounters(g, p, 'power', -3)
        return yield* g.draw(R, 1)
      },
      three,
    ),
  },
  kyuban: {
    ai: { passHost: kyubanPass },
    runnerPayoff: { credits: true },
    hostIce: true,
    when: { passIce: (_g, p, t) => t === p.host },
    on: {
      passIce: function* (g, p) {
        g.gain(R, kyubanPass.credits, p)
      },
    },
  },
  psych_mike: {
    runnerPayoff: { credits: true },
    when: {
      runEnd: g =>
        g.run?.server === 'rd' && g.run.successful && g.flags.successfulRDEnds === 1 && !!g.run.flags.rdAccessed,
    },
    on: { runEnd: (g, p) => mayGain('credit', g.run!.flags.rdAccessed)(g, p) },
  },
  algernon: {
    when: {
      turnStart,
      turnEnd: (g, p) => turnStart(g) && !g.flags.success && !!p.marks.untilEndOfTurn
        && g.rig.some(t => t.uid === p.uid && t.marks.used === g.serial),
    },
    on: {
      turnStart: algernon,
      turnEnd: function* (g, p) {
        const live = g.rig.find(t => t.uid === p.uid && t.marks.used === g.serial)
        if (live) yield* g.trash(live)
      },
    },
  },
  reboot: {
    play: runAt('archives'),
    removeAfterPlay: true,
    when: { replaceBreach: (g, p) => source(g, p) && g.run!.server === 'archives' && !g.run!.flags.noBreach },
    on: {
      replaceBreach: function* (g, p) {
        replaceBreach(g, p)
        return yield* reboot({ g, p })
      },
    },
  },
  office_supplies: { runnerPayoff: { draw: true, credits: true }, cost: g => -link(g), play: (g, p) => office({ g, p }) },
  dj_fenris: {
    hostsIdentity: true,
    install: (g, p) => guest({ g, p }),
    // Fenris gains the guest’s text, but not its subtypes. Recurring
    // credits are counters on the resource and first refill next turn.
    recurringAmount: (g, p) => {
      const t = g.hosted(p).find(t => t.marks.guestIdentity)
      return t ? registry[t.id].recurringAmount?.(g, p) ?? registry[t.id].recurring ?? 0 : 0
    },
    creditFor: (g, p, purpose, target) => {
      const t = g.hosted(p).find(t => t.marks.guestIdentity)
      return !!t && !!registry[t.id].creditFor?.(g, p, purpose, target)
    },
  },
  labor_rights: {
    runnerPayoff: { draw: true },
    removeAfterPlay: true,
    play: (g, p) => labor.resolve({ g, p }, g.trashMany(g.runner.deck.slice(0, 3), R)),
  },
  crowdfunding: {
    runnerPayoff: { draw: true, credits: true },
    install: function* (g, p) {
      g.store(p, 3, 'install')
    },
    discardTriggers: ['turnEnd'],
    couldReact: { turnEnd: canCrowdfund },
    when: { turnStart, turnEnd: canCrowdfund },
    on: {
      turnStart: (g, p) => hostedCredits(g, p, {
        kind: 'crowdfunding', resolve: child => funded.resolve({ g, p }, child),
      }),
      turnEnd: (g, p) => crowd({ g, p }),
    },
  },
  watch_the_world_burn: {
    play: runOn('watch_the_world_burn', remote),
    when: {
      access: (g, p, t) => source(g, p) && !!g.run?.successful && !central(g.run.server) &&
        !g.run.flags.burned && t?.card.type !== 'agenda',
    },
    on: {
      access: function* (g, _p, t) {
        g.run!.flags.burned = 1
        g.runner.identity.marks['removeOnAccess:' + t!.id] = 1
        return yield* g.uninstall(t!, 'removed')
      },
    },
  },
}

import { stackSearch } from '../shared/stackSearch.ts'
import { abilityMode, historicalModes, type CardContext, type Definition, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { needHosted } from '../../activated.ts'
import { needPayment } from '../../requirements.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { R, hwProg } from '../shared/events.ts'
import { expose } from '../shared/expose.ts'
import { publicQuote } from '../shared/abilityDisplay.ts'
import { click, ice } from '../shared/gateway.ts'
import { paid, pay } from '../shared/rig.ts'
import { selectCards } from '../shared/selection.ts'

type Target = CardContext & { t: Piece }
const cortezFee = (p: Piece) => p.id === 'reboot_cortez_chip' ? 3 : 2
const chipTarget = ask({ card: 'cortez_chip', choose: 'target-ice' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose ice'), ice(g), false, p),
  function* ({ g, p }, t) {
    if (!t) return
    const m = t.marks
    m.extraRez = (m.extraRezTurn === g.serial ? m.extraRez : 0) + cortezFee(p)
    m.extraRezTurn = g.serial
  })
const chipTrash = cardRule('cortez_chip', chipTarget, child => child.trash)
type Uplink = CardContext & { cards: Piece[] }
const uplink = cardRule('satellite_uplink', function* ({ g, p, cards }: Uplink): Flow {
  if (cards.length > 1) return yield* uplink.resolve({ g, p, cards: cards.slice(1) }, expose(g, p, cards[0]))
  if (cards.length) return yield* expose(g, p, cards[0])
}, child => child.mechanic === 'expose' || child.event === 'expose')
const uplinkTargets = selectCards('satellite_uplink', ({ g, p }: CardContext) => ({
  side: R, prompt: msg('Expose'), verb: 'Expose',
  pieces: g.installed('corp').filter(q => !q.rezzed && !q.faceup), focus: p, optional: true,
  count: p.id === 'reboot_satellite_uplink' ? 3 : 2,
}), function* ({ g, p }, cards): Flow {
  if (cards.length) return yield* uplink.resolve({ g, p, cards: cards.slice(1) }, expose(g, p, cards[0]))
})

const feedbackCost = 1
const canBreak = (g: Game, p: Piece) => !!g.run?.ice?.rezzed && g.run.subs.some(s => !s.broken && !s.fired) &&
  g.breakLimit(g.run.ice, p) > 0 && g.money(R, 'ability', p) >= feedbackCost
const feedback = cardRule('e3_feedback_implants', function* ({ g, p }: CardContext) {
  return yield* g.breakSubs(p, 1, undefined, feedbackCost)
}, child => child.paying)
const feedbackOffer = ask({ card: 'e3_feedback_implants', choose: 'break-another' },
  ({ g, p, declineForBreak }: CardContext & { declineForBreak?: boolean }) => g.yes(R, {
    prompt: msg('Break 1 · 1₡'), paidSubCost: feedbackCost, repeatDuringBreak: declineForBreak ? 'break' : undefined,
  }, p),
  function* ({ g, p }, yes) {
    if (yes) return yield* feedback.resolve({ g, p }, pay(g, p, feedbackCost))
  })
const joshua = ask({ card: 'joshua_b', choose: 'gain-click' },
  ({ g, p }: CardContext) => g.yes(R, {
    prompt: msg('Gain 1 click from {0}?', cardName(p)),
    yes: joinMessages([msg('Gain 1 click'), msg('{0} tag', 1)]),
  }, p),
  function* ({ g, p }, yes) {
    if (!yes) return
    g.changeClicks(R, 1, p)
    g.delayForTurn(p)
  })
const snitchJack = ask({ card: 'snitch', choose: 'escape' },
  ({ g, p }: CardContext) => g.yes(R, msg('Jack out'), p),
  function* ({ g }, yes) { if (yes) return yield* g.jackOut() })
const snitch = cardRule('snitch', function* ({ g, p }: CardContext) {
  if (!g.run!.flags.noJackOut) return yield* snitchJack({ g, p })
}, child => child.mechanic === 'expose' || child.event === 'expose')
const snitchExpose = ask({ card: 'snitch', choose: 'expose' },
  ({ g, p }: Target) => g.yes(R, msg('Expose'), p),
  function* ({ g, p, t }, yes) {
    if (!yes) return
    g.run!.flags[p.uid] = 1
    return yield* snitch.resolve({ g, p }, expose(g, p, t))
  })
// A heap replay can keep the same card UID. Each play returns its own
// installation, even when the Runner reverses the turn-end trigger order.
const testKey = (g: Game, p: Piece) => 'return:' + ((g.cardPoolVersion ?? 4) >= 6 && p.playAction ? p.playAction.key : p.uid)
const testTarget = (g: Game, p: Piece) => g.rig.find(q => q.marks[testKey(g, p)] === g.serial)
const testProgram = stackSearch('test_run', ask({ card: 'test_run', choose: 'program' },
  ({ g, p, stack }: CardContext & { stack: boolean }) => g.pick(R, msg('Choose a card to install'),
    (stack ? g.runner.deck : g.runner.discard).filter(t => t.card.type === 'program' && g.canInstall(t, Infinity)),
    stack, p, { installDiscount: Infinity }),
  function* ({ g, p, stack }, q) {
    if (stack) {
      if (q) g.move(q, 'other')
      g.shuffle(R)
    }
    if (!q) return
    p.marks.untilEndOfTurn = 1
    q.marks[testKey(g, p)] = g.serial
    return yield* g.install(q, undefined, Infinity)
  }))
const testPile = ask({ card: 'test_run', choose: 'source' }, ({ g, p }: CardContext) =>
  g.choose(R, cardName(p), [{ value: 'stack', ...labeled(msg('Stack')) }, { value: 'heap', ...labeled(msg('Heap')) }], p),
  function* (data, i) { return yield* testProgram({ ...data, stack: !i }) })

function* finishWorkshop(g: Game, t: Piece): Flow {
  if (!g.canInstall(t, Infinity)) return yield* g.trashMany([t], 'game')
  return yield* g.install(t, undefined, Infinity)
}
const hostWorkshop = ask({ card: 'personal_workshop', choose: 'host-card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Host'), g.runner.hand.filter(hwProg), false, p),
  function* ({ g, p }, t) {
    if (!t) return
    g.host(p, t, true)
    const cost = t.card.cost ?? 0
    if (cost) addCounters(g, t, 'power', cost, p)
    else return yield* finishWorkshop(g, t)
  })
const advanceWorkshop = ask({ card: 'personal_workshop', choose: 'spend-power' },
  ({ g, p }: CardContext) => g.pick(R, msg('Spend {0} power counter', 1), g.hosted(p), false, p),
  function* ({ g, p }, t) {
    if (t && !addCounters(g, t, 'power', -1, p)) return yield* finishWorkshop(g, t)
  })
const workshop = cardRule('personal_workshop', advanceWorkshop, child => child.paying)
const surgeTargets = (g: Game) => g.rig.filter(t => t.card.type === 'program' && t.marks.gainedVirus === g.serial)
const surge = ask({ card: 'surge', choose: 'program' },
  ({ g, p }: CardContext) => g.pick(R, msg('{0} virus', 2), surgeTargets(g), false, p),
  function* ({ g, p }, t) {
    if (t) addCounters(g, t, 'virus', 2, p)
    if (t?.host && g.observes('weakHost')) return yield* g.emit('weakHost')
  })
const krakenTrash = ask({ card: 'kraken', choose: 'ice' },
  ({ g, p, server }: CardContext & { server: string }) => g.pick('corp', msg('Choose ice'),
    ice(g).filter(t => t.server === server), false, p, { purpose: 'trash' }),
  function* ({ g }, t) { if (t) return yield* g.trashMany([t], 'corp') })
const kraken = ask({ card: 'kraken', choose: 'server' },
  ({ g, p }: CardContext) => g.choose(R, msg('Choose a server'),
    g.servers.map(s => ({ value: s.id, ...labeled(serverName(s.label)) })), p, 'targetServer'),
  function* ({ g, p }, i) { return yield* krakenTrash({ g, p, server: g.servers[i].id }) })
type Draw = CardContext & { drawn: Piece[] }
const liBottom = ask({ card: 'mr_li', choose: 'bottom-of-stack' },
  ({ g, p, drawn }: Draw) => g.pick(R, msg('Return to stack bottom'), drawn.filter(q => q.zone === 'hand'), false, p),
  function* ({ g }, t) { if (t) placeOnDeck(g, t, 'bottom') })
const li = cardRule('mr_li', liBottom, child => child.draw, undefined,
  (data, event) => { if (event.kind === 'drawn') data.drawn = event.cards })

export const genesisChoices: Record<string, Definition> = {
  cortez_chip: {
    abilities: paid(publicQuote((_g, p) => ({ effect: joinMessages([msg('Rez cost'), msg('{0}₡', cortezFee(p))]), cost: msg('Trash this card') })),
      (g, p) => chipTrash.resolve({ g, p }, g.trashAsCost(p)), g => ice(g).length ? undefined : msg('No eligible ice')),
  },
  satellite_uplink: { play: (g, p) => uplinkTargets({ g, p }) },
  e3_feedback_implants: {
    conditionalBreak: true,
    when: { break: canBreak }, on: { break: function* (g, p) {
      if (canBreak(g, p)) return yield* feedbackOffer({
        g, p, ...((g.cardPoolVersion ?? 4) >= 6 && g.groupBreakDeclines(R) && { declineForBreak: true }),
      })
    } },
  },
  joshua_b: {
    when: { turnStart: g => g.active === R, turnEnd: (_g, p) => !!p.marks.untilEndOfTurn },
    on: { turnStart: (g, p) => joshua({ g, p }), turnEnd: (g, p) => g.tag(1, false, p) },
  },
  snitch: {
    when: { approachIce: (g, p, t) => !!t && !t.rezzed && !g.run!.flags[p.uid] },
    on: { approachIce: (g, p, t) => snitchExpose({ g, p, t: t! }) },
  },
  test_run: {
    play: (g, p) => testPile({ g, p }),
    orderText: { turnEnd: (g, p) => {
      const target = testTarget(g, p)
      return target ? joinMessages([msg('Return a card to the top of your stack'), cardName(target)]) : msg('No effect if resolved now.')
    } },
    on: { turnEnd: function* (g, p) {
      const target = testTarget(g, p)
      if (target) return yield* g.uninstall(target, 'deck')
    } },
  },
  personal_workshop: {
    hosts: { side: R, installed: false, accepts: c => c.type === 'program' || c.type === 'hardware' },
    when: { turnStart: (g, p) => g.active === R && !!g.hosted(p).length },
    on: { turnStart: (g, p) => advanceWorkshop({ g, p }) },
    abilities: historicalModes(
      abilityMode('host', click(msg('Host'), undefined, (g, p) => hostWorkshop({ g, p }))),
      abilityMode('remove-power', paid({ effect: msg('Spend {0} power counter', 1), cost: msg('{0}₡', 1) },
        (g, p) => workshop.resolve({ g, p }, pay(g, p, 1)),
        (g, p) => needHosted(g, p) ?? needPayment(g, R, 1, 'ability', p))),
    ),
  },
  surge: { tracksVirus: true, playRestriction: g => surgeTargets(g).length ? undefined : msg('No eligible program'),
    play: (g, p) => surge({ g, p }) },
  kraken: { playRestriction: g => g.flags.steal ? undefined : msg('Play only if you stole an agenda this turn.'),
    play: (g, p) => kraken({ g, p }) },
  mr_li: {
    runnerPayoff: { draw: true },
    abilities: click(joinMessages([msg('Draw 2 cards'), msg('Return to stack bottom')]), undefined,
      (g, p) => li.resolve({ g, p, drawn: [] }, g.draw(R, 2))),
  },
}

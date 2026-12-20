import { stackSearch } from '../shared/stackSearch.ts'
import { cardTypeLabels, cardTypeOptions, chooseCardType } from '../shared/typeChoices.ts'
import { access } from './access.ts'
import { choiceValue, type CardContext, type Definition, type EncounterSub, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { gainCredits, termsOffer } from '../../actionTerms.ts'
import { breakTargetReason } from '../../breakRequirements.ts'
import { describeSub, displayedSubs, replacementSub } from '../../encounterSubs.ts'
import { activated, needEncounter, needUnused } from '../../activated.ts'
import { cardName, joinMessages, labeled, msg, serverName } from '../../messages.ts'
import * as L from '../../logMessages.ts'
import { gripForInstall, def } from '../../pieces.ts'
import { firstRunEvent, isRunEvent } from '../../turnLimits.ts'
import { needFirstAction, R, C } from '../shared/events.ts'
import { expose } from '../shared/expose.ts'
import { central, click, gain, ownerTurn, source } from '../shared/gateway.ts'
import { firstHQ, money, paid, pay } from '../shared/rig.ts'
import { bypass, replaceBreach, runAt, runOn } from '../shared/runs.ts'
import { abilityDisplay } from '../shared/abilityDisplay.ts'
import type { Match } from '../../match.ts'

const silhouette = ask({ card: 'silhouette_stealth_operative', choose: 'expose' },
  ({ g, p }: CardContext) => g.pick(R, msg('Expose'), g.installed(C).filter(q => !q.faceup && !q.rezzed), true, p),
  function* ({ g, p }, t) { if (t) return yield* expose(g, p, t) })
const deliver = ask({ card: 'express_delivery', choose: 'card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose a card for the Runner to take'), g.runner.deck.slice(0, 4), false, p),
  function* ({ g }, t) { if (t) g.move(t, 'hand'); g.shuffle(R) })
const assault = stackSearch('planned_assault', ask({ card: 'planned_assault', choose: 'run-event' },
  ({ g, p }: CardContext) => g.pick(R, msg('Search your stack for a {0}', msg('Run event')),
    g.runner.deck.filter(t => isRunEvent(t.card) && !g.subtype(t, 'priority') &&
      !def(t).playRestriction?.(g, t) && g.money(R, 'play', t) >= g.playCost(t, true)),
    true, p, { declineLabel: 'Shuffle only', emptyHint: msg('Run event') }),
  function* ({ g }, t) {
    if (t) g.move(t, 'other')
    g.shuffle(R)
    if (t) return yield* (g as Match).operation(t, undefined, false, true)
  }))
const logosPick = stackSearch('logos', ask({ card: 'logos', choose: 'stack-card' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose a card for the Runner to take'), g.runner.deck, false, p),
  function* ({ g }, t) { if (t) g.move(t, 'hand'); g.shuffle(R) }))
const logos = ask({ card: 'logos', choose: 'search' },
  ({ g, p }: CardContext) => g.yes(R, msg('Choose a card for the Runner to take'), p),
  function* (data, yes) { if (yes) return yield* logosPick(data) })
const needHQ = (g: Game) => !g.flags['success:hq'] ? msg('Requires a successful run on HQ this turn.') : undefined
const targets = (g: Game) => g.servers.filter(s => !central(s.id)).flatMap(s => s.root.filter(t => t.rezzed &&
  ['bioroid', 'clone', 'executive', 'sysop'].some(type => g.subtype(t, type))))
const pistol = ask({ card: 'unregistered_s_w_35', choose: 'target' },
  ({ g, p }: CardContext) => g.pick(R, msg('Choose rezzed cards to trash'), targets(g), false, p, { purpose: 'trash' }),
  function* ({ g }, t) { if (t) return yield* g.trashMany([t], R) })
const gun = abilityDisplay(msg('Choose rezzed cards to trash'), 2)
type Target = CardContext & { t: Piece }
const bugCost = (p: Piece) => p.id === 'reboot_bug' ? 1 : 2
const bugReveal = cardRule('bug', function* ({ g, p, t }: Target) {
  if (t.zone === 'hand') g.revealCards(C, [t], { by: p })
}, child => child.paying)
const bug = ask({ card: 'bug', choose: 'reveal-draw' },
  ({ g, p }: Target) => g.yes(R, { prompt: cardName(p), yesTerms: { effect: msg('Reveal'), cost: msg('{0}₡', bugCost(p)) } }, p),
  function* (data, yes) { if (yes) return yield* bugReveal.resolve(data, pay(data.g, data.p, bugCost(data.p))) })
const unbroken = (g: Game) => g.run?.subs.filter(s => !s.fired && !s.broken).length ?? 0
// CR 9.8.6b. The exception is a target, even if it was already broken.
// Preserve its identity through the trash payment. Older positions selected
// the subroutines to break after paying and recorded no exception.
const grapple = cardRule('grappling_hook', ({ g, p, keep }: CardContext & { keep?: EncounterSub }) => {
  if (!keep) return g.breakSubs(p, Math.max(0, unbroken(g) - 1))
  const rest = g.run!.subs.filter(s => s !== keep && !s.broken && !s.fired)
  return g.breakSubs(p, rest.length, rest)
}, child => child.trash)
const hookTerms = { effect: msg('Break all but 1 subroutine'), cost: msg('Trash this card') }
const legacyHook = (g: Game) => (g.cardPoolVersion ?? 4) < 6
const originalHook = paid(hookTerms, (g, p) => grapple.resolve({ g, p }, g.trashAsCost(p)))
function exceptions(g: Game, p: Piece) {
  const { ice, subs } = g.run!
  const live = subs.filter(s => !s.broken && !s.fired)
  const printed = live.filter(s => s.native).length
  const max = g.breakLimit(ice!, p), maxPrinted = g.printedLeft(ice!, p)
  return subs.filter(s => {
    const skip = !s.broken && !s.fired
    const count = live.length - Number(skip)
    return count > 0 && count <= max && printed - Number(skip && !!s.native) <= maxPrinted
  })
}
const hook = activated({ terms: hookTerms, need: (g, p, _s, phase) => {
  const blocked = msg('Cannot break with this ability')
  if (legacyHook(g)) return needEncounter(g) ??
    (unbroken(g) > 1 && g.breakLimit(g.run!.ice!, p) >= unbroken(g) - 1 ? undefined : blocked)
  return breakTargetReason(g, p, { type: 'all' }, phase) ?? (exceptions(g, p).length ? undefined : blocked)
} }, (g, p, side, phase) => {
  if (legacyHook(g)) return originalHook(g, p, side, phase)
  const r = g.run!
  const descriptions = displayedSubs(g, r.ice!, replacementSub(g), describeSub)
  return exceptions(g, p).map(keep => {
    const i = r.subs.indexOf(keep)
    const detail = keep.broken ? msg('Broken') : descriptions[i].labelMessage
    return {
      kind: 'ability', exceptSub: i, [choiceValue]: 'keep/' + r.ice!.uid + '/' + i,
      ...termsOffer({ cost: hookTerms.cost, effect: msg('Break all except #{0}', i + 1), detail }),
      exec: () => grapple.resolve({ g, p, keep }, g.trashAsCost(p)),
    }
  })
})
type Wager = CardContext & { amount: number }
const odds = cardRule('push_your_luck', function* ({ g, p, amount, won }: Wager & { won: boolean }) {
  if (won) g.gain(R, amount * 2, p)
}, child => child.paying)
const guess = ask({ card: 'push_your_luck', choose: 'guess' },
  ({ g, p }: Wager) => g.choose(C, cardName(p), [
    { ...labeled(msg('Even')), value: 'even' }, { ...labeled(msg('Odd')), value: 'odd' },
  ], p),
  function* ({ g, p, amount }, i) {
    g.disclose()
    g.log(L.source(p, i ? msg('Odd') : msg('Even'), msg('{0}₡', amount)))
    return yield* odds.resolve({ g, p, amount, won: amount % 2 !== i }, pay(g, p, amount))
  })
const luck = ask({ card: 'push_your_luck', choose: 'secret-wager' },
  ({ g, p }: CardContext) => g.choose(R, cardName(p), Array.from({ length: money(g, p) + 1 },
    (_, value) => ({
      value, ...labeled(msg('{0}₡', value)),
      amountOffer: { value, deliberate: true, heading: msg('Secret bid'),
        preview: joinMessages([msg('Pay {0}₡', value), value % 2 ? msg('Odd') : msg('Even')]) },
    })).filter(o => o.value !== 2 || !g.mod('noSecretTwo')), p),
  function* ({ g, p }, amount) { return yield* guess({ g, p, amount: amount >= 2 && g.mod('noSecretTwo') ? amount + 1 : amount }) })
const test = ask({ card: 'security_testing', choose: 'server' },
  ({ g, p }: CardContext) => g.choose(R, msg('Choose a server'), [
    { value: 'skip', mode: 'skip', ...labeled(msg('Decline')) },
    ...g.servers.map(s => ({ value: s.id, mode: s.id, ...labeled(serverName(s.label)) })),
  ], p),
  function* ({ g, p }, i) {
    if (!i) return
    const server = g.servers[i - 1]
    p.marks['test:' + server.id] = g.serial
    g.log(L.source(p, serverName(server.label)))
  })
const massPick = ask({ card: 'mass_install', choose: 'program' },
  ({ g, p }: CardContext & { n: number }) => g.pick(R, msg('Install a program from your grip'),
    gripForInstall(g).filter(t => t.card.type === 'program' && g.canInstall(t)), true, p, { installDiscount: 0 }),
  function* ({ g, p, n }, t): Flow { if (t) return yield* mass.resolve({ g, p, n: n - 1 }, g.install(t)) })
const mass = cardRule('mass_install', function* (data: CardContext & { n: number }): Flow {
  if (data.n) return yield* massPick(data)
}, child => child.install)
const predict = cardRule('oracle_may', function* ({ g, p }: CardContext) { g.gain(R, 2, p) }, child => child.draw)
const legacyPredictions = [msg('Event'), msg('Program'), msg('Resource'), msg('Hardware')]
const oracle = ask({ card: 'oracle_may', choose: 'type' },
  ({ g, p }: CardContext) => (g.cardPoolVersion ?? 4) < 6
    ? g.choose(R, cardName(p), legacyPredictions.map(m => ({ value: m.key, ...labeled(m) })), p)
    : g.choose(R, chooseCardType, cardTypeOptions, p),
  function* ({ g, p }, i): Flow {
    const prediction = (g.cardPoolVersion ?? 4) < 6 ? legacyPredictions[i] : Object.values(cardTypeLabels)[i]
    g.log(L.source(p, prediction))
    const t = g.runner.deck[0]
    if (!t) return
    g.revealCards(R, [t], { by: p })
    if (t.card.type === prediction.key.toLowerCase()) return yield* predict.resolve({ g, p }, g.draw(R, 1))
    return yield* g.trash(t)
  })

export const honorRunner: Record<string, Definition> = {
  iain_stirling_retired_spook: { when: { turnStart: g => g.active === R && g.corp.points > g.runner.points },
    on: { turnStart: gain(2) } },
  ken_express_tenma_disappeared_clone: { when: { played: (g, _p, t) => firstRunEvent(t?.card, g.flags.playedRunEvent) },
    on: { played: gain(1) } },
  silhouette_stealth_operative: { when: { success: firstHQ }, on: { success: (g, p) => silhouette({ g, p }) } },
  calling_in_favors: {
    runnerPayoff: { credits: true },
    play: function* (g, p) {
      g.gain(R, g.rig.filter(t => t.faceup && t.card.type === 'resource' && g.subtype(t, 'connection')).length, p)
    },
  },
  early_bird: { ai: { firstAction: true }, playRestriction: needFirstAction, play: runOn('early_bird', undefined, { refund: 1 }) },
  express_delivery: { play: function* (g, p) { g.lookAtTop(R, g.runner.deck.slice(0, 4)); return yield* deliver({ g, p }) } },
  feint: { play: runAt('hq'),
    when: { encounter: (g, p) => source(g, p) && g.run!.flags.encounters <= 2,
      success: (g, p) => source(g, p) && g.run!.server === 'hq' },
    on: { encounter: function* (g, p) { bypass(g, p) }, success: function* (g) { g.run!.flags.noBreach = 1 } } },
  legwork: { play: runAt('hq'), ...access('hq', 2, true) },
  planned_assault: { play: (g, p) => assault({ g, p }) },
  logos: { mod: { mu: () => 1, handSize: () => 1 }, on: { score: (g, p) => logos({ g, p }) } },
  public_terminal: { recurring: 1, creditFor: (_g, _p, purpose, t) => purpose === 'play' && isRunEvent(t?.card) },
  unregistered_s_w_35: { abilities: activated({ ...gun.action, need: g =>
    needHQ(g) ?? (targets(g).length ? undefined : msg('No eligible installed card')) }, (g, p) => [{
    kind: 'ability', ...gun.offer(g, p), exec: function* () { g.spendClicks(R, 2, p); return yield* pistol({ g, p }) },
  }]) },
  window: {
    runnerPayoff: { draw: true },
    abilities: click(msg('Draw from the bottom of the stack'), undefined, function* (g) {
      if (g.runner.deck.length && !g.flags.noRunnerDraw) g.runner.deck.unshift(g.runner.deck.pop()!)
      return yield* g.draw(R, 1)
    }),
  },
  bug: { playRestriction: needHQ, when: { cardDrawn: (g, p, t) => t?.owner === C && money(g, p) >= bugCost(p) },
    on: { cardDrawn: function* (g, p, t) { if (money(g, p) >= bugCost(p) && t?.zone === 'hand') return yield* bug({ g, p, t }) } } },
  grappling_hook: { abilities: hook },
  push_your_luck: { play: (g, p) => luck({ g, p }) },
  security_testing: {
    runnerPayoff: { credits: true },
    choice: (g, p) => {
      const server = g.servers.find(s => p.marks['test:' + s.id] === g.serial)
      return server && { server: server.id, effect: msg('Gain {0}₡', 2) }
    },
    when: { turnStart: ownerTurn, replaceBreach: (g, p) => p.marks['test:' + g.run!.server] === g.serial &&
      g.flags['success:' + g.run!.server] === 1 },
    on: { turnStart: (g, p) => test({ g, p }), replaceBreach: function* (g, p) {
      if (g.run!.flags.noBreach) return
      replaceBreach(g, p)
      g.gain(R, 2, p)
    } },
  },
  theophilius_bagbiter: { install: function* (g, p) { g.gain(R, -g.runner.credits, p) },
    mod: { handSize: g => g.runner.credits - 5 } },
  tri_maf_contact: { abilities: click(gainCredits(2), undefined, gain(2), needUnused),
    when: { selfTrash: (_g, p) => !!p.marks.fromInstalled }, trash: (g, p) => g.damage(3, 'meat', p) },
  mass_install: { play: (g, p) => massPick({ g, p, n: 3 }) },
  q_coherence_chip: { mod: { mu: () => 1 }, when: { trash: (_g, _p, t) => !!t?.marks.fromInstalled && t.card.type === 'program' },
    on: { trash: function* (g, p) { if (p.zone === 'installed') return yield* g.trash(p) } } },
  oracle_may: {
    runnerPayoff: { draw: true, credits: true },
    abilities: click(msg('Choose a card type'), undefined, (g, p) => oracle({ g, p }), needUnused),
  },
  donut_taganes: { mod: { playCost: (_g, _p, t) => +(t?.card.type === 'event' || t?.card.type === 'operation') } },
}

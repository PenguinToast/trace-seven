import { isTagged, tagCount } from '../../requirements.ts'
import { breakTargetReason, customBreakFee, needStrength } from '../../breakRequirements.ts'
import { activated } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import { duringRun, includesBreakFees, type Piece, type CardContext, type Definition, type Effect, type Flow, type Game } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { risk } from '../../encounterData.ts'
import * as L from '../../logMessages.ts'
import { cardName, labeled, msg } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { redirectRun } from '../../run.ts'
import { addCounters } from '../shared/counters.ts'
import { amounts, psi } from '../shared/events.ts'
import { adv, advanceable, arrow, breaker, canPayIceDamage, core, eligible, encounterOnAccess, end, gain, gainThen, net, payEnd, payOr, purge, tag, trashProgram, when } from '../shared/ice.ts'
import { combinedBreaker, hawk, mixedPump, bottomProgram } from '../shared/conditionalBreakers.ts'
import { trashOwn } from './iceLunar.ts'
import { traced } from './traced.ts'

const entered: Definition = {
  revealFromRD: true, when: { access: (_g, p) => p.zone !== 'discard' },
  access: encounterOnAccess
}
const payTrash = ask({ mechanic: 'ice', choose: 'pay-or-trash-own' },
  ({ g, p, n }: CardContext & { n: number }) => g.choose('runner', cardName(p), [
    { value: 'pay', ...labeled(msg('Pay {0}₡', n)), creditCost: n },
    { value: 'trash', ...labeled(msg('Trash an installed Runner card')), subEffect: { trash: true } },
  ], p, 'mode'),
  function*({ g, p, n }, trash): Flow {
    if (trash) return yield* trashOwn(g, p)
    return yield* g.fund('runner', n)
  })
function bioroid(n: number, ...after: Effect[]): Definition {
  const sub = arrow(risk({ credit: true, trash: true }, function*(g, p) {
    if (g.money('runner') < n) return yield* trashOwn(g, p)
    if (!g.installed('runner').length) return yield* g.fund('runner', n)
    return yield* payTrash({ g, p, n })
  }), child => child.paying || child.trash || child.choice === 'pay-or-trash-own' || child.choice === 'runner-trashes-installed-card')
  return { iceBreakCost: -n, iceBreakCount: n, subs: [sub, sub, ...after] }
}
const coreOrEnd = ask({ mechanic: 'ice', choose: 'core-or-end' },
  ({ g, p, corp }: CardContext & { corp: boolean }) => g.choose(corp ? 'corp' : 'runner', cardName(p), [
    { value: 'damage', ...labeled(msg('Do 1 core damage')), subEffect: { damage: 1, core: true } },
    { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } }
  ], p, 'mode'), function*({ g, p, corp }, stop): Flow { if (stop) g.endRun(); else yield* g.damage(1, 'core', p, !corp) })
const damageOrEnd = (corp: boolean) => arrow(risk({ damage: 1, end: 'conditional' }, function*(g, p) {
  if (!corp && (!g.runner.hand.length || !canPayIceDamage(g, 1, 'core'))) return g.endRun()
  yield* coreOrEnd({ g, p, corp })
}), child => child.choice === 'core-or-end' || child.damage)
const trashEnd = ask({ card: 'fairchild', choose: 'trash-to-continue' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash an installed Runner card'), g.installed('runner'), true, p,
    { purpose: 'trash', declineLabel: 'End the run' }),
  function*({ g }, q): Flow { if (q) yield* g.trashAsCost(q); else g.endRun() })
const sherlock = ask({ card: 'sherlock_2_0', choose: 'bottom-program' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Move to bottom'), eligible(g, 'program'), false, p),
  function*({ g }, q): Flow { if (q) yield* bottomProgram(g, q) })
const returnTrace = { base: 4, consequenceMessage: msg('Move to bottom'), success: arrow((g, p) => sherlock({ g, p }), child => child.choice === 'bottom-program' || child.mechanic === 'bottom-stack') }
const dna = cardRule('dna_tracker', function*({ g }: CardContext): Flow { g.gain('runner', -Math.min(2, g.runner.credits)) }, child => child.damage)
const hit = arrow(risk({ damage: 1, creditLoss: 2 }, (g, p) => dna.resolve({ g, p }, g.damage(1, 'net', p))), child => !!child.card)
const advanced = (g: Game, p: Piece) => adv(p, g) >= 3
const mausolus = cardRule('mausolus', function*({ g }: CardContext): Flow { g.endRun() }, child => child.tag)
const aiInstalled = (g: Game) => eligible(g, 'program').some(q => g.subtype(q, 'ai'))
const tagged = when(g => isTagged(g), end)
const bulwark = ask({ card: 'bulwark', choose: 'trash-program' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Trash a program'), eligible(g, 'program'), false, p, { purpose: 'trash' }),
  function*({ g }, q): Flow { if (q) yield* g.trashMany([q], 'runner') })
const heraldPlace = cardRule('herald', function*({ g, p, q, n }: CardContext & { q: Piece; n: number }): Flow { g.placeAdvancement(q, n, p) }, (child, { n }) => child.pays('corp', undefined, n))
const heraldPrompt = msg('Place {0} advancement counters', '0–2')
const heraldAmount = ask({ card: 'herald', choose: 'advancement-amount' },
  ({ g, q }: CardContext & { q: Piece }) => g.choose('corp', heraldPrompt, amounts(Math.min(g.money('corp'), 2), '₡'), q),
  function*(data, n): Flow { if (n) yield* heraldPlace.resolve({ ...data, n }, data.g.fund('corp', n)) })
const herald = ask({ card: 'herald', choose: 'advance-card' },
  ({ g, p }: CardContext) => g.pick('corp', heraldPrompt, g.installed('corp').filter(advanceable), true, p, { purpose: 'advance' }),
  function*(data, q): Flow { if (q) yield* heraldAmount({ ...data, q }) })
const virus = ask({ card: 'macrophage', choose: 'virus' },
  ({ g, p, remove }: CardContext & { remove: boolean }) => g.pick('corp', remove ? msg('Remove a card in the heap from the game') : msg('Trash a program'),
    (remove ? g.runner.discard : g.installed('runner')).filter(q => g.subtype(q, 'virus')), false, p),
  function*({ g, remove }, q): Flow { if (q) { if (remove) g.removeFromGame(q); else yield* g.trash(q) } })
const jackPrice = ask({ card: 'mind_game', choose: 'stack-cost' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Move to bottom'), g.installed('runner'), false, p),
  function*({ g }, q): Flow { if (q) yield* bottomProgram(g, q); else g.run!.flags.stopJack = 1 })
const jack = ask({ card: 'mind_game', choose: 'jack-out' },
  ({ g, p }: CardContext) => g.yes('runner', msg('Jack out'), p, 'jackOut'),
  function*({ g }, leave): Flow { if (leave) yield* g.jackOut() })
const chooseSite = ask({ card: 'mind_game', choose: 'server' },
  ({ g, p }: CardContext) => g.choose('corp', msg('Choose a server'), g.servers.filter(s => s.id !== g.run!.server).map(s => ({ value: s.id, ...labeled(L.server(s)) })), p),
  function*({ g, p }, i): Flow {
    redirectRun(g, g.servers.filter(s => s.id !== g.run!.server)[i].id, 'outside')
    ; (g.run!.persistent ??= []).push(p.snapshot({ marks: { stackCost: 1 } }))
    const r = g.run!
    r.flags.stackJack = (r.flags.stackJack || 0) + 1
    if (!r.flags.noJackOut && !r.flags.jackUntilEncounter && g.installed('runner').length >= r.flags.stackJack) yield* jack({ g, p })
  })

export const iceFlashpoint: Record<string, Definition> = {
  fairchild_1_0: bioroid(1), fairchild_2_0: bioroid(2, core()), fairchild_3_0: bioroid(3, damageOrEnd(true)),
  fairchild: { subs: [payEnd('fairchild', 1, 4), payEnd('fairchild', 2, 4), risk({ end: 'unless', trash: true }, (g, p) => trashEnd({ g, p })), damageOrEnd(false)] },
  chrysalis: { ...entered, subs: [net(2)] }, sapper: { ...entered, subs: [trashProgram] }, herald: { ...entered, subs: [gain(2), (g, p) => herald({ g, p })] },
  sherlock_2_0: { iceBreakCost: -2, iceBreakCount: 2, ...traced('sherlock_2_0', returnTrace, returnTrace, tag()) },
  aiki: {
    psi: { match: msg('Run continues'), differ: msg('Draw {0} cards', 2), resolve: function*({ g }, different) { if (different) yield* g.draw('runner', 2) } },
    subs: [arrow(psi('aiki'), child => child.mechanic === 'psi' || child.choice === 'bid' || child.draw), net(1), net(1)]
  },
  dna_tracker: { subs: [hit, hit, hit] },
  data_ward: { encounter: payOr('data_ward', 1, 3, 'tag'), subs: [tagged, tagged, tagged, tagged] },
  bulwark: { rez: g => g.badPublicity(1), encounter: when(aiInstalled, gain(2)), subs: [risk({ trash: true }, (g, p) => bulwark({ g, p })), gainThen(2, end), gainThen(2, end)] },
  ip_block: { encounter: when(aiInstalled, tag()), ...traced('ip_block', { base: 3, success: tag(), consequenceMessage: msg('Give the Runner 1 tag.') }, tagged) },
  thoth: {
    encounter: tag(), ...traced('thoth', { base: 4, success: (g, p) => g.damage(tagCount(g), 'net', p), consequenceMessage: msg('Deal {0} net damage', 'X') },
      { base: 4, success: function*(g) { g.gain('runner', -Math.min(g.runner.credits, tagCount(g))) }, consequenceMessage: L.text('Runner loses {credits}', { credits: msg('{0}₡', 'X') }) })
  },
  mausolus: {
    advanceable: true, subs: [function*(g, p) { g.gain('corp', advanced(g, p) ? 3 : 1) },
    risk({ damage: 1 }, (g, p) => g.damage(advanced(g, p) ? 3 : 1, 'net', p)), arrow(risk({ tag: true, end: 'conditional' }, function*(g, p) {
      if (advanced(g, p)) return yield* mausolus.resolve({ g, p }, g.tag(1, false, p))
      yield* g.tag(1, false, p)
    }), child => !!child.card || child.tag)]
  },
  chiyashi: {
    subs: [net(2), net(2), end], when: { break: (g, p) => g.run?.ice === p }, on: {
      break: function*(g) {
        const r = g.run!, count = r.subs.filter(s => s.broken).length, n = count - (r.boosts.chiyashi || 0)
        r.boosts.chiyashi = count
        if (aiInstalled(g)) yield* g.trashMany(g.runner.deck.slice(0, 2 * n), 'corp')
      }
    }
  },
  macrophage: traced('macrophage', { base: 4, consequenceMessage: msg('Purge virus counters'), success: purge },
    { base: 3, consequenceMessage: msg('Trash a program'), success: (g, p) => virus({ g, p, remove: false }) },
    { base: 2, consequenceMessage: msg('Remove a card in the heap from the game'), success: (g, p) => virus({ g, p, remove: true }) },
    { base: 1, consequenceMessage: msg('End the run'), success: end }),
  tribunal: { subs: [trashOwn, trashOwn, trashOwn] },
  mind_game: {
    psi: { match: msg('Run continues'), differ: msg('Choose a server'), resolve: function*({ g, p }, different) { if (different && duringRun(g)) yield* chooseSite({ g, p }) } },
    persistent: { on: ['jackOut'] }, when: { jackOut: (_g, p) => !!p.marks.stackCost }, on: { jackOut: (g, p) => jackPrice({ g, p }) },
    subs: [arrow(psi('mind_game'), child => child.mechanic === 'psi' || child.mechanic === 'run-interrupt' || child.choice === 'bid' || child.choice === 'server' || child.choice === 'jack-out')],
  },
}
const charged = (type: string, price: number): Definition => ({
  ...breaker(type, price, 1, 0, 0), strength: (_g, p) => p.counters.power || 0, when: { fullBreak: (_g, p, t) => p === t },
  on: { fullBreak: function*(g, p) { addCounters(g, p, 'power') } },
})
// CR 9.11.4a. The stealth restriction covers the entire activation.
const daiCost = (g: Game, p: Piece) => 2 + customBreakFee(g, p)
const daiPaid = cardRule('dai_v', function*({ g, p }: CardContext): Flow { yield* g.breakSubs(p, 999, true) },
  (child, { g, p }) => child.pays('runner', p, daiCost(g, p), 'stealth'))
const dai = (price: number) => termsOffer({ effect: msg('Break all subroutines'), cost: L.credits(price, true) })
export const breakersFlashpoint: Record<string, Definition> = {
  nfr: charged('barrier', 1), sunya: charged('sentry', 2),
  golden: hawk('sentry', 2, 2, 2, 4), saker: hawk('barrier', 1, 1, 2, 2), peregrine: hawk('code gate', 1, 1, 3, 3),
  houdini: mixedPump('code gate', 2), blackstone: mixedPump('barrier', 3), fawkes: mixedPump('sentry', 0),
  paperclip: combinedBreaker('barrier', 0), mkultra: combinedBreaker('sentry', 3), black_orchestra: combinedBreaker('code gate', 3),
  dai_v: {
    ...breaker('all', 0, 0, 1, 1), stealthCost: true, abilities: activated({
      publicTerms: (g, p) => dai(daiCost(g, p)).terms, kind: 'break', need: (g, p, _s, phase) =>
        breakTargetReason(g, p, { type: 'all' }, phase),
      breakCost: (g, p) => needStrength(g, p) ?? needPayment(g, 'runner', daiCost(g, p), 'stealth', p),
    },
      (g, p) => {
        const price = daiCost(g, p)
        return [{ kind: 'ability', ...dai(price), breakCount: 999, creditCost: price, [includesBreakFees]: price > 2,
          exec: () => daiPaid.resolve({ g, p }, g.fund('runner', price, { purpose: 'stealth', target: p })) }]
      })
  },
}

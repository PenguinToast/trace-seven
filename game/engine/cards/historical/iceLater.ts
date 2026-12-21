import { activated, needCounter } from '../../activated.ts'
import { termsOffer } from '../../actionTerms.ts'
import { choosePrints, duringRun, type CardContext, type Definition, type Effect, type Flow, type Game, type Piece } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { risk } from '../../encounterData.ts'
import { namedSub } from '../../encounterSubs.ts'
import { affordableSite, canHostOnIce, waiveInstallCost } from '../../installPlan.ts'
import * as L from '../../logMessages.ts'
import { cardName, joinMessages, labeled, msg, type Message } from '../../messages.ts'
import { needPayment } from '../../requirements.ts'
import { trashSelf } from '../shared/abilityRules.ts'
import { addCounters } from '../shared/counters.ts'
import { placeOnDeck } from '../shared/deck.ts'
import { derez } from '../shared/extras.ts'
import { click } from '../shared/gateway.ts'
import { adv, arrow, breaker, canPayIceDamage, core, customBreak, defenses, eligible, end, eSub, loss, net, payEnd, payOr, spendOr, stealthPump, trashProgram, when } from '../shared/ice.ts'
import { traced, type PrintedTrace } from './traced.ts'

const bioroid = { iceBreakCost: -1 }
const version2 = { iceBreakCost: -2, iceBreakCount: 2 }
const badPub: Effect = function* (g) { yield* g.badPublicity(1) }
function damageAndEnd(id: 'heimdall_2_0' | 'shinobi', n: number, type: 'net' | 'core'): Effect {
  const finish = function* ({ g }: CardContext): Flow { g.endRun() }
  const stop = id === 'heimdall_2_0' ? cardRule('heimdall_2_0', finish, child => child.damage)
    : cardRule('shinobi', finish, child => child.damage)
  return arrow(risk({ damage: n, core: type === 'core' ? true : undefined, end: 'run' }, function* (g, p) {
    return yield* stop.resolve({ g, p }, g.damage(n, type, p))
  }), child => !!child.card)
}
const ichi = cardRule('ichi_2_0', function* ({ g, p }: CardContext): Flow { yield* g.tag(1, false, p) }, child => child.damage)
const ichiHit = arrow(risk({ damage: 1, core: true, tag: true }, function* (g, p) {
  return yield* ichi.resolve({ g, p }, g.damage(1, 'core', p))
}), child => !!child.card || child.tag)
const power = (base: number): PrintedTrace => ({ base, consequenceMessage: msg('+1 power'),
  success: function* (g, p) { addCounters(g, p, 'power') },
})
function usePower(effect: Message, resolve: Effect) {
  const offer = termsOffer({ effect, cost: L.counter(1, 'power') })
  return activated({ terms: offer.terms, need: (_g, p) => needCounter(p, 'power') },
    (g, p) => [{ kind: 'ability', ...offer, exec: function* () {
      addCounters(g, p, 'power', -1)
      yield* resolve(g, p)
    } }])
}
const zed = when(g => !!g.run?.flags.clickBreak, core())
const singleAccess: Effect = function* (g) { if (duringRun(g)) g.run!.flags.singleAccess = 1 }
const minelayer = ask({ card: 'minelayer', choose: 'install-ice' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Install ice'),
    g.corp.hand.filter(q => q.card.type === 'ice' && affordableSite(g, q, p.server!, waiveInstallCost(g))),
    true, p, { server: p.server, installDiscount: waiveInstallCost(g) }),
  function* ({ g, p }, q): Flow { if (q) yield* g.install(q, p.server, waiveInstallCost(g)) })
const howler = cardRule('howler', function* ({ g, p, q, ending }: CardContext & { q: Piece; ending?: true }): Flow {
  if (ending) {
    if (q.rezzed && p.marks[q.uid]) yield* derez(g, q)
  } else if (q.zone === 'installed') {
    if (!q.rezzed && (g.run?.flags.emp === 0 || g.mod('noRezIce', q))) return
    if (duringRun(g)) (g.run!.deferred ??= []).push(p.snapshot({ marks: { howler: 1, [q.uid]: 1 } }))
    if (!q.rezzed) yield* g.rez(q, Infinity)
  }
}, (child, { ending }) => ending ? child.trash : child.install)
const howlerInstall = ask({ card: 'howler', choose: 'install-bioroid' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Install ice inward from {0} for free?', cardName(p)),
    [...g.corp.hand, ...g.corp.discard].filter(q => q.card.type === 'ice' && g.subtype(q, 'bioroid')),
    true, p, { server: p.server, inwardFrom: p.uid, installDiscount: Infinity }),
  function* ({ g, p }, q): Flow {
    const site = g.servers.find(s => s.ice.includes(p))
    if (q && site) return yield* howler.resolve({ g, p, q }, g.install(q, site.id, Infinity, site.ice.indexOf(p)))
  })
const himitsu = termsOffer({ effect: msg('Add to HQ'), cost: msg('{0}₡', 1) })
const himitsuPaid = cardRule('himitsu_bako', function* ({ g, p }: CardContext): Flow {
  yield* g.uninstall(p, 'hand')
}, (child, { p }) => child.pays('corp', p, 1, 'ability'))

const swarm = namedSub(['swarm', 'advancement'], { native: false,
  ...labeled(joinMessages([msg('Pay {0} credits', 3), msg('Trash a program')], ' / ')),
  effect: payOr('swarm', 1, 3, 'trashProgram') })
const ireress = namedSub(['ireress', 'bad-publicity'], {
  native: false, ...labeled(L.text('Runner loses {credits}', { credits: L.credits(1) })), effect: loss(1),
})
const hive = namedSub(['hive', 'printed'], { ...labeled(msg('End the run.')), effect: end })
const aiTarget = ask({ card: 'swordsman', choose: 'trash-ai' },
  ({ g, p }: CardContext) => g.pick('corp', msg('Trash a program'), eligible(g, 'program').filter(q => g.subtype(q, 'ai')), false, p, { purpose: 'trash' }),
  function* ({ g }, q): Flow { if (q) yield* g.trash(q) })
const snoop = ask({ card: 'snoop', choose: 'grip-card' },
  ({ g, p }: CardContext) => choosePrints('corp', msg('Trash'), g.runner.hand, p),
  function* ({ g }, index): Flow { yield* g.trashMany([g.runner.hand[index]], 'corp') })
const tsurugi = ask({ card: 'tsurugi', choose: 'pay-or-end' },
  ({ g, p }: CardContext) => g.choose('corp', cardName(p), [
    { value: 'pay', ...labeled(msg('Pay {0}₡', 1)), creditCost: 1 },
    { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
  ], p, 'mode'),
  function* ({ g }, stop): Flow { if (stop) g.endRun(); else yield* g.fund('corp', 1) })
const top = ask({ card: 'yagura', choose: 'top-or-bottom' },
  ({ g }: CardContext) => g.yes('corp', { prompt: cardName(g.corp.deck[0]),
    yes: msg('Move to bottom'), no: msg('Keep on top') }, g.corp.deck[0]),
  function* ({ g }, move): Flow { if (move) placeOnDeck(g, g.corp.deck[0], 'bottom') })
const wotanProgram = ask({ card: 'wotan', choose: 'trash-to-continue' },
  ({ g, p }: CardContext) => g.pick('runner', joinMessages([msg('Trash a program'), msg('End the run')], ' / '),
    eligible(g, 'program'), true, p, { purpose: 'trash', declineLabel: 'End the run' }),
  function* ({ g }, q): Flow { if (!q) g.endRun(); else yield* g.trashAsCost(q) })
const wotanCore = ask({ card: 'wotan', choose: 'core-to-continue' },
  ({ g, p }: CardContext) => g.choose('runner', cardName(p), [
    { value: 'core', ...labeled(msg('Take 1 core damage')), subEffect: { damage: 1, core: true } },
    { value: 'end', ...labeled(msg('End the run')), subEffect: { end: 'run' } },
  ], p, 'mode'),
  function* ({ g, p }, stop): Flow { if (stop) g.endRun(); else yield* g.damage(1, 'core', p, true) })
const shinobiTrace = (n: number): PrintedTrace => ({
  base: n, consequenceMessage: n === 3 ? joinMessages([msg('Deal {0} net damage', n), msg('End the run')]) : msg('Deal {0} net damage', n),
  success: n === 3 ? damageAndEnd('shinobi', n, 'net') : net(n),
})

export const iceLater: Record<string, Definition> = {
  heimdall_2_0: { ...version2, subs: [core(), damageAndEnd('heimdall_2_0', 1, 'core'), end] },
  howler: {
    subs: [arrow(risk({ installFrom: 'hqArchives', iceOnly: 'inwardBioroid' },
      function* (g, p) { if (p.server) yield* howlerInstall({ g, p }) }), child => !!child.card || child.choice === 'install-bioroid' || child.rez)],
    when: { runEnd: (_g, p) => !!p.marks.howler },
    on: { runEnd: function* (g, p) {
      const all = defenses(g)
      const source = all.find(t => t.uid === p.uid), q = all.find(t => p.marks[t.uid])
      if (source && q) return yield* howler.resolve({ g, p, q, ending: true }, g.trash(source))
      if (source) return yield* g.trash(source)
      if (q?.rezzed) yield* derez(g, q)
    } },
  },
  ichi_2_0: { ...version2, ...traced('ichi_2_0', trashProgram, trashProgram, {
    base: 3, consequenceMessage: joinMessages([msg('Do 1 core damage'), msg('Give the Runner 1 tag.')]), success: ichiHit,
  }) },
  minelayer: { subs: [risk({ installFrom: 'hq', iceOnly: 'outer' }, function* (g, p) { if (p.server) return yield* minelayer({ g, p }) })] },
  viktor_2_0: { ...version2, ...traced('viktor_2_0', power(2), end), abilities: usePower(msg('Do 1 core damage'), core()) },
  zed_1_0: { ...bioroid, remembersClickBreak: true, subs: [zed, zed] },
  himitsu_bako: {
    abilities: activated({ terms: himitsu.terms, need: (g,p) => needPayment(g, 'corp', 1, 'ability', p) },
      (g, p) => [{ kind: 'ability', ...himitsu, creditCost: 1, exec: () => himitsuPaid.resolve({ g, p }, g.fund('corp', 1, { purpose: 'ability', target: p })) }]),
    subs: [end],
  },
  swarm: { advanceable: true, rez: badPub, previewSubs: [swarm.effect], printedSubs: () => [], subs: (g, p) => Array.from({ length: adv(p, g) }, () => swarm) },
  wotan: { subs: [spendOr('wotan','end',2), payEnd('wotan',2,3),
    risk({ end: 'unless', trash: true }, (g, p) => wotanProgram({ g, p })),
    risk({ end: 'unless', damage: 1, core: true }, function* (g, p) {
      if (!g.runner.hand.length || !canPayIceDamage(g, 1, 'core')) return g.endRun()
      yield* wotanCore({ g, p })
    }),
  ] },
  swordsman: { noAIBreak: true, subs: [risk({ trash: true }, (g, p) => aiTarget({ g, p })), net(1)] },
  hudson_1_0: { ...bioroid, subs: [singleAccess, singleAccess] },
  snoop: {
    encounter: function* (g) { g.revealCards('runner', g.runner.hand) },
    abilities: usePower(msg('Reveal the grip and trash {0} card?', 1), function* (g, p) {
      g.revealCards('runner', g.runner.hand)
      if (g.runner.hand.length) yield* snoop({ g, p })
    }),
    ...traced('snoop', power(3)),
  },
  ireress: { previewSubs: [ireress.effect], printedSubs: () => [], subs: g => Array.from({ length: (g.corp.badPub + g.mod('extraBadPub')) }, () => ireress) },
  tsurugi: { subs: [risk({ end: 'conditional' }, function* (g, p) {
    if (!g.money('corp')) g.endRun()
    else yield* tsurugi({ g, p })
  }), net(1), net(1), net(1)] },
  rsvp: { subs: [risk({ noSpend: true }, function* (g) { if (duringRun(g)) g.run!.flags.noSpend = 1 })] },
  yagura: { subs: [function* (g, p) { if (g.corp.deck.length) yield* top({ g, p }) }, net(1)] },
  wraparound: { strength: g => eligible(g, 'program').some(q => g.subtype(q, 'fracter')) ? 0 : 7, subs: [end] },
  gyri_labyrinth: { subs: [function* (g) { g.flags.handSizePenalty = (g.flags.handSizePenalty || 0) + 2 }] },
  shinobi: { rez: badPub, ...traced('shinobi', ...[1,2,3].map(shinobiTrace)) },
  marker: {
    encounterGrantedSub: eSub,
    subs: [function* (g, p) {
      if (duringRun(g)) (g.run!.persistent ??= []).push(p.snapshot({ marks: { grantNext: 1 } }))
    }],
  },
  hive: { previewSubs: [end,end,end,end,end], printedSubs: () => Array(5).fill(hive),
    subs: g => Array(Math.max(0, Math.min(5, 5 - g.corp.points))).fill(hive) },
}

const chooseServer = ask({ card: 'cyber_cypher', choose: 'server' },
  ({ g, p }: CardContext) => g.choose('runner', msg('Choose a server'), g.servers.map(s => ({ value: s.id, mode: s.id, ...labeled(L.server(s)) })), p),
  function* ({ g, p }, i): Flow { p.marks['server:' + g.servers[i].id] = 1 })
const knightTargets = (g: Game, p: Piece) => defenses(g).filter(ice => {
  if (!canHostOnIce(ice,p) || g.hosted(ice).some(q => g.subtype(q, 'caissa'))) return false
  if (!p.host || p.host.server !== ice.server) return true
  const row = g.servers.find(s => s.id === ice.server)!.ice
  return Math.abs(row.indexOf(p.host) - row.indexOf(ice)) > 1
})
const knightHost = ask({ card: 'knight', choose: 'ice-host' },
  ({ g, p }: CardContext) => g.pick('runner', msg('Choose a new host'), knightTargets(g,p), false,p),
  function* ({ g, p }, ice): Flow { if (ice) g.rehost(ice,p) })
export const breakersLater: Record<string, Definition> = {
  dagger: { ...breaker('sentry',1,1,0,0), ...stealthPump('sentry',5) },
  cyber_cypher: {
    breaker: { ...breaker('code gate',1,1,1,1).breaker!, target: 'chosenServer' },
    install: (g,p) => chooseServer({ g,p }),
    choice: (g,p) => {
      const site = g.servers.find(s => p.marks['server:' + s.id])
      return site && { server: site.id, effect: msg('Only on the chosen server.') }
    },
  },
  knight: {
    breaker: { ...breaker('all',2,1,0,0).breaker!, target: 'host' },
    abilities: click({ effect: msg('Choose a new host') }, msg('Host'), (g,p) => knightHost({g,p}),
      (g,p) => knightTargets(g,p).length ? undefined : msg('No eligible ice')),
  },
  sharpshooter: {
    ...breaker('destroyer',0,0,1,2),
    abilities: customBreak('destroyer',999,() => undefined,trashSelf.cost,trashSelf.pay),
  },
}

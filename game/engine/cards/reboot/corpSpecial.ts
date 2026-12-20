import { cards } from '../../../catalog.ts'
import { choosePrints, type CardContext, type Definition, type Game } from '../../api.ts'
import { ask, cardRule } from '../../effects.ts'
import { cardName, msg } from '../../messages.ts'
import { ability, atStart, gain } from '../shared/assets.ts'
import { addCounters } from '../shared/counters.ts'
import { attacked, end, net } from '../shared/ice.ts'
import { shuffleIntoRD } from '../shared/selection.ts'
import { flip } from './flip.ts'

const genesis = 'reboot_project_genesis'
const versions = ['reboot_acheron', 'reboot_cocytus', 'reboot_phlegethon']
// All copies share one private declaration. Store it on the identity so
// shuffling, trashing or reinstalling a copy cannot lose the selection.
const version = (g: Game) => versions[g.corp.identity.marks.genesis ?? 0]
const copies = (g: Game) => g.corp.deck.filter(p => p.id === genesis)
const chooseVersion = ask({ card: genesis, choose: 'reverse' },
  ({ p }: CardContext) => choosePrints('corp', msg('Secretly choose the reverse side for all copies.'), versions.map(id => cards[id]), p),
  function* ({ g }, i) { g.corp.identity.marks.genesis = i })

// These effects install a different face of the same physical card. Its
// old installation and attached cards must leave play before installing.
function* installReverse({ g, p }: CardContext) {
  const id = p.id === genesis ? version(g) : injunction
  flip(g, p, id)
  return yield* g.installAndRez(p, Infinity)
}

const finishGenesis = cardRule(genesis, installReverse, child => child.uninstall)
const recycle = shuffleIntoRD('reboot_acheron', 'discard', () => ({ count: 2 }))
const patent = 'reboot_patent_acquisition'
const injunction = 'reboot_injunction'
const issueInjunction = cardRule(patent, installReverse, child => child.uninstall)
const returnToScore = cardRule(injunction, function* ({ g, p }: CardContext) {
  // Uninstall restores the front face. Adding it directly to the score
  // area is not a second score and must not issue another injunction.
  g.addToScore(p, 'corp')
}, child => child.uninstall)
const addToScore = msg('Add to score area')

export const rebootCorpSpecial: Record<string, Definition> = {
  reboot_project_genesis: {
    inactiveTriggers: { deck: ['openingStack'] },
    when: {
      openingStack: (g, p, t) => t === g.corp.identity && copies(g)[0] === p,
      turnStart: g => g.active === 'corp',
    },
    on: {
      openingStack: function* (g, p) {
        g.revealCards('corp', copies(g), { by: p })
        return yield* chooseVersion({ g, p })
      },
      turnStart: function* (g, p) {
        if (p.counters.power) addCounters(g, p, 'power', -1)
        if (p.counters.power) return
        // An install prohibition still applies even if all costs are waived.
        // Keep the front in play if its replacement cannot be installed.
        const back = p.snapshot()
        back.id = version(g)
        back.card = cards[back.id]
        if (g.canInstall(back, Infinity)) return yield* finishGenesis.resolve({ g, p }, g.uninstall(p, 'other'))
      },
    },
    choice: g => ({ secret: true, effect: msg('Install'), value: cardName(cards[version(g)]) }),
    rez: function* (g, p) { addCounters(g, p, 'power', 3) },
  },
  reboot_acheron: {
    ai: { startIncome: { credits: 1 } },
    front: genesis,
    ...atStart(gain(1)),
    rez: function* (g, p) { yield* recycle({ g, p }) },
  },
  reboot_cocytus: { front: genesis, subs: [net(2)] },
  reboot_phlegethon: { ai: { serverTax: { net: 2 } }, front: genesis, when: { runStart: attacked }, on: { runStart: net(2) } },
  reboot_patent_acquisition: {
    ai: { scoreInstallsIce: injunction },
    score: (g, p) => issueInjunction.resolve({ g, p }, g.uninstall(p, 'other')),
  },
  reboot_injunction: {
    ai: { scoreAsAgenda: 1 },
    front: patent,
    subs: [end, end],
    abilities: ability({ effect: addToScore }, addToScore, 1, (g, p) =>
      returnToScore.resolve({ g, p }, g.uninstall(p, 'other'))),
  },
  reboot_iris_capital_trading_tomorrow: {
    when: { openingStack: (_g, p, t) => p === t },
    on: { openingStack: g => g.startWithUpgrade('reboot_consolidation') },
  },
  reboot_consolidation: {
    ai: { outsideDeck: true, hostAssetDiscount: 1 },
    immuneToTrash: true,
    noAccess: true,
    noDerez: true,
    noUninstall: true,
    installLocalOnSelf: true,
    hosts: {
      side: 'corp', installed: true, limit: 2, face: 'either',
      accepts: card => card.type === 'asset' && !card.subtypes.some(t => t === 'ambush' || t === 'executive'),
    },
    mod: { rezCost: (_g, p, t) => t?.host === p ? -1 : 0 },
  },
}

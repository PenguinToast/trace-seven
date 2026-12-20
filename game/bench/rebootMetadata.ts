// Emit one record per playable design or reverse. Use the registered
// public data, including estimates derived from the live rule tables.
import { cards, cardLegality, rebootIds } from '../catalog.ts'
import { baseDesign } from '../reboot.ts'
import { chosenFormat } from '../ruleChoice.ts'
import { advanceable, breakerRates, cardHints, hosting, icePreview, registry, turnActions } from '../registry.ts'
import { classes } from '../ai/encounters.ts'
import { cashEvents, corpTraits, engineCards, runnerTraits } from '../ai/traits.ts'

const format = chosenFormat({ current: 'reboot' })
const costs = new Set(['conditionalPlay', 'extraPlayClicks', 'front', 'outsideDeck'])
const fronts = new Set(Object.values(cardHints).map(h => h?.front).filter(Boolean))

export function* rebootMetadata() {
  for (const c of Object.values(cards)) {
    const { id, title, side, type, points, advancement } = c
    const eligible = cardLegality(c, format) === 'legal'
    if (!eligible && !rebootIds.has(id)) continue
    const base = baseDesign(id), rule = registry[id]
    const kind = !eligible ? 'reverse' : id === base ? rebootIds.has(id) ? 'new' : 'shared' :
      c.text === cards[base].text ? 'stats' : 'rules'
    const hints = cardHints[id] ?? {}
    const sets = side === 'corp' ? corpTraits : { ...runnerTraits, engineCards, cashEvents }
    const traits = Object.entries(sets).filter(([, ids]) => ids.has(id)).map(([key]) => key)
    const ice = icePreview[id]
    const breaker = classes[id] ? { class: classes[id], ...breakerRates[id] } : undefined
    const setup = type === 'identity' && (rule.on?.openingStack || rule.on?.setup ||
      rule.mod?.handSize || rule.mod?.openingHand || rule.mod?.sharedGoal)
    const channels = []
    if (Object.keys(hints).some(k => !costs.has(k))) channels.push('effects')
    if (ice) channels.push('ice')
    if (breaker) channels.push('breaker')
    if (traits.length) channels.push('traits')
    if (setup) channels.push('setup')
    if (fronts.has(id)) channels.push('reverse')
    if (rule.mod?.mu || turnActions[id] || hosting.hosts[id] || advanceable.has(id)) channels.push('abilities')
    // Empty definitions only have printed stats or deckbuilding restrictions.
    // Every live rule needs a public input even on an unchanged historical print.
    if (!channels.length) {
      if (Object.keys(rule).length || kind === 'new' || kind === 'reverse')
        throw Error('Unreviewed Reboot ability: ' + id)
      channels.push('stats')
    }
    if (kind === 'stats') for (const key of Object.keys(cardHints[base] ?? {}))
      if (!(key in hints)) throw Error('Missing shared ' + key + ' on ' + id)
    if (kind === 'reverse' && !hints.front && !hints.outsideDeck) throw Error('Missing deck relationship: ' + id)
    if (type === 'ice' && !ice || c.subtypes.includes('icebreaker') && !breaker)
      throw Error('Missing encounter estimate: ' + id)
    yield { id, title, base, kind, type, side, channels, hints, traits, ice, breaker,
      price: c.cost, points, advancement }
  }
}

if (import.meta.main) for (const row of rebootMetadata()) console.log(JSON.stringify(row))

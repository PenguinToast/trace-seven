import { installStackSearches } from './engine/cards/shared/stackSearch.ts'
import { inferQuestion } from './engine/publicQuestion.ts'
import { installRules } from './engine/ruleIndex.ts'
import { systemPrintings } from './heist/physical.ts'
import { systemDefinition } from './heist/systemLimits.ts'
import { historicalHints } from './engine/publicHistoricalHints.ts'
import { encounterData } from './engine/encounterData.ts'
import { hostingData } from './engine/hostingData.ts'
import { ice, breakers } from './engine/cards/historical/ice.ts'
import { click } from './engine/cards/shared/ice.ts'
import { fixedStop } from './engine/cards/historical/traced.ts'
import { agendas } from './engine/cards/historical/agendas.ts'
import { corp } from './engine/cards/historical/corp.ts'
import { runner } from './engine/cards/historical/runner.ts'
import { cards, historicalIds } from './catalog.ts'
import { registry, type CardHints, type Definition, type TurnAction } from './engine/api.ts'
import { baseDesign } from './reboot.ts'
import { rebootCorp } from './engine/cards/reboot/corp.ts'
import { rebootRunner } from './engine/cards/reboot/runner.ts'
import { corpPatches } from './engine/cards/reboot/corpPatches.ts'
import { runnerPatches } from './engine/cards/reboot/runnerPatches.ts'
import { ashes } from './engine/cards/ashes/index.ts'
import { borealis } from './engine/cards/borealis/index.ts'
import { elevation } from './engine/cards/elevation/index.ts'
import { liberation } from './engine/cards/liberation/index.ts'
import { system_gateway } from './engine/cards/system_gateway/index.ts'
import { vantage_point } from './engine/cards/vantage_point/index.ts'

type Cycle = { sets: string[]; byType: Record<string, Record<string, Definition>> }
const cycles: Cycle[] = [ashes, system_gateway, borealis, liberation, elevation, vantage_point]
const claimed = new Set<string>()
for (const { sets, byType } of cycles) {
  for (const set of sets) {
    if (claimed.has(set)) throw Error('Duplicate card set: ' + set)
    claimed.add(set)
  }
  for (const [type, definitions] of Object.entries(byType)) {
    for (const [id, definition] of Object.entries(definitions)) {
      if (Object.hasOwn(registry, id)) throw Error('Duplicate card definition: ' + id)
      if (cards[id]?.type !== type || !sets.includes(cards[id].set))
        throw Error('Card is in the wrong cycle or type: ' + id)
      registry[id] = inferQuestion(definition)
    }
  }
}
for (const group of [ice, breakers, corp, runner, agendas]) {
  for (const [id, definition] of Object.entries(group)) {
    if (Object.hasOwn(registry, id) || !historicalIds.has(id) || !cards[id])
      throw Error('Invalid or unlisted historical definition: ' + id + '. Run data/historicalRules.mjs.')
    registry[id] = inferQuestion(definition)
  }
}
// The ordinary agenda, hardware and upgrade rules handle interactions.
// Their scenario text is evaluated by HeistRules and Effects.
for (const print of systemPrintings) registry[print.card.id] = systemDefinition(print)
for (const group of [rebootCorp, rebootRunner, corpPatches, runnerPatches]) {
  for (const [id, rule] of Object.entries(group)) {
    if (registry[id] || !cards[id]) throw Error('Invalid Reboot definition: ' + id)
    registry[id] = inferQuestion(rule)
  }
}
installStackSearches()
// A change of printed stats can keep the same callbacks. Give each
// printed arrow its own reference for interrupted encounters and replays.
const inherited = new Map<string, string>()
for (const id of Object.keys(cards)) {
  const base = baseDesign(id)
  if (base === id) continue
  if (!registry[id]) inherited.set(id, base)
  const rule = registry[id] ?? registry[base]
  if (!rule) throw Error('Missing base definition: ' + id)
  registry[id] = {
    ...rule,
    ...(Array.isArray(rule.subs) && { subs: [...rule.subs] }),
    ...(rule.replacementSub && { replacementSub: { ...rule.replacementSub } }),
  }
}
export const { rezBluffs, discardEvents } = installRules()
export { registry }
// A replacement can show or trash cards without letting the Runner steal
// from that pile. Keep the engine's position-dependent callbacks private.
type PublicHints = CardHints & Pick<Definition, 'approachCost' | 'front' | 'stealthCost' | 'firstRunEventRefund' | 'extraPlayClicks' | 'stealDamageCost'> & {
  noCorpWin?: true
  accessOnly?: true
  runDestination?: NonNullable<Definition['play']>['runDestination']
  accessEffect?: true
  stealEffect?: true
  installListener?: true
  specialPlacement?: true
  accessListener?: true
  boundaryListener?: true
  stealListener?: true
  leaveListener?: true
  damageListener?: true
  archivesListener?: true
  trashListener?: true
  alternateTrash?: true
  mandatoryAccessTrash?: true
  trashEffect?: true
  persistentTrash?: true
  hostRezzedIce?: true
  clickLossOnly?: boolean[]
  conditionalPlay?: boolean
  agendaAbility?: boolean
  replacesForfeit?: true
  psiIncome?: number
  traceRepeatAt?: number
  beforeTag?: boolean
  beforeDamage?: boolean
  jackProgram?: true
  /** Normal rez requires a choice or payment beyond credits. */
  additionalRezCost?: true
  /** The upgrade reacts after the ice or at run end. If the effect is
   * unknown, passing its guards cannot guarantee a particular breach. */
  serverReactions?: true | 'passAllIce'
}
export const cardHints: Partial<Record<string, PublicHints>> = Object.fromEntries(
  Object.entries(registry).flatMap(([id, d]) => {
    const route = d.breachPreview
    const skipsCentralAccess = route && !route.breach && route.single !== 'rd'
    // An explicit replacement owns its estimates. For a shared rule,
    // allow exact-print corrections (some callbacks branch on the ID).
    const base = inherited.get(id)
    const traces = Object.values(d.traces ?? {})
    const traceStop = traces.length && fixedStop(d)
    const beforeTag = cards[id]?.side === 'runner' && !!d.on?.beforeTag
    const beforeDamage = cards[id]?.side === 'runner' && !!d.on?.beforeDamage
    // A known, installed ambush with only an access effect can be left
    // alone. Any other rule (including a paid ability) keeps its value.
    const accessOnly = d.access && cards[id].subtypes.includes('ambush') &&
      Object.keys(d).every(k => ['access', 'when', 'ambush', 'revealFromRD', 'advanceable', 'ai'].includes(k))
    const hints: PublicHints = {
      ...historicalHints[base ?? id], ...d.ai, ...(base && historicalHints[id]),
      ...(d.mod?.noCorpWin && { noCorpWin: true }),
      ...(d.mod?.quarantineTrace && { quarantineTrace: true }),
      ...(d.mod?.noSecretTwo && { noSecretTwo: true }),
      ...(d.access && { accessEffect: true }),
      ...((d.steal || d.beforeSteal) && { stealEffect: true }),
      ...(d.on?.access && { accessListener: true }),
      ...((d.on?.install || d.mod?.installCost || d.mod?.remoteLimit || d.taxChosenServer) && { installListener: true }),
      ...(cards[id].type === 'upgrade' && (d.install || d.location || d.playRestriction) && { specialPlacement: true }),
      ...((d.on?.success || d.on?.replaceBreach || d.on?.breach || d.on?.accessCount ||
        d.on?.afterAttackedBreach || d.on?.cleanBreach || d.on?.runEnd || d.on?.jackOut ||
        d.on?.jackedOut || d.on?.unsuccessful) && { boundaryListener: true }),
      ...(d.on?.steal && { stealListener: true }),
      ...(d.on?.accessEnd && { leaveListener: true }),
      ...(d.on?.damage && { damageListener: true }),
      ...(d.on?.beforeArchivesAccess && { archivesListener: true }),
      ...((d.on?.trash || d.on?.accessTrash) && { trashListener: true }),
      ...(d.accessAbilities && { alternateTrash: true }),
      ...(d.mandatoryAccessTrash && { mandatoryAccessTrash: true }),
      ...(d.trash && { trashEffect: true }),
      ...(d.persistent && { persistentTrash: true }),
      ...(d.approachCost && { approachCost: d.approachCost }),
      ...(d.mod?.jackProgram && { jackProgram: true }),
      ...(d.additionalRezCost && { additionalRezCost: true }),
      ...(cards[id].type === 'upgrade' && (d.on?.approachServer || d.on?.passAllIce ||
        d.on?.success || d.on?.runEnd) && { serverReactions: d.on?.passAllIce ? 'passAllIce' : true }),
      ...(accessOnly && { accessOnly: true }),
      ...(d.play?.runDestination && { runDestination: d.play.runDestination }),
      ...(d.front && { front: d.front }),
      ...(d.hostRezzedIce && { hostRezzedIce: true }),
      ...(cards[id].type === 'agenda' && d.abilities && { agendaAbility: true }),
      ...(d.replacesForfeit && { replacesForfeit: true }),
      ...(d.psiIncome && { psiIncome: d.psiIncome }),
      ...(traceStop && { traceStop }),
      ...(Array.isArray(d.subs) && d.subs.includes(click) && { clickLossOnly: d.subs.map(fx => fx === click) }),
      ...(traces.length === 1 && traces[0]?.repeatAt && { traceRepeatAt: traces[0].repeatAt }),
      ...(d.stealthCost && { stealthCost: d.stealthCost }),
      ...(d.stealDamageCost && { stealDamageCost: d.stealDamageCost }),
      ...(beforeTag && { beforeTag }), ...(beforeDamage && { beforeDamage }),
      ...((d.playRestriction || d.payExtraRestriction) && { conditionalPlay: true }),
      ...(d.extraPlayClicks && { extraPlayClicks: d.extraPlayClicks }),
      ...(skipsCentralAccess && { skipsCentralAccess }),
      ...(d.firstRunEventRefund && { firstRunEventRefund: d.firstRunEventRefund }),
    }
    return Object.keys(hints).length ? [[id, hints]] : []
  }),
)
export const { icePreview, breakerRates } = encounterData(cards, registry)
export const hosting = hostingData(cards, registry)
// Share the printed name and physical use stamp, never an executable rule.
export const turnStamps: Record<string, { label: string; stamp: string }[]> = Object.fromEntries(
  Object.entries(registry).flatMap(([id, d]) => {
    const stamps = d.turnLimits?.flatMap(({ label, stamp }) => stamp ? [{ label, stamp }] : [])
    return stamps?.length ? [[id, stamps]] : []
  }),
)
export const turnActions: Record<string, TurnAction[]> = Object.fromEntries(
  Object.entries(registry).flatMap(([id, d]) => {
    const printed = [...(d.abilities?.turnActions ?? []), ...(d.discardAbilities?.turnActions ?? [])]
    const actions = (['corp', 'runner'] as const).flatMap(side => {
      const modes = printed.filter(a => a.side === 'both' || (a.side ?? cards[id].side) === side)
      return modes.map(({ mode, label, help }) => ({ side, mode, label, help: modes.length > 1 ? help : undefined }))
    })
    return actions.length ? [[id, actions]] : []
  }),
)
export const lockdowns: Record<string, Definition['lockdown']> = Object.fromEntries(
  Object.entries(registry).flatMap(([id, d]) => d.lockdown ? [[id, d.lockdown]] : []),
)
// Public triggers help both bots and browser hints recognize asset engines.
const assetsOn = (event: 'turnStart' | 'turnEnd' | 'rez') =>
  Object.keys(registry).filter(id => cards[id].type === 'asset' && registry[id].on?.[event])
export const assetTriggers = {
  turnStart: assetsOn('turnStart'), turnEnd: assetsOn('turnEnd'), rez: assetsOn('rez'),
  // Engines that need another action before they pay off. Keep immediate
  // effects and automatic turn income on their own timing paths.
  action: Object.keys(registry).filter(id => {
    const { rez, on, mod } = registry[id]
    return cards[id].type === 'asset' && !rez && !on?.rez && !on?.turnStart && !on?.turnEnd &&
      (on?.install || on?.score || on?.cardDrawn || on?.draw || mod?.jeeves)
  }),
}
export const advanceable = new Set(Object.keys(registry).filter(id => registry[id].advanceable))
export const supported = new Set(Object.keys(registry))

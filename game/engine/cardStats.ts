import { registry, type ModifierObserver, type Piece, type Subroutine } from './api.ts'
import type { Match } from './match.ts'
import type { Contribution, SampleStat } from './statChanges.ts'
import { describeSub, displayedSubs, EncounterRow, iceSubs, replacementSub } from './encounterSubs.ts'
import { msg } from './messages.ts'
import { activeDeclarations } from './persistentChoices.ts'
import { def, sub } from './pieces.ts'
import { displayedIceTypes, identityBlanker, showsIceTypes, suppressionBy } from './projection.ts'
import { ruleIndex } from './ruleIndex.ts'

type Parts = Contribution[]

// Printed and continuous strength use the same observer as the board.
// Temporary boosts keep their actual duration, independently of the
// translated labels used in the strength tooltip.
export function cardStrength(g: Match, p: Piece, contribute?: ModifierObserver, parts?: Parts): number {
  const retained = g.run?.flags['retained:' + p.uid] ?? 0
  const serverBoost = p.card.type === 'ice' ? g.run?.flags['serverStrength:' + p.server] ?? 0 : 0
  const gripBoost = (g.run?.flags['gripBoost:' + p.uid] ?? 0) * g.runner.hand.length
  const run = gripBoost + serverBoost + (g.run?.flags['strength:' + p.uid] ?? 0) + (retained && g.mod('retainBoost', p) ? retained : 0)
  const extended = p.marks.boostTurn === g.serial && g.mod('turnPump', p) ? p.marks.extendedBoost : 0
  let turn = (p.marks.strengthTurn === g.serial ? p.marks.turnStrength : 0) + extended
  // Save the original amount on the target. Each public declaration tracks
  // its own source, so repeated boosts can re-evaluate independently.
  let revised: Map<object, number> | undefined
  if (p.marks.strengthTurn === g.serial && g.turnChoices?.length) {
    for (const held of activeDeclarations(g, p)) {
      const c = held.choice
      if (!('through' in held) || c.rule !== 'strengthen' || !c.amount) continue
      const ongoing = registry[c.id]?.ongoingStrength
      if (!ongoing) continue
      const value = ongoing(g.installed('corp').find(source => source.uid === c.source))
      turn += value - c.amount
      if (parts) (revised ??= new Map()).set(held, value)
    }
  }
  const rule = def(p)
  const own = rule.strength?.(g, p) ?? 0
  // Şifr sets intrinsic ice strength including its own variable value.
  // Independent static modifiers such as Sandburg still apply.
  const zero = g.run?.boosts['zero:' + p.uid] ? (p.card.strength ?? 0) + own : 0
  const encounter = (g.run?.boosts[p.uid] ?? 0) - zero
  if (parts) {
    if (own) parts.push({ source: p, value: own })
    if (encounter) parts.push({ source: 'encounter', value: encounter })
    if (turn || run || g.run?.flags['strength:' + p.uid] === 0) {
      let unnamedTurn = turn, unnamedRun = run
      for (const held of activeDeclarations(g, p)) {
        const c = held.choice
        if ((c.rule !== 'strengthen' && c.rule !== 'weaken') || !c.amount) continue
        const value = revised?.get(held) ?? c.amount
        if ('through' in held) unnamedTurn -= value
        else unnamedRun -= value
        parts.push({ action: held.action, source: { id: c.id, uid: c.source }, value })
      }
      if (unnamedTurn) parts.push({ source: 'turn', value: unnamedTurn })
      if (unnamedRun) parts.push({ source: 'run', value: unnamedRun })
    }
  } else if (contribute) {
    const label = rule.strengthLabel?.(p, own)
    if (own || label) contribute(p, own, label)
    if (turn) contribute(p, turn, msg('This turn'))
    if (run) contribute(p, run, msg('This run'), 'run')
    if (encounter) contribute(p, encounter, msg('This encounter'))
  }
  return (p.card.strength ?? 0) + own + turn + run + encounter + g.mod('strength', p, undefined, contribute)
}

export function cardSubtype(g: Match, p: Piece, type: string, parts?: Parts): boolean {
  const replacement = p.rezzed && def(p).replaceSubtype ? def(p).replaceSubtype!(g, p, type) : undefined
  if ((replacement ?? sub(p, type)) || p.marks['subtypeTurn:' + type] === g.serial || p.marks['paint:' + type] === g.serial) return true
  const value = parts ? 1 << displayedIceTypes.indexOf(type) : 0
  if (p.rezzed && p.marks['gained:' + type]) {
    parts?.push({ source: p, value })
    return true
  }
  if (g.run?.flags['runType:' + type + ':' + p.uid]) return true
  if (g.run?.boosts['type:' + type + ':' + p.uid]) {
    if (parts) for (const { choice, action } of activeDeclarations(g, p))
      if (choice.rule === 'iceType' && choice.subtype === type)
        parts.push({ action, source: { id: choice.id, uid: choice.source }, value })
    return true
  }
  return !!g.mod('subtype:' + type, p, undefined, parts && (source => parts.push({ source, value })))
}

function subroutines(g: Match, ice: Piece, parts: Parts, attached?: Piece) {
  const r = g.run
  let replacedBy: Piece | undefined
  const replacement = r?.ice === ice && r.phase === 'encounter-ice' && r.subs.length
    ? replacementSub(g, p => { replacedBy = p }) : undefined
  let intrinsic = 0, noEnd = false
  const count = (base: Subroutine) => {
    const grant = base.origin && ruleIndex().subroutines.get(base)?.ref[0]
    if (grant && registry[grant]) parts.push({ source: { id: grant }, value: 1 })
    else intrinsic++
  }
  const labels = displayedSubs(g, ice, replacement, (instruction, prevent, row) => {
    if (!attached) count(row instanceof EncounterRow ? row.instruction : row ?? instruction)
    if (instruction === replacement && replacedBy) parts.push({ source: replacedBy, value: 1 })
    if (prevent && instruction.effect.subEffect?.end) {
      noEnd = true
      return describeSub(instruction, prevent).labelMessage
    }
    return describeSub(instruction).labelMessage
  })
  if (noEnd) for (const { choice, action } of activeDeclarations(g, ice))
    if (choice.rule === 'noEnd') parts.push({ action, source: { id: choice.id, uid: choice.source }, value: 1 })
  if (attached) {
    // Keep the variable and granted rows separate from the attachment
    // hiding them. Removing it alone accounts for their return.
    const full = iceSubs(g, ice, 'unsuppressed')
    full.forEach(count)
    parts.push({ source: attached, value: labels.length - full.length })
  }
  parts.push({ source: ice, value: intrinsic })
  return labels
}

export function sampleCardStats(g: Match, record: SampleStat) {
  const blanking = identityBlanker(g)
  const sample = (p: Piece) => {
    const disabled = suppressionBy(g, p, blanking)
    record('suppression', p, disabled ? 1 : 0, disabled ? [{ source: disabled.source, value: 1 }] : [])
    if (!p.installedOrEncountered) return
    const attached = p.marks.suppressHost ? g.hosted(p).find(q => def(q).suppressHost) : undefined
    const parts: Parts = []
    const observe: ModifierObserver = (source, value) => parts.push({ source, value })
    if (p.card.type === 'agenda') record('advancement', p, g.advancement(p, observe), parts)
    if (p.card.strength !== null) {
      if (attached) {
        const hidden = registry[p.id].strength?.(g, p)
        if (hidden) parts.push({ source: p, value: hidden }, { source: attached, value: -hidden })
      }
      record('strength', p, cardStrength(g, p, observe, parts), parts)
    }
    if (p.card.type !== 'ice') return
    if (showsIceTypes(g, p)) {
      const types: Parts = []
      record('iceTypes', p, displayedIceTypes.filter(type => cardSubtype(g, p, type, types)), types)
    }
    if (!p.rezzed) return
    const subs: Parts = []
    record('subroutines', p, subroutines(g, p, subs, attached), subs)
  }
  sample(g.corp.identity)
  sample(g.runner.identity)
  if (g.run?.ice?.zone === 'encounter') sample(g.run.ice)
  for (const p of g.rig) sample(p)
  for (const site of g.servers) {
    for (const p of site.ice) sample(p)
    for (const p of site.root) sample(p)
  }
}

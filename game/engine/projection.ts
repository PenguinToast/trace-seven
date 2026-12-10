import { msg } from './messages.ts'
import { def } from './pieces.ts'
import { describeSub, liveInstruction, replacementSub } from './encounterSubs.ts'
import { hasPurgeEffect } from './purge.ts'
import { stableJSON } from '../stableJSON.ts'
import type { Action, Face, Player, RunTraversal, Side, View } from '../types.ts'
import { choiceValue, duringRun, sourcePiece, type AbilityLimit, type Decision, type Game, type Option, type Piece, type Run } from './api.ts'

export type Viewer = Side | 'omni' | 'spectator'

function describeLimits(g: Game, p: Piece, viewer: Viewer, limits: AbilityLimit[]) {
  const result = []
  for (const { label, spent, applies } of limits) {
    if (!applies || applies(g, p, viewer)) result.push({ label, used: !!spent(g, p) })
  }
  return result.length ? result : undefined
}

// An access is public except for unrevealed cards in R&D. Apply the same
// visibility to the log and to effects such as damage from the accessed card.
export function accessAudience(p: Piece): 'runner' | undefined {
  return p.zone === 'deck' && !def(p).revealFromRD ? 'runner' : undefined
}

type Board = Game & {
  goal: number
  blankRoot(p: Piece): boolean
  advancement(p: Piece): number
}

export function isVisible(viewer: Viewer, p: Piece) {
  return (
    viewer === 'omni' ||
    p.owner === viewer ||
    p.faceup ||
    p.rezzed ||
    p.zone === 'identity' ||
    p.zone === 'scored'
  )
}

export function publicCard(p?: Piece): p is Piece {
  return !!p && p.zone !== 'deck' && p.zone !== 'hand' && isVisible('spectator', p)
}

export function runSource(g: Game, d: Decision): View['runSource'] {
  if (g.run) return g.run.publicSource
  const p = d.focus
  if (d.side === 'runner' && d.phase === 'choice' && publicCard(p) && d.options.length &&
      d.options.every(a => a.pickPurpose === 'run' && g.servers.some(s => s.id === a.mode)))
    return { uid: p.uid, id: p.id }
}

export function hqVisible(g: Game, p: Piece): boolean {
  const r = g.run
  return (
    p.owner === 'corp' &&
    p.zone === 'hand' &&
    !!r?.flags['breaching:hq'] &&
    !!r.flags['seenHQ:' + p.uid] &&
    r.flags['seenHQ:' + p.uid] === g.flags['breach:hq']
  )
}

// Never expose a stable handle for a hidden hand card. A revealed HQ
// card is only visible to the Runner for the breach that exposed it.
export function boardView(g: Board, viewer: Viewer, active: readonly Piece[]) {
  const r = g.run
  const running = duringRun(g)
  // Identities are already blank during server selection and stay blank
  // while the event resolves its last choice, even after the run is gone.
  const blanking = g.flags.blank && active.find(p => p.marks.resolving && def(p).blanksIdentities && publicCard(p))
  const replacement = r?.phase === 'encounter-ice' && r.subs.length ? replacementSub(g) : undefined
  const face = (p: Piece, force = false): Face => {
    const f: Face = { uid: p.uid }
    if (p.zone === 'other' || p.zone === 'aside')
      f.otherZone = p.marks.removed ? 'removed' : p.marks.resolving || p.marks.playing ? 'resolving' : 'aside'
    if (p.rezzed) f.rezzed = true
    if (p.zone === 'identity' && blanking) f.suppressed = { source: blanking.id, until: 'event' }
    if (p.host && (p.zone === 'installed' || p.zone === 'hosted'))
      f.hostedState = p.zone === 'installed' ? 'installed' : 'held'
    if (Object.keys(p.counters).length) f.counters = { ...p.counters }
    if (p.zone === 'installed') {
      if (r?.publicSource && g.blankRoot(p)) f.suppressed = { source: r.publicSource.id, until: 'run' }
      if (p.marks.muted) {
        // The public declaration survives the ice leaving play. Reinstalling
        // the resource gives it a new marks object and ends the link.
        const held = g.turnChoices?.findLast(t => t.mutes && t.installation === p.marks)
        if (held) f.suppressed = { source: held.choice.id, until: held.through === g.serial ? 'corpTurn' : 'nextCorpTurn' }
      }
      if (viewer === p.owner && g.serial > 0 && p.installed === g.serial) f.installedThisTurn = true
      const h = g.hosted(p)
      if (h.length) f.hosted = h.map((q) => face(q))
    }
    if (force || isVisible(viewer, p)) {
      f.id = p.id
      // Seeing an unrezzed, held or suppressed card doesn't activate its text.
      if (g.serial && (p.zone === 'identity' || p.zone === 'installed' || p.zone === 'scored' || p.marks.resolving)) {
        const { turnLimits, runLimits } = def(p)
        if ((turnLimits || running && runLimits) && active.includes(p)) {
          const turn = turnLimits && describeLimits(g, p, viewer, turnLimits)
          const run = running && runLimits && describeLimits(g, p, viewer, runLimits)
          if (turn) f.turnLimits = turn
          if (run) f.runLimits = run
        }
      }
      if (p.host && p.zone === 'installed' && def(p).suppressHost) f.suppressesHost = true
      if (!p.faceup && !p.rezzed && (p.zone === 'hosted' || p.owner === 'corp' && (p.zone === 'installed' || p.zone === 'discard')))
        f.facedown = true
      if (p.marks.face) {
        f.face = p.marks.face
        f.title = p.card.faces[p.marks.face - 1]?.title
      }
      if (p.card.strength !== null && p.zone === 'installed') f.strength = g.strength(p)
      if (p.card.type === 'agenda') f.advancement = g.advancement(p)
      if (p.card.type === 'ice' && p.zone === 'installed') {
        if (r?.ice === p) f.iceTypes = ['barrier', 'code gate', 'sentry'].filter((type) => g.subtype(p, type))
        if (r?.ice === p && (r.subs.length || r.phase === 'encounter-ice'))
          f.subs = r.subs.map(s => {
            const { instruction, noEnd } = liveInstruction(s, replacement, r.flags.noEtr)
            return { ...describeSub(instruction, noEnd), broken: s.broken, fired: s.fired }
          })
        else f.subs = g.subs(p).map(s => ({ ...describeSub(s), broken: false, fired: false }))
      }
    } else if (viewer === 'runner' && p.owner === 'corp' && p.zone === 'installed' && p.server && p.marks.runnerSeen) {
      f.seenId = p.id
    }
    return f
  }
  const pile = (cards: Piece[]) => cards.map((p) => face(p))
  const scoredFace = (p: Piece, side: Side) => {
    const f = face(p)
    const { stolenActive, scoreEffect } = def(p)
    const charged = p.counters.agenda > 0
    const relevant = (side === 'corp' || !!stolenActive) && (
      typeof scoreEffect === 'function' ? scoreEffect(g, p, side) :
      scoreEffect ? scoreEffect === side : charged
    )
    // Counters survive a transfer. Distinguish inactive counters from
    // older replay frames which relied on the counter alone.
    if (relevant || charged) f.scoreEffect = relevant
    return f
  }
  const player = (s: Side): Player => {
    const p = g[s]
    let handSizeSources: Player['handSizeSources']
    const handSize = g.handSize(s, (source, amount) => {
      if (publicCard(source)) (handSizeSources ??= []).push({ id: source.id, uid: source.uid, amount })
    })
    let memorySources: Player['memorySources']
    const maxMemory = s === 'runner' ? g.maxMemory((source, amount) => {
      if (publicCard(source)) (memorySources ??= []).push({ uid: source.uid, amount })
    }) : undefined
    const identityAbility = viewer === s ? def(p.identity).identityAbility?.(g, p.identity) : undefined
    return {
      identity: face(p.identity),
      ...(identityAbility && { identityAbility }),
      hand:
        viewer === s || viewer === 'omni'
          ? pile(p.hand)
          : p.hand.map((t, index) => viewer === 'runner' && hqVisible(g, t)
              ? face(t, true)
              : { uid: viewer === 'spectator' ? 'hidden-' + s + '-' + index : 'hidden-' + index }),
      deck: p.deck.length,
      ...(viewer === 'omni' ? { deckOrder: p.deck.map((q) => q.id) } : {}),
      discard: pile(p.discard),
      scored: p.scored.map(t => scoredFace(t, s)),
      other: pile(p.other.filter(q => !q.host)),
      clicks: p.clicks,
      credits: p.credits,
      goal: g.goal + g.mod('goal', p.identity, s),
      points: p.points,
      handSize,
      ...(handSizeSources && { handSizeSources }),
      ...(s === 'corp'
        ? { badPub: p.badPub, playedDouble: g.active === 'corp' && !!g.flags.double }
        : {
            tags: p.tags, memory: g.memory(), maxMemory, ...(memorySources && { memorySources }),
            ...(viewer === s && g.active === s && g.flags.playedRunEvent ? { playedRunEvent: true } : {}),
          }),
    }
  }
  return { face, pile, player }
}

export function runTraversal(g: Game, r: Run): RunTraversal {
  // Redirection changes the target and position even if a nested
  // encounter at the old server still has instructions left to resolve.
  const past = r.flags.redirected || r.flags.redirectAfterEncounter ? undefined : r.pastIce
  const ice = g.servers.find(s => s.id === r.server)?.ice
  const iceAhead = Math.max(0, Math.min(ice?.length ?? 0, r.position - (past ? 1 : 0)))
  return {
    iceAhead,
    reached: !!r.flags.reachedServer,
    ...(past?.bypassed && ice?.[iceAhead]?.uid === past.uid && { bypassed: past.uid }),
  }
}

export function runView(g: Game, r: Run): View['run'] {
  const source = r.source
  const eventCredits = source?.card.type === 'event' && duringRun(g) && def(source).creditFor?.(g, source, '')
    ? source.counters.credit || 0
    : 0
  return {
    server: r.server, position: r.position, ice: r.ice?.uid,
    ...(r.flags.preventedStop && { preventedStop: true }),
    ...(r.replacement && r.phase !== 'run-end' && { replacement: r.replacement }),
    phase: r.phase, credits: r.credits + eventCredits,
    traversal: r.flags.offRun ? null : runTraversal(g, r),
  }
}

// Never send an executable effect, private rule identity or reference to a
// live card. Copy the selection limits used to validate a subsequent move.
export function publicAction(g: Game, option: Option, key: string): Action {
  const { exec, breakSelected, [sourcePiece]: _source, [choiceValue]: _value, ...action } = option
  if (action.pickVerb) action.pickVerbMessage ??= msg(action.pickVerb)
  if (action.message) action.message = action.message.kind === 'iceTypes'
    ? { ...action.message, types: action.message.types.slice() }
    : { ...action.message }
  const { breakQuote, serverInstall } = action
  if (action.runTargets) action.runTargets = action.runTargets.slice()
  if (action.iceHosts) action.iceHosts = action.iceHosts.slice()
  if (action.rigHosts) action.rigHosts = action.rigHosts.map(h => ({ ...h }))
  const purge = action.kind === 'purge' || (action.pickPurpose === 'purge' && action.answer)
  if (purge && !hasPurgeEffect(g)) action.emptyPurge = true
  if (action.quickAbility) {
    const { spend } = action.quickAbility
    action.quickAbility = { ...action.quickAbility, ...(spend && { spend: { ...spend } }) }
  }
  if (action.breakCounter) action.breakCounter = { ...action.breakCounter }
  if (action.counterBoost) action.counterBoost = { ...action.counterBoost }
  if (action.gripBreak) action.gripBreak = structuredClone(action.gripBreak)
  if (breakQuote) {
    action.breakQuote = { ...breakQuote, eligible: breakQuote.eligible.slice() }
    if (breakQuote.breakCounter) action.breakQuote.breakCounter = { ...breakQuote.breakCounter }
    if (breakQuote.counterBoost) action.breakQuote.counterBoost = { ...breakQuote.counterBoost }
    if (breakQuote.native) action.breakQuote.native = breakQuote.native.slice()
  }
  if (serverInstall) {
    action.serverInstall = { ...serverInstall }
    if (serverInstall.required) action.serverInstall.required = serverInstall.required.slice()
  }
  return { ...action, key }
}

// Presentation only. Keep the actual legal choices, including each physical
// copy, in their original order. Never compare Corp cards or hidden zones.
export function interchangeableRig(g: Game, d: Decision, view: View): View['interchangeable'] {
  const first = d.options[0]
  if ((!first?.trigger && d.phase !== 'access') || g.manualTiming('runner') ||
      d.turnOrder || view.reaction?.queued || d.options.length < 2) return
  const groups = new Map<string, number[]>()
  for (const [i, o] of d.options.entries()) {
    if (!o.trigger && !o.accessUid) continue
    // Order identities include the matched target. Separate occurrences
    // in the same batch can have identical public descriptions.
    if (o.trigger && (o.trigger !== first.trigger || o[choiceValue] !== first[choiceValue])) return
    const id = o[sourcePiece]?.id
    if (!id) return
    const group = groups.get(id)
    if (group) group.push(i)
    else groups.set(id, [i])
  }
  const result: string[][] = []
  for (const indices of groups.values()) {
    if (indices.length < 2) continue
    const copies = new Set<string>()
    let signature: string | undefined
    for (const i of indices) {
      const option = d.options[i]
      const p = option[sourcePiece]!
      const face = view.rig.find(f => f.uid === p.uid)
      if (!face || !p.faceup || p.host || p.zone !== 'installed' || face.hosted?.length || face.suppressed ||
          copies.has(p.uid) || g.run?.source === p || g.run?.flags[p.uid] || g.run?.boosts[p.uid] ||
          g.run?.flags['noBreak' + p.uid] ||
          view.choices?.some(c => c.card === p.uid || c.source === p.uid)) break
      // An install receipt or an expired once-per-turn stamp can't change
      // the choice. Other marks can link a copy to an effect like Beta Build.
      if (Object.keys(p.marks).some(k => k !== 'installFee' && !(k === 'used' && p.marks.used < g.serial))) break
      const { uid, installedThisTurn, ...status } = face
      const { key, accessUid, ...offer } = view.actions[i]
      // The order label names the specific copy. Keep the quoted effect,
      // cost and all statuses, including strength and ability limits.
      const effect = option.trigger ? { ...offer, card: undefined, label: undefined, labelMessage: undefined } : offer
      // On the Corp's turn Seamless Launch distinguishes a fresh install.
      const current = stableJSON([status, effect, g.active === 'corp' && installedThisTurn])
      if (signature !== undefined && current !== signature) break
      signature = current
      copies.add(uid)
    }
    if (copies.size === indices.length) result.push([...copies])
  }
  return result.length ? result : undefined
}

export function decisionView(
  g: Game, d: Decision, side: Side, face: (p: Piece, force: boolean) => Face,
  revealed: Piece | undefined, generation: number | string,
): Pick<View,
  'actions' | 'pause' | 'funding' | 'prompt' | 'promptMessage' | 'focus' | 'pickHint' | 'pickHintMessage'
  | 'pickSteps' | 'priorAccess' | 'pickGroup' | 'pickProgress' | 'effectChoices'> {
  if (side !== d.side) return { actions: [] }
  const index = d.pause?.option && d.options.indexOf(d.pause.option)
  const key = index === undefined ? undefined : generation + '.' + index
  return {
    ...(d.pause && { pause: { reason: d.pause.reason, key } }),
    prompt: d.prompt,
    promptMessage: d.promptMessage,
    ...(d.funding && { funding: d.funding }),
    ...(d.effectChoices && { effectChoices: d.effectChoices }),
    ...(d.pickGroup ? { pickGroup: { ...d.pickGroup } } : {}),
    ...(d.pickSteps ? { pickSteps: d.pickSteps } : {}),
    ...(d.pickHint ? { pickHint: d.pickHint, pickHintMessage: d.pickHintMessage } : {}),
    ...(d.priorAccess && { priorAccess: d.priorAccess }),
    ...(d.pickProgress ? { pickProgress: d.pickProgress } : {}),
    focus: d.focus ? face(d.focus, side === 'runner' && d.focus === revealed) : undefined,
    actions: d.options.map((o, i) => publicAction(g, o, generation + '.' + i)),
  }
}

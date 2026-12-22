import { attachmentSuppression, suppressionMessage } from './suppression.ts'
import { catalogKey, cardName, labeled, msg, type Message } from './messages.ts'
import { def, isHostedCondition, runnerScoreActive, sub } from './pieces.ts'
import { describeSub, displayedIce, displayedSubs, replacementSub } from './encounterSubs.ts'
import { hasPurgeEffect } from './purge.ts'
import { pointValue, winGoal } from './playerStats.ts'
import type { Action, Face, Player, RunTraversal, Side, View } from '../types.ts'
import { choiceValue, grantedAbility, publicDesign, registry, duringRun, sourcePiece, type AbilityLimit, type Decision, type Game, type Option, type Piece, type Run } from './api.ts'

export type Viewer = Side | 'omni' | 'spectator'

// Only identities already made public by a rez. The run's snapshot
// keeps the source server even after the card has moved to Archives.
export function lingeringUpgrades(r: Run, site: string) {
  const ids = r.persistent?.filter(p => p.rezzed && p.server === site && p.card.type === 'upgrade').map(p => p.id)
  return ids?.length ? { persistentUpgrades: ids } : undefined
}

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

// Counter kind survives depletion and suppression. A borrowed identity
// grants its text to the host. Payments use the host's own subtypes.
function describeCreditSource(f: Face, p: Piece, hosted?: readonly Piece[]) {
  if (p.zone !== 'identity' && p.zone !== 'installed' && !(p.zone === 'other' && p.marks.resolving)) return
  if (!publicCard(p)) return
  let rule = registry[p.id]
  if (rule.hostsIdentity) {
    const guest = hosted?.find(q => q.marks.guestIdentity && publicCard(q))
    if (!guest) return
    rule = registry[guest.id]
  }
  if (rule.recurring || rule.recurringAmount) f.recurringCredit = true
  if (rule.creditFor && sub(p, 'stealth')) f.stealthCredit = true
}

// Root and Archives choices name the card only when visible to the Runner.
export function accessCardDisplay(g: Game, p: Piece) {
  return isVisible('runner', p) ? { ...labeled(cardName(p)), id: p.id } : labeled(g.hiddenMessage(p))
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

export const displayedIceTypes = ['barrier', 'code gate', 'sentry']

// Anyone who can see the approached ice sees its types even before rez.
// Public, turn-long changes also matter outside the run.
export function showsIceTypes(g: Game, p: Piece) {
  return (g.run && displayedIce(g.run) === p) ||
    (p.rezzed && displayedIceTypes.some(type => p.marks['subtypeTurn:' + type] === g.serial))
}

export function identityBlanker(g: Game, active?: readonly Piece[]) {
  // Identities are already blank during server selection and stay blank
  // while the event resolves its last choice, even after the run is gone.
  if (g.flags.blank) return (active ?? g.activeCards()).find(p => p.marks.resolving && def(p).blanksIdentities && publicCard(p))
}

export function suppressionBy(g: Board, p: Piece, blanking?: Piece):
  { source: { id: string; uid: string }; until: NonNullable<Face['suppressed']>['until'] } | undefined {
  if (p.zone === 'identity') {
    const opponent = p.owner === 'runner' ? g.corp : g.runner
    const source = blanking ?? opponent.other.find(t => t.marks.resolving && def(t).blanksOpponent)
    if (source) return { source, until: 'event' }
  }
  if (p.zone !== 'installed') return
  if (p.marks.muted) {
    // The declaration survives the source leaving play, until the
    // target is reinstalled with a new marks object.
    const held = g.turnChoices?.findLast(t => t.mutes && t.installation === p.marks)
    if (held) return { source: { id: held.choice.id, uid: held.choice.source },
      until: held.through === g.serial ? 'corpTurn' : 'nextCorpTurn' }
  }
  if (g.run?.publicSource && g.blankRoot(p)) return { source: g.run.publicSource, until: 'run' }
}

// Never expose a stable handle for a hidden hand card. A revealed HQ
// card is only visible to the Runner for the breach that exposed it.
export function boardView(g: Board, viewer: Viewer, active: readonly Piece[]) {
  const r = g.run
  const running = duringRun(g)
  const blanking = identityBlanker(g, active)
  const replacement = r?.phase === 'encounter-ice' && r.subs.length ? replacementSub(g) : undefined
  const suppressed = new Map<Piece, Message>()
  const face = (p: Piece, force = false): Face => {
    const f: Face = { uid: p.uid }
    if (p.zone === 'other' || p.zone === 'aside')
      f.otherZone = p.marks.removed ? 'removed' : p.marks.resolving || p.marks.playing ? 'resolving' : 'aside'
    if (p.rezzed) f.rezzed = true
    const disabled = suppressionBy(g, p, blanking)
    if (disabled) f.suppressed = { source: disabled.source.id, until: disabled.until }
    if (p.host && (p.zone === 'installed' || p.zone === 'hosted'))
      f.hostedState = p.zone === 'installed' ? 'installed' : 'held'
    if (Object.keys(p.counters).length) f.counters = { ...p.counters }
    const hosted = p.zone === 'installed' || p.zone === 'identity' || p.zone === 'scored' ? g.hosted(p) : undefined
    if (hosted) {
      if (p.zone === 'installed' && viewer === p.owner && g.serial > 0 && p.installed === g.serial) f.installedThisTurn = true
      if (hosted.length) f.hosted = hosted.map((q) => face(q))
      if (p.marks.suppressHost && isVisible(viewer, p)) {
        const source = hosted.find(q => def(q).suppressHost && isVisible(viewer, q))
        if (source) suppressed.set(p, attachmentSuppression(cardName(source)))
      }
    }
    if (force || isVisible(viewer, p)) {
      f.id = p.id
      describeCreditSource(f, p, hosted)
      if (isHostedCondition(p)) f.hostedCondition = true
      // Seeing an unrezzed, held or suppressed card doesn't activate its text.
      if (g.serial && (p.zone === 'identity' || p.zone === 'installed' || p.zone === 'scored' || p.marks.resolving)) {
        const { turnLimits, runLimits, programUse } = def(p)
        if (programUse?.blocked && p.zone === 'installed' && p.faceup) {
          const blocked = programUse.blocked(g, p)
          if (blocked.length) f.blockedServers = blocked
        }
        if ((turnLimits || running && runLimits) && active.includes(p)) {
          const turn = turnLimits && describeLimits(g, p, viewer, turnLimits)
          const run = running && runLimits && describeLimits(g, p, viewer, runLimits)
          if (turn) f.turnLimits = turn
          if (run) f.runLimits = run
        }
      }
      if (p.host && p.zone === 'installed' && def(p).suppressHost) f.suppressesHost = true
      if (!p.faceup && !p.rezzed && (p.zone === 'hosted' || p.zone === 'installed' || p.owner === 'corp' && p.zone === 'discard'))
        f.facedown = true
      if (p.marks.face) {
        f.face = p.marks.face
        f.title = p.card.faces[p.marks.face - 1]?.title
      }
      const inPlay = p.installedOrEncountered
      if (p.card.strength !== null && inPlay) {
        f.strength = g.strength(p, (source, amount, label, until) => {
          if (source === p || publicCard(source))
            (f.strengthSources ??= []).push({ label: label ?? cardName(source), amount, ...(until && { until }) })
        })
      }
      if (p.card.type === 'agenda') {
        f.advancement = g.advancement(p)
        if (p.zone === 'installed' && (viewer === 'corp' || viewer === 'omni') &&
            (p.counters.advancement ?? 0) >= f.advancement) {
          // Use the printed rule so the shortcut stays predictable regardless
          // of available targets, other active cards or temporary suppression.
          const d = registry[p.id]
          if (d.overadvanceBenefit || d.on?.advance) f.overadvanceBenefit = true
        }
      }
      if (p.card.type === 'ice' && inPlay) {
        if (showsIceTypes(g, p))
          f.iceTypes = displayedIceTypes.filter(type => g.subtype(p, type))
        f.subs = displayedSubs(g, p, replacement, (s, noEnd, row) => ({
          ...describeSub(s, noEnd), broken: !!row?.broken, fired: !!row?.fired,
          ...((row ?? s).native === false && { granted: true }),
        }))
      }
    } else if (viewer === 'runner' && p.owner === 'corp' && p.zone === 'installed' && p.server && p.marks.runnerSeen) {
      f.seenId = p.id
    }
    if (f.hostedState && !f.id) f.hostedSide = p.owner
    if (p.owner === viewer && f.suppressed) suppressed.set(p, suppressionMessage(f.suppressed))
    return f
  }
  const pile = (cards: Piece[]) => cards.map((p) => face(p))
  let modifiesPoints: boolean | undefined
  const scoredFace = (p: Piece, side: Side) => {
    const f = face(p)
    if ((modifiesPoints ??= active.some(t => def(t).mod?.points)) || p.marks.bonusPoints) {
      // Use the same contributions as the score check. Only disclose a
      // condition's share on its visible attachment, never a stored card.
      const points = pointValue(g, p, f.hosted && ((source, amount) => {
        if (source.host !== p) return
        const condition = f.hosted?.find(q => q.uid === source.uid && q.hostedCondition)
        if (condition) condition.pointsModifier = amount
      }))
      if (points !== (p.card.points ?? 0) || f.hosted?.some(q => q.pointsModifier)) f.points = points
    }
    const d = def(p), { scoreEffect } = d
    const charged = p.counters.agenda > 0
    const relevant = (side === 'corp' || runnerScoreActive(g, d)) && (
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
    const seesHand = viewer === s || viewer === 'omni'
    const openGrip = !seesHand && s === 'runner' && p.hand.length > 0 && g.mod('openGrip')
    const tagAdjustment = s === 'runner' ? g.mod('removeTagCredits') : 0
    return {
      identity: face(p.identity),
      ...(identityAbility && { identityAbility }),
      hand:
        seesHand
          ? pile(p.hand)
          : p.hand.map((t, index) => openGrip || viewer === 'runner' && hqVisible(g, t)
              ? face(t, true)
              : { uid: viewer === 'spectator' ? 'hidden-' + s + '-' + index : 'hidden-' + index }),
      deck: p.deck.length,
      ...(viewer === 'omni' ? { deckOrder: p.deck.map((q) => q.id) } : {}),
      discard: pile(p.discard),
      scored: p.scored.map(t => scoredFace(t, s)),
      other: pile(p.other.filter(q => !q.host)),
      clicks: p.clicks,
      credits: p.credits,
      goal: winGoal(g, s),
      points: p.points,
      handSize,
      ...(handSizeSources && { handSizeSources }),
      ...(s === 'corp'
        ? { badPub: p.badPub, playedDouble: g.active === 'corp' && !!g.flags.double }
        : {
            tags: p.tags, ...(tagAdjustment && { tagPrice: 2 + tagAdjustment }), memory: g.memory(), maxMemory, ...(memorySources && { memorySources }),
            ...(viewer === s && g.active === s && g.flags.playedRunEvent ? { playedRunEvent: true } : {}),
            ...(viewer === s && g.active === s && g.flags.trashableAccess ? { trashableAccess: true } : {}),
          }),
    }
  }
  return { face, pile, player, suppressed }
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

export function runView(g: Game, r: Run, face: (p: Piece) => Face): View['run'] {
  const ice = displayedIce(r)
  const source = r.source
  const eventCredits = source?.card.type === 'event' && duringRun(g) && def(source).creditFor?.(g, source, '')
    ? source.counters.credit || 0
    : 0
  return {
    server: r.server, position: r.position, ice: ice?.uid,
    ...(ice?.zone === 'encounter' && { temporaryIce: face(ice) }),
    ...(r.flags.preventedStop && { preventedStop: true }),
    ...(r.flags.noSpend && { noSpend: true }),
    ...(r.flags.noAccess && { noAccess: true }),
    ...(r.flags.noSteal && { noSteal: true }),
    ...(r.replacement && r.phase !== 'run-end' && { replacement: r.replacement }),
    phase: r.phase, credits: r.credits + eventCredits,
    traversal: r.flags.offRun ? null : runTraversal(g, r),
  }
}

// Never send an executable effect, private rule identity or reference to a
// live card. Copy the selection limits used to validate a subsequent move.
export function publicAction(g: Game, option: Option, key: string): Action {
  const { exec, breakSelected, [sourcePiece]: _source, [choiceValue]: _value, [grantedAbility]: _grant, [publicDesign]: _design, ...action } = option
  if (action.amountOffer) action.amountOffer = structuredClone(action.amountOffer)
  if (action.terms) action.terms = structuredClone(action.terms)
  if (action.protectSub !== undefined) {
    const breaker = g.run?.subs[action.protectSub]?.by
    if (publicCard(breaker)) action.breakingCard = breaker.uid
  }
  if (action.costExplanation) action.costExplanation = structuredClone(action.costExplanation)
  if (action.pickVerb) action.pickVerbMessage ??= msg(catalogKey(action.pickVerb))
  if (action.message) action.message = action.message.kind === 'iceTypes'
    ? { ...action.message, types: action.message.types.slice() }
    : { ...action.message }
  const { breakQuote, serverInstall } = action
  if (action.programTargets) action.programTargets = action.programTargets.slice()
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
  if (action.paidSub) action.paidSub = structuredClone(action.paidSub)
  if (action.archives) action.archives = structuredClone(action.archives)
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

export function decisionView(
  g: Game, d: Decision, viewer: Side | 'omni', face: (p: Piece, force: boolean) => Face,
  revealed: Piece | undefined, wireKey: (index: number) => string,
): Pick<View,
  'actions' | 'programInstall' | 'pause' | 'funding' | 'prompt' | 'promptMessage' | 'focus' | 'pickHint' | 'pickHintMessage'
  | 'pickSteps' | 'priorAccess' | 'pickGroup' | 'pickProgress' | 'effectChoices' | 'splitEffects' | 'splitGroupA'
  | 'prohibitedRuns' | 'naming'> {
  const side = viewer === 'omni' ? d.side : viewer
  if (side !== d.side) return { actions: [] }
  const splitEffects = viewer === side ? d.splitEffects : undefined
  const index = d.pause?.option && d.options.indexOf(d.pause.option)
  const key = index === undefined ? undefined : wireKey(index)
  const bid = d.traceBid ?? d.psiBid
  const ice = g.run?.ice
  const target = ice?.zone === 'encounter' && ice.uid === bid?.uid ? ice : d.focus
  const focus = target && face(target, side === 'runner' && target === revealed)
  // An on-access ability may ask the Corp about a revealed R&D card.
  // Neither that prompt nor a public contest identifies the physical copy.
  if (focus && target === revealed && revealed?.zone === 'deck' && (side === 'corp' || bid))
    focus.uid = 'access'
  return {
    ...(d.naming && { naming: d.naming }),
    ...(d.pause && { pause: { reason: d.pause.reason, key } }),
    prompt: d.prompt,
    promptMessage: d.promptMessage,
    ...(d.programInstall && { programInstall: structuredClone(d.programInstall) }),
    ...(d.funding && { funding: d.funding }),
    ...(d.effectChoices && { effectChoices: d.effectChoices }),
    ...(splitEffects && { splitEffects, splitGroupA: d.splitGroupA }),
    ...(d.prohibitedRuns && { prohibitedRuns: d.prohibitedRuns }),
    ...(d.pickGroup ? { pickGroup: { ...d.pickGroup } } : {}),
    ...(d.pickSteps ? { pickSteps: d.pickSteps } : {}),
    ...(d.pickHint ? { pickHint: d.pickHint, pickHintMessage: d.pickHintMessage } : {}),
    ...(d.priorAccess && { priorAccess: d.priorAccess }),
    ...(d.pickProgress ? { pickProgress: d.pickProgress } : {}),
    focus,
    actions: d.options.map((o, i) => {
      const action = publicAction(g, o, wireKey(i))
      if (d.inspect && o.card) {
        const target = g[side === 'corp' ? 'runner' : 'corp'].deck.find(p => p.uid === o.card)
        if (target) {
          // After the shuffle, a physical UID could identify a hidden install.
          delete action.card
          Object.assign(action, labeled(cardName(target)), { id: target.id, cardPick: true, pickByTitle: true })
        }
      }
      if (splitEffects) action.splitMask = Number(o[choiceValue])
      return action
    }),
  }
}

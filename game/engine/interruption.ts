import { declaresRule } from '../reboot.ts'
import type { Activity, Position } from './effects.ts'
import { registry, type Piece } from './api.ts'
import type { Allocation } from './payments.ts'
import type { Match } from './match.ts'
import { directReactionEvent } from './reactions.ts'
import { copiedAgenda } from './pieces.ts'

// Inspect exactly one edge. An install during a reaction to an earlier
// install belongs to that reaction, never to the interrupted operation.
export class Interruption {
  get parent(): Activity { return this.position.active[this.index] }
  readonly child?: Activity
  readonly event?: string
  readonly mechanic?: string
  readonly card?: string
  readonly choice?: string
  readonly selection
  readonly funding?: Allocation['payment']
  readonly source?: Piece

  readonly game: Match
  readonly position: Position
  readonly index: number

  constructor(game: Match, position: Position, index: number) {
    this.game = game
    this.position = position
    this.index = index
    const { active, choice, selection } = position
    if (index + 1 < active.length) this.child = active[index + 1]
    const next = this.child?.owner
    if (next) {
      if ('mechanic' in next) this.mechanic = next.mechanic
      else this.card = next.card
    } else {
      this.choice = choice.choose
      if (this.choice === 'funding-source') this.funding = (selection as Allocation).payment
    }
    this.selection = (this.child?.state ?? selection) as { p?: Piece; raid?: object; targets?: Piece[]; side?: string; window?: string; step?: object; state?: { window?: string; type?: string } }
    this.event = this.mechanic === 'bad-publicity' ? 'badPub' : directReactionEvent(this.child, position)
    const source = this.parent?.control?.source
    if (index === -1) this.source = game.actionInProgress?.target
    else if (typeof source === 'object') this.source = source.card
  }

  pays(side?: string, target?: Piece, amount?: number, purpose?: Allocation['payment']['purpose']) {
    if (!this.funding) return this.event === 'payment'
    const fee = this.funding
    return (!side || fee.side === side) && (!target || 'target' in fee && fee.target === target) &&
      (amount === undefined || amount === fee.amount) && (!purpose || purpose === fee.purpose)
  }

  get exit() {
    return !!this.game.raid && this.selection.raid === this.game.raid &&
      this.choosing('extract', 'audit-reward', 'report-reward')
  }
  get controller() {
    for (let i = this.index; i >= 0; i--) {
      const side = this.position.active[i].control?.side
      if (side) return side
    }
    return this.game.actionInProgress && this.game.active
  }
  get trigger() { return directReactionEvent(this.parent, this.position) }
  get origin() {
    const owner = this.parent?.owner
    return !owner ? 'action' : 'mechanic' in owner ? owner.mechanic : owner.card
  }
  get firing() { return !!this.position.active[this.index - 1]?.control?.subroutine }
  get ownChoice() {
    return !this.child && !!this.position.choice.card && !!this.source && declaresRule(this.source.id, this.position.choice.card)
  }
  get paying() { return !!this.funding || this.event === 'payment' }
  get trash() {
    // Choosing how to pay for protection still interrupts the original
    // trash. Only when payment begins does rig-protection take ownership.
    return this.event === 'trash' || this.mechanic === 'rig-protection' ||
      this.choosing('replace-heap-trash', 'prevent-rig-trash', 'grip-protection', 'hardware-protection')
  }
  get damage() { return this.mechanic === 'damage' || this.event === 'damage' }
  // Once prevention ends, takeTags resolves either the received or fully
  // avoided tag reactions directly under the ability that gave the tags.
  get tag() {
    return this.mechanic === 'tag' || this.mechanic === 'mission' ||
      this.event === 'tag' || this.event === 'avoidedTag'
  }
  get draw() { return this.mechanic === 'draw' || this.event === 'draw' }
  get uninstall() { return this.mechanic === 'uninstall' || this.event === 'payment' }
  get memory() { return this.choice === 'free-memory' || this.trash }
  get placed() { return this.event === 'install' || this.choice === 'include-in-breach' }
  // A discount interrupt belongs to the installed card that offers it,
  // but the pending action still targets the card being played or installed.
  get discountTarget(): Piece | undefined {
    const print = this.card ?? (!this.child && this.position.choice.card)
    if (!print || !this.selection.p || !declaresRule(this.selection.p.id, print) || !this.game.abilitiesOf(this.selection.p).discountByTrash) return
    const target = (this.selection as { t?: Piece }).t
    if (target?.owner === 'runner') return target
  }
  get installing() {
    if (this.discountTarget && typeof Reflect.get(this.selection, 'discount') === 'number') return true
    return this.mechanic === 'installation' || this.choosing('install-destination', 'install-replacement',
      'divide-install-discount', 'install-discount', 'install-host', 'host-ice', 'trash-for-memory')
  }
  get install() { return this.placed || this.installing }
  get rez() { return this.mechanic === 'rez' || this.event === 'rez' }
  get agenda() { return this.mechanic === 'agenda' || this.mechanic === 'mission' || this.event === 'score' || this.event === 'steal' }
  get access() { return this.mechanic === 'access' || this.mechanic === 'access-card' || this.choice === 'access-card' || this.choice === 'access-fee' }
  get breach() { return this.mechanic === 'breach' || this.choice === 'access-order' || this.choice === 'select-hq-access' || this.access }
  get running() {
    return this.mechanic === 'run' || this.mechanic === 'encounter' || this.mechanic === 'subroutine' ||
      this.mechanic === 'breach-server' || this.choosing('run-agenda-toll', 'pay-run-toll', 'acknowledge-run-cost', 'jack-out')
  }

  choosing(...names: string[]) { return this.choice !== undefined && names.includes(this.choice) }
  window(stop: string) {
    if (this.choice === 'paid-ability') return this.selection.state?.window === stop
    if (this.mechanic !== 'priority') return false
    return (this.selection.state?.window ?? this.selection.window) === stop
  }

  // In shared printed decisions p is the acting piece. In an install,
  // rez or access transaction p can instead be a different target.
  get identifiesSource() {
    // Installing a reverse face continues the ability of that physical
    // copy. Ordinary installs may target another card entirely.
    if (this.mechanic === 'install-and-rez' && this.selection.p && registry[this.selection.p.id].front)
      return true
    return !!this.card || !this.child && (!!this.position.choice.card || this.position.choice.mechanic === 'ice') ||
      this.mechanic === 'card-modes' || this.mechanic === 'psi' || this.mechanic === 'trace' ||
      this.choosing('optional-reward', 'card-mode', 'charge', 'draw', 'move-grid', 'advance-installed-card', 'install',
        'install-corp-card', 'install-top-of-rd', 'place-advancement', 'recycle-card', 'return-to-grip',
        'run-server', 'second-remote-run', 'spend-power-for-accesses', 'pay-to-avoid-tag', 'bid')
  }

  // A controlled ability can delegate its final operation to any ordinary
  // mechanic. A nested printed ability still has to belong to its source.
  get ability() {
    if (!this.parent.control) return false
    // A nested instance must be caused by an intervening operation.
    // A second copy of the same transaction is never its own child.
    if ('mechanic' in this.parent.owner && this.mechanic === this.parent.owner.mechanic) {
      if (this.mechanic === 'trigger') {
        const source = this.child?.control?.source
        if (typeof source === 'object' && this.source === source.card &&
            directReactionEvent(this.parent, this.position) === this.event) {
          // A conditional break finishes its payment and row selection before
          // emitting another break. Each nested offer needs a distinct row
          // broken by this physical copy in the current encounter.
          const p = source.card
          if (this.event === 'break' && this.game.abilitiesOf(p).conditionalBreak) {
            const nested = this.position.active.slice(0, this.index + 1).filter(step =>
              typeof step.control?.source === 'object' && step.control.source.card === p &&
              directReactionEvent(step, this.position) === 'break')
            const rows = this.game.run?.subs.filter(s => s.broken && s.by === p)
            if (!rows || nested.length > rows.length) return false
          } else if (this.event === 'install' && this.game.abilitiesOf(p).tracksGripHardware) {
            const next = (this.child!.state as { hardware?: Piece }).hardware
            if (!next) return false
            // Each link of an uninterrupted chain must install a different
            // copy of the same hardware. Older root installs lack the field
            // during secondary reactions, but still store the click target.
            for (let i = this.index; i >= 0; --i) {
              const step = this.position.active[i], owner = step.control?.source
              if (typeof owner !== 'object' || owner.card !== p ||
                  directReactionEvent(step, this.position) !== 'install') break
              const action = this.game.actionInProgress
              const hardware = (step.state as { hardware?: Piece }).hardware ??
                (i === 0 && action?.kind === 'install' ? action.target : undefined)
              if (!hardware || hardware === next || hardware.id !== next.id) return false
            }
          } else return false
        }
      } else if (this.mechanic === 'play') {
        if (this.source === this.selection.p) return false
      } else return false
    }
    if (this.source && this.identifiesSource && !this.discountTarget) {
      const print = this.card ?? (!this.child && this.position.choice.card)
      if (print && !declaresRule(this.source.id, print) && !declaresRule(copiedAgenda(this.source) ?? '', print)) return false
      if (this.selection.p && this.selection.p !== this.source) return false
    }
    return !this.choosing('action', 'mulligan', 'discard-to-hand-size') &&
      !['turn-start', 'turn-end', 'action-phase', 'opening', 'phase-analysis'].includes(this.mechanic ?? '')
  }
}

// Isolated rule tests can stop after one ability. Every position exposed
// for play must also belong to an actual turn, opening, or click action.
export function checkPlayable(game: Match) {
  const position = game.decisionState()
  const root = new Interruption(game, position, -1)
  const action = game.actionInProgress
  const phase = ['opening', 'turn-start', 'action-phase', 'turn-end']
  const turn = phase.includes(root.mechanic ?? '') || root.choosing('mulligan', 'action', 'discard-to-hand-size')
  if (turn === !!action) throw Error('Invalid active turn or action')
  if (position.active.some(({ owner }, i) => i > 0 && 'mechanic' in owner && phase.includes(owner.mechanic)))
    throw Error('Invalid nested turn')
  for (let i = 0; i <= position.active.length; i++) {
    const child = new Interruption(game, position, i - 1)
    const required = enclosingRule(child)
    if (required && required !== child.origin) throw Error('Invalid parent for ' + required)
  }
  if (!action) return
  const { kind, target } = action
  if (kind.startsWith('ability:')) {
    if (root.card && root.card !== target?.id && !root.discountTarget) throw Error('Invalid action source')
    return
  }
  switch (kind) {
    case 'event': case 'operation':
      if (kind === 'event' && target && root.discountTarget === target && !root.installing) return
      if ((root.mechanic === 'play' || root.choice === 'variable-cost') && target &&
          target.card.type === kind && root.selection.p === target) return
      break
    case 'install':
      if (root.install && (!root.installing || (root.discountTarget ?? root.selection.p) === target)) return
      break
    case 'credit': if (root.event === 'basicCredit') return; break
    case 'draw': if (root.draw) return; break
    case 'purge': if (root.event === 'purge') return; break
    case 'run': if (root.running) return; break
    case 'expend': return // The final printed effect can delegate to a shared rule.
    case 'advance': case 'remove-tag': case 'trash-resource':
      if (root.mechanic === 'basic-action' && Reflect.get(root.selection, 'kind') === kind ||
          kind === 'advance' && root.event === 'advance' ||
          kind === 'remove-tag' && root.event === 'removeTag' ||
          kind === 'trash-resource' && (root.choice === 'trash-from-hq' || root.trash)) return
  }
  throw Error('Invalid action interruption')
}

// Interruptions with a unique cause cannot be delegated away. Inspect
// recorded events only, without recomputing their triggers or priority.
function enclosingRule(edge: Interruption) {
  if (edge.choice === 'paid-ability' || edge.mechanic === 'priority') {
    switch (edge.selection.state?.window ?? edge.selection.window) {
      case 'start-window': return 'turn-start'
      case 'end-window': return 'turn-end'
      case 'response': return 'action-phase'
      case 'encounter-ice': return 'encounter'
      default: return 'run'
    }
  }
  if (edge.choice === 'prevent-damage' || edge.mechanic === 'damage-prevention') return 'damage'
  if (edge.choice === 'access-order' || edge.choice === 'select-hq-access' || edge.mechanic === 'breach' || edge.access && edge.selection.step)
    return 'breach-server'
  switch (edge.event) {
    case 'afterAttackedBreach': return 'breach-server'
    case 'beforeDraw': return 'draw'
    case 'beforeTag': return 'tag'
    case 'beforeBadPub': return 'bad-publicity'
    case 'beforeTrace': return 'trace'
    case 'tag': case 'score': case 'steal': return edge.game.missionActive ? 'mission' : undefined
    case 'encounter': case 'encounterEnd': case 'bypass': return 'encounter'
    case 'runStart': case 'runEnd': case 'beforeApproach': case 'approachIce': case 'passIce':
    case 'approachServer': case 'success': case 'replaceBreach': return 'run'
  }
}

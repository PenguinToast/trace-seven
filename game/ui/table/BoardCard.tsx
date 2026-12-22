import { titleMessage } from '../cards/names.ts'
import { installHostUid } from '../../engine/installLocation.ts'
import { useLanguage } from '../i18n/language.tsx'
import { ChoiceBadge } from './ChoiceBadge.tsx'
import { useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react'
import { useTableEvents } from './useTableEvents.ts'
import { CardQuickMenu, type MenuPoint } from './CardQuickMenu.tsx'
import { useUnavailable } from '../cards/Unavailable.tsx'
import { cardIntent } from './cardIntent.ts'
import { handAngle } from './drawFeedback.ts'
import { hostDrop, installFollowup, isMovementDecision, isCardPick, playDrop } from './board.ts'
import { readingFace } from '../cards/cardStats.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face, Side } from '../../types.ts'
import { inspectMenu } from '../cards/inspectMenu.ts'
import { here } from './presentation.ts'
import { HostButton } from './HostedCards.tsx'
import type { BoardControls, TableControls } from './useTableControls.ts'
import { CardTile } from './CardTile.tsx'

type Props = {
  controls: BoardControls
  face: Face
  owner?: Side
  handIndex?: number
  destination?: { action: Action; site: string; runHint?: string; description?: string; confirm?: boolean }
  inspectIce?: boolean
  zone?: TableControls['zone']
  attachment?: { description: string }
  scoreRow?: boolean
  copyNumber?: number
  rigDrop?: Action
  programDrop?: Action
  stack?: 'strip' | 'front'
}

const noPlays: readonly Action[] = []

// Resolve this copy against the current decision. Event handlers retain the
// actual objects from that decision. The tile receives only display data.
function useCard({ controls, face: f, owner = 'corp', handIndex: i, destination, inspectIce, zone, attachment, scoreRow, stack, copyNumber, rigDrop, programDrop }: Props) {
  const language = useLanguage()
  const lastClick = useRef<string>(undefined)
  const {
    v, menu, chosen, quick, guide, taught, control,
    pressed, select, cancel, inspect, open,
  } = controls
  const our = v[v.side]
  const kept = i !== undefined && i < 2 && v.phase === 'mulligan' && v.decision === 'runner' &&
    v.side === 'runner' && (v.heist?.edition ?? 0) >= 14
  const card = cards[f.id ?? '']
  const inZone = !!zone
  const fromPile = zone?.discard && menu.piles[zone.discard].has(f)
  const plays = zone?.discard && !fromPile ? noPlays : menu.plays.get(f.uid) ?? noPlays
  // When the server is also a destination, review a playable card before
  // spending anything. The action tab still chooses the site.
  const reviewPlay = (!!destination || !!inspectIce) && plays.some(a => menu.cards.has(a))
  const readIce = !!inspectIce && !plays.length
  const dest = reviewPlay ? undefined : destination
  const rootHost = installHostUid(dest?.action.server)
  const picked = (chosen ?? controls.reading)?.uid === f.uid && !zone
  const inHand = i !== undefined || (!!zone && our.hand.includes(f))
  const scored = scoreRow || (!!zone && (v.corp.scored.includes(f) || v.runner.scored.includes(f)))
  const count = controls.breaks.picked.length
  const sources = count ? controls.breaks.sources : undefined
  const fromHost = !!attachment
  const intent = useMemo(() => {
    if (picked && !count) return
    const offer = cardIntent(v, f, plays, {
      quick: quick && !reviewPlay, taught, destination: dest?.action, inHand, fromPile: !!fromPile || fromHost,
      scored, editInstall: controls.editInstall, picked: count, sources,
    })
    // After inspection and an explicit subroutine selection, this copy
    // can pay the exact quote. Never turn Back into a full break.
    return !picked || (offer?.partial && offer.action) ? offer : undefined
  }, [v, f, plays, picked, quick, reviewPlay, taught, dest?.action, inHand, fromPile, fromHost, scored, controls.editInstall, count, sources])
  const direct = intent?.action
  const selectedQuote = intent?.partial && direct?.breakQuote
  const price = selectedQuote ? breakCost(selectedQuote, controls.breaks.picked.length) : direct
  const counters = price?.counterBoost ?? price?.breakCounter
  const credits = price && 'credits' in price ? price.credits : direct?.creditCost
  const draft = direct && isCardPick(direct) ? controls.selection : undefined
  const staged = !!(direct && draft?.picked(direct))
  const blocked = !!(direct && draft?.blocked(direct))
  const review = !direct || intent?.dialog
  const canRez = plays.some(a => a.kind === 'rez')
  const runDrag = plays.some(a => a.runTargets?.length && (!taught || a.runTargets.length === 1))
  const drop = useMemo(() => i !== undefined && plays.length ? playDrop(v, plays, f.uid) : undefined, [v, plays, i, f.uid])
  const canDrag = !controls.disabled && !inZone && !fromHost && !scoreRow && (runDrag ||
    (i !== undefined && (plays.some(a => a.kind === 'play' && a.server) || !!drop)))
  const host = hostDrop(drop, taught)
  const quote = rigDrop?.rigHosts?.find(h => h.uid === f.uid)
  const dragHint = canDrag && (runDrag ? 'Drag to a server to run'
    : host?.iceHosts ? 'Drag onto ice to install'
    : host?.rigHosts ? 'Drag onto a host to install'
    : plays.some(a => installHostUid(a.server)) ? 'Drag to a highlighted server or host'
    : !drop ? 'Drag to a highlighted server'
    : v.side === 'corp' ? 'Drag to the server row' : 'Drag to your rig')
  const angle = i === undefined ? 0 : handAngle(i, our.hand.length)
  const pay = controls.payCards.get(f.uid)
  // Keep the spoken number, but only print it when matching a copy
  // to a payment, card choice, or trigger order away from the rig.
  const identify = !!copyNumber && (v.funding?.sources.some(s => s.uid === f.uid) ||
    v.reaction?.queued?.some(s => s.uid === f.uid) || v.pickProgress?.picked.includes(f.uid) ||
    controls.actions.some(a => a.card === f.uid && (a.trigger || isCardPick(a))) ||
    (v.phase === 'choice' && v.focus?.uid === f.uid))
  const group = controls.links.groups.get(f.uid)
  const repeated = f.suppressed && group?.links.length === 1 && group.links[0].from.face?.id === f.suppressed.source
  const choiceNote = repeated ? undefined : group?.note
  const showOptions = () => {
    if (pay || readIce) return inspect({ title: titleMessage(readingFace(f)), faces: [f], detail: f, standalone: readIce })
    if (picked) return open(controls.reading ? 'readCard' : 'detail')
    if (fromHost && !plays.length) return inspect(controls.scoreZone ? { ...controls.scoreZone, detail: f }
      : { title: titleMessage(f), faces: [f], detail: f, standalone: true })
    if (zone && !plays.length) return inspect({ ...zone, detail: f })
    select(f)
    if (taught?.card === f.uid) open('detail')
  }
  // Some browsers defer this gesture to mouseup. A move or replay seek
  // can change what the Runner knows about the same slot while it's held.
  const currentFace = useRef(f)
  const peekMouse = useRef(false)
  currentFace.current = f
  const [point, setPoint] = useState<MenuPoint>()
  // Keep the existing inspector for reads, guided steps and decisions
  // with a draft (e.g. selected subroutines) that has its own controls.
  const unavailable = useUnavailable(f)
  const offersMenu = f.id && (plays.length || unavailable.length || menu.warnedCards.has(f.uid)) && !pay && !controls.editor &&
    !guide && !draft && !controls.breaks.picked.length && !controls.drag
  const quickMenu = offersMenu && !controls.disabled
  // Follow the same receipts as the inspector. Replace the decision
  // and face together so even the last spend shows the current reason.
  const follow = point?.face.uid === f.uid && controls.followedCard === f.uid
  const current = point?.view === v && point.face === f
  const visible = point && (quickMenu && current || offersMenu && follow)
  if (point && !visible) setPoint(undefined)
  else if (visible && !current) setPoint({ ...point, view: v, face: f })
  const inspectCard = (e: MouseEvent) => {
    const anchor = e.currentTarget as HTMLElement
    inspectMenu(e, () => {
      if (currentFace.current !== f || !anchor.isConnected) return
      if (!quickMenu || e.shiftKey) return showOptions()
      controls.learnTip?.('card-menu')
      setPoint({ anchor, view: v, face: f, x: e.clientX, y: e.clientY })
    })
  }
  const events = useTableEvents({
    inspectCard,
    click(e: MouseEvent) {
      e.stopPropagation()
      // Edits open an inspector. They never spend resources, even on a
      // second tap immediately after closing another card's inspector.
      if (controls.editor) return select(f)
      if (pay) {
        if (e.shiftKey || e.ctrlKey) showOptions()
        else pay.add()
        return
      }
      // The install target and first advance can occupy the same
      // pixel. Never carry a burst of advances into Score or Rez.
      const advance = direct?.kind === 'advance' && !e.shiftKey && !e.ctrlKey
      const firstAdvance = advance && f.installedThisTurn && lastClick.current !== f.uid
      const placing = (inHand && canDrag && !direct && !chosen) || installFollowup(e.detail, dest?.action, chosen)
      // A compact hand and rig can be within the browser's double-tap
      // radius. The second tap names the host of an install in progress.
      const host = !inHand && !inZone && direct?.kind === 'select' &&
        (direct.pickPurpose === 'hostOnIce' || direct.pickPurpose === 'host') &&
        v.runner.other.some(p => p.uid === v.focus?.uid)
      const repeat = direct && controls.repeatOffer === direct && !e.shiftKey && !e.ctrlKey
      if (e.detail > 1 && !draft && !placing && !host && !repeat && !firstAdvance) {
        // A touch picker can close over the new breaker's button.
        // A rapid tap there reviews the price without paying it.
        if (direct?.dynamic === 'auto-pump-and-break') showOptions()
        return
      }
      lastClick.current = f.uid
      if (e.shiftKey || e.ctrlKey) showOptions()
      else if (blocked || readIce) showOptions()
      else if (direct) {
        if (dest) controls.playAt(direct, dest.site)
        else if (intent.partial) controls.breakSelected(direct)
        else pressed(direct.key)
      } else if ((zone || fromHost) && !plays.length && !picked) showOptions()
      else if (picked) cancel()
      else select(f)
    },
    keyDown(e: KeyboardEvent<HTMLButtonElement>) {
      if (e.key !== 'ContextMenu' && !(e.shiftKey && e.key === 'F10')) return
      e.preventDefault()
      if (!quickMenu) showOptions()
      else {
        controls.learnTip?.('card-menu')
        setPoint({ anchor: e.currentTarget, view: v, face: f, x: 0, y: 0 })
      }
    },
    peek(e: MouseEvent, seen: boolean) {
      e.stopPropagation()
      if (e.detail && peekMouse.current && quickMenu && !seen && !picked) controls.mouseInspected(f.uid)
      showOptions()
    },
  })
  const display = {
    f, owner, back: controls.cardBacks?.[owner], hand: i !== undefined, angle, kept, stack, scoreRow, scored, copyNumber,
    identify, fromPile, fromHost, picked, staged, blocked, review, counters, credits, dragHint, choiceNote,
    replace: canDrag && controls.memoryControls && !!drop?.programTargets?.length,
    agenda: !!zone && v.side === 'runner' && v.corp.hand.includes(f),
    committed: !!v.pickProgress?.picked.includes(f.uid),
    unrezzed: !f.rezzed && card?.type !== 'agenda' && (f.facedown || !canRez) && controls.installed.has(f),
    group: group?.key, inZone,
    quote, rigDrop: quote && rigDrop?.key, programDrop: programDrop?.key, rootHost,
    rootDrop: rootHost && controls.drag && controls.drag === direct?.card ? direct.key : undefined,
    runHint: dest?.runHint, description: dest?.description ?? attachment?.description,
    pay: pay && { amount: pay.amount, full: pay.full },
    intent: intent && { badgeMessage: intent.badgeMessage, noteMessage: intent.noteMessage, alternatives: intent.alternatives,
      trash: intent.trash, clicks: intent.clicks, boardPrice: intent.boardPrice, partial: intent.partial },
    selectedCount: selectedQuote ? count : undefined,
    button: {
      ...control(dest ? undefined : direct),
      ...here((!zone || fromPile) && guide?.card === f.uid),
      'data-hand-choice': i !== undefined && controls.handChoice && plays.some(isCardPick) || undefined,
      'data-prepared': (!inZone && controls.preparedCard === f.uid) || undefined,
      'data-shortcut': !dest && !inZone ? controls.runKey(direct) : undefined,
      'aria-haspopup': readIce || controls.editor || intent?.dialog || dest?.confirm ? 'dialog' as const : undefined,
      'data-run-play': v.run && plays.length > 0 && (!!v.window || isMovementDecision(v)) || undefined,
      'data-opened-window': v.pause?.key && plays.some(a => a.key === v.pause!.key) || undefined,
      'data-draggable': canDrag || undefined,
      className: 'face ' +
        (pay || rootHost || plays.length && !dest ? 'available ' : '') +
        (f.uid === v.run?.ice && (v.run.phase === 'approach-ice' || v.run.phase === 'encounter-ice') ? 'encounter ' : '') +
        (picked ? 'lit' : ''),
    },
  }
  const badge = group && !inZone && !scoreRow && <ChoiceBadge group={group} controls={controls} />
  const hosted = !!f.hosted?.length && !fromHost && <HostButton face={f} controls={controls} scored={scored} />
  const quickMenuPanel = visible && <CardQuickMenu point={point} controls={controls} close={() => setPoint(undefined)}
    name={language.title(readingFace(f))} copy={copyNumber}
    inspect={showOptions} />
  return { display, events, peekMouse, badge, hosted, quickMenuPanel }
}

export type CardTileProps = ReturnType<typeof useCard>

export function BoardCard(props: Props) {
  return <CardTile {...useCard(props)} />
}

import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { ChoiceBadge } from './ChoiceBadge.tsx'
import { useRef, useState, type CSSProperties, type MouseEvent } from 'react'
import { CardQuickMenu, type MenuPoint } from './CardQuickMenu.tsx'
import { useUnavailable } from '../cards/Unavailable.tsx'
import { cardIntent } from './cardIntent.ts'
import { sameOffer } from './repeatAction.ts'
import { handAngle } from './drawFeedback.ts'
import { hostDrop, installFollowup, isMovementDecision, isCardPick, playDrop } from './board.ts'
import { cardStats, readingFace } from '../cards/cardStats.ts'
import { breakCost } from '../../engine/breakPlan.ts'
import { CardTokens, StatGlyph } from '../cards/CardTokens.tsx'
import { AbilityNotches, abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { cards } from '../../catalog.ts'
import type { Action, Face, Side } from '../../types.ts'
import { Sleeve } from '../cards/Sleeve.tsx'
import { Glyph } from '../icons.tsx'
import { inspectMenu } from '../cards/inspectMenu.ts'
import { richText } from '../shared.tsx'
import { useFaceArt, here } from './presentation.ts'
import { AgendaValue } from './OpenHand.tsx'
import { HostButton } from './HostedCards.tsx'
import type { BoardControls } from './useTableControls.ts'
import './facedown.css'

type Props = {
  controls: BoardControls
  face: Face
  owner?: Side
  handIndex?: number
  destination?: { action: Action; site: string; runHint?: string; description?: string; confirm?: boolean }
  inZone?: boolean
  hostCaption?: string
  scoreRow?: boolean
  copyNumber?: number
  rigDrop?: Action
  programDrop?: Action
  stack?: 'strip' | 'front'
}

const noPlays: readonly Action[] = []

export function BoardCard({ controls, face: f, owner = 'corp', handIndex: i, destination, inZone, hostCaption, scoreRow, stack, copyNumber, rigDrop, programDrop }: Props) {
  const language = useLanguage()
  const { title, t, translate, text: spoken } = language
  const faceArt = useFaceArt()
  const lastClick = useRef<{ uid: string; advance: boolean; repeat?: Action } | undefined>(undefined)
  const {
    v, menu, chosen, quick, guide, taught, control,
    pressed, select, cancel, inspect, open,
  } = controls
  const our = v[v.side]
  const kept = i !== undefined && i < 2 && v.phase === 'mulligan' && v.decision === 'runner' &&
    v.side === 'runner' && (v.heist?.edition ?? 0) >= 14
  const art = faceArt(f)
  const card = cards[f.id ?? '']
  const zone = inZone ? controls.zone : undefined
  const fromPile = zone?.discard && menu.piles[zone.discard].has(f)
  const plays = zone?.discard && !fromPile ? noPlays : menu.plays.get(f.uid) ?? noPlays
  // When the server is also a destination, review a playable card before
  // spending anything. Its server name and Select tab still choose the site.
  const reviewPlay = !!destination && plays.some(a => menu.cards.has(a))
  const dest = reviewPlay ? undefined : destination
  const picked = (chosen ?? controls.reading)?.uid === f.uid && !zone
  const inHand = i !== undefined || (!!zone && our.hand.includes(f))
  const scored = scoreRow || (!!zone && (v.corp.scored.includes(f) || v.runner.scored.includes(f)))
  const intent = picked ? undefined : cardIntent(v, f, plays, {
    quick: quick && !reviewPlay, taught, destination: dest?.action, inHand, fromPile: !!fromPile || !!zone?.host, scored, editInstall: controls.editInstall,
    picked: controls.breaks.picked.length, sources: controls.breaks.sources,
  })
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
  const drop = i !== undefined ? playDrop(v, plays, f.uid) : undefined
  const canDrag = !controls.disabled && !inZone && !scoreRow && (runDrag ||
    (i !== undefined && (plays.some(a => a.kind === 'play' && a.server) || !!drop)))
  const host = hostDrop(drop, taught)
  const quote = rigDrop?.rigHosts?.find(h => h.uid === f.uid)
  const dragHint = canDrag && (runDrag ? 'Drag to a server to run'
    : host?.iceHosts ? 'Drag onto ice to install'
    : host?.rigHosts ? 'Drag onto a host to install'
    : !drop ? 'Drag to a highlighted server'
    : v.side === 'corp' ? 'Drag to the server row' : 'Drag to your rig')
  const angle = i === undefined ? 0 : handAngle(i, our.hand.length)
  const stats = cardStats(f, {
    strength: i === undefined && (f.rezzed || card?.side === 'runner'),
    unrezzed: !f.rezzed && !!art && card?.type !== 'agenda' && (f.facedown || !canRez) &&
      v.servers.some((s) => s.ice.includes(f) || s.root.includes(f)),
    hosted: !!zone?.host, language,
  })
  const pay = controls.payCards.get(f.uid)
  const actionHint = pay ? t('Use {0}₡', { 0: pay.amount }) + ' · ' + (pay.full ? t('Choose credit sources') : t('Spend one more'))
    : staged ? t('Deselect') : blocked ? t('Deselect another card first') : picked ? t('Back to board')
    : dest?.runHint ?? (intent && spoken(translate(intent.noteMessage)))
  const seen = stats.find(s => s.kind === 'seen')?.description
  const print = readingFace(f)
  const name = title(print)
  const copy = copyNumber ? translate(msg('Copy #{0}', copyNumber)) : undefined
  // Keep the spoken number, but only print it when matching a copy
  // to a payment, card choice, or trigger order away from the rig.
  const identify = copy && (v.funding?.sources.some(s => s.uid === f.uid) ||
    v.reaction?.queued?.some(s => s.uid === f.uid) || v.pickProgress?.picked.includes(f.uid) ||
    controls.actions.some(a => a.card === f.uid && (a.trigger || isCardPick(a))) ||
    (v.phase === 'choice' && v.focus?.uid === f.uid))
  const group = controls.links.groups.get(f.uid)
  const repeated = f.suppressed && group?.links.length === 1 && group.links[0].from.face?.id === f.suppressed.source
  const choiceNote = repeated ? undefined : group?.note
  const limitNote = abilityLimitNote(f, t)
  const replaceHint = canDrag && controls.memoryControls && !!drop?.programTargets?.length &&
    t('Drag onto a program to review replacing it')
  const note = [copy, actionHint, dragHint && t(dragHint), replaceHint, choiceNote].filter(Boolean).join(' · ')
  const label = !actionHint ? name : actionHint.includes(name) ? actionHint : name + ' · ' + actionHint
  const showOptions = () => {
    if (pay) return inspect({ title: name, faces: [f], detail: f })
    if (picked) return open(controls.reading ? 'readCard' : 'detail')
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
  const quickMenu = f.id && (plays.length || unavailable.length || menu.warnedCards.has(f.uid)) && !pay && !controls.disabled && !controls.editor &&
    !guide && !draft && !controls.breaks.picked.length && !controls.drag
  const visible = point && quickMenu && point.view === v && point.face === f
  if (point && !visible) setPoint(undefined)
  const inspectCard = (e: MouseEvent) => {
    const anchor = e.currentTarget as HTMLElement
    inspectMenu(e, () => {
      if (currentFace.current !== f || !anchor.isConnected) return
      if (!quickMenu || e.shiftKey) return showOptions()
      controls.learnTip?.('card-menu')
      setPoint({ anchor, view: v, face: f, x: e.clientX, y: e.clientY })
    })
  }
  return (
    <span
      className={'cardWrap' + (picked ? ' picked' : '')}
      data-choice-end={group && !inZone ? group.key : undefined}
      data-preview={art ?? (seen ? faceArt(print) : stats.length || group ? '' : undefined)}
      data-seen={seen}
      data-system={card?.set === 'heist' || undefined}
      data-action-note={note || undefined}
      data-limit-note={limitNote}
      data-rig-stack={stack}
      data-rig-host={quote?.uid}
      data-drop={quote && rigDrop?.key}
      data-alternatives={intent?.alternatives || undefined}
      style={
        i !== undefined
          ? ({ '--angle': angle + 'deg', '--rise': Math.abs(angle) ** 2 * 0.21 + 'px' } as CSSProperties)
          : undefined
      }
    >
      {quote && <span aria-hidden="true" className="rigDropLabel">{richText(translate(msg('Host · {0}₡', quote.cost)))}</span>}
      {!quote && programDrop && <span aria-hidden="true" className="programTarget" data-drop={programDrop.key}
        data-program-target={f.uid} data-drop-label={t('Replace {0}…', { 0: name + (copyNumber ? ' #' + copyNumber : '') })} />}
      <button
        data-uid={f.uid}
        data-hand-choice={i !== undefined && controls.handChoice && plays.some(isCardPick) || undefined}
        data-prepared={(!inZone && controls.preparedCard === f.uid) || undefined}
        data-suppressed={f.suppressed?.source}
        {...control(dest ? undefined : direct)}
        data-shortcut={!dest && !inZone ? controls.runKey(direct) : undefined}
        {...here((!zone || fromPile) && guide?.card === f.uid)}
        aria-haspopup={controls.editor || intent?.dialog || dest?.confirm ? 'dialog' : undefined}
        aria-label={copy ? label + ' · ' + copy : label}
        aria-description={[hostCaption, choiceNote, limitNote, ...stats.map(s => s.description),
          kept && t('Stays on redraw'), intent && t('Shift-click to inspect'), dest?.description].filter(Boolean).join('. ') || undefined}
        aria-pressed={picked || staged}
        data-run-play={v.run && plays.length > 0 && (!!v.window || isMovementDecision(v)) || undefined}
        data-opened-window={v.pause?.key && plays.some(a => a.key === v.pause!.key) || undefined}
        data-paying={!!pay || undefined}
        data-staged={staged || undefined}
        data-blocked={blocked || undefined}
        data-draggable={canDrag || undefined}
        className={
          'face ' +
          (pay || plays.length && !dest ? 'available ' : '') +
          (f.uid === v.run?.ice && (v.run.phase === 'approach-ice' || v.run.phase === 'encounter-ice') ? 'encounter ' : '') +
          (picked ? 'lit' : '')
        }
        onClick={(e) => {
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
          const previous = lastClick.current
          const repeat = previous?.uid === f.uid ? previous.advance : f.installedThisTurn
          const placing = (inHand && canDrag && !direct && !chosen) || installFollowup(e.detail, dest?.action, chosen)
          // A compact hand and rig can be within the browser's double-tap
          // radius. The second tap names the host of an install in progress.
          const host = !inHand && !inZone && direct?.kind === 'select' &&
            (direct.pickPurpose === 'hostOnIce' || direct.pickPurpose === 'host') &&
            v.runner.other.some(p => p.uid === v.focus?.uid)
          const repeatable = intent?.repeat && !e.shiftKey && !e.ctrlKey ? direct : undefined
          const repeatAbility = repeatable && previous?.repeat && sameOffer(previous.repeat, repeatable)
          if (e.detail > 1 && !draft && !placing && !host && !repeatAbility && !(advance && repeat)) {
            // A touch picker can close over the new breaker's button.
            // A rapid tap there reviews the price without paying it.
            if (direct?.dynamic === 'auto-pump-and-break') showOptions()
            return
          }
          lastClick.current = { uid: f.uid, advance, repeat: repeatable }
          if (e.shiftKey || e.ctrlKey) showOptions()
          else if (blocked) showOptions()
          else if (direct) {
            if (dest) controls.playAt(direct, dest.site)
            else if (intent.partial) controls.breakSelected(direct)
            else pressed(direct.key)
          } else if (zone && !plays.length) inspect({ ...zone, detail: f })
          else if (picked) cancel()
          else select(f)
        }}
        onContextMenu={inspectCard}
        onKeyDown={e => {
          if (e.key !== 'ContextMenu' && !(e.shiftKey && e.key === 'F10')) return
          e.preventDefault()
          if (!quickMenu) showOptions()
          else {
            controls.learnTip?.('card-menu')
            setPoint({ anchor: e.currentTarget, view: v, face: f, x: 0, y: 0 })
          }
        }}
      >
        {art ? (
          <img className="cardart" data-facedown={f.facedown || undefined} key={art} draggable={false} src={art} decoding="async" alt="" />
        ) : (
          <Sleeve side={owner} back={controls.cardBacks?.[owner]} />
        )}
        {fromPile && <span className="pileTitle">{name}</span>}
        {kept && <span className="cardChip keptCard" aria-hidden="true">{t('Stays')}</span>}
        {copyNumber && hostCaption === undefined && <span className="rigCopy" data-identify={identify || undefined} aria-hidden="true">#{copyNumber}</span>}
        {zone && v.side === 'runner' && v.corp.hand.includes(f) && <AgendaValue face={f} />}
        {scoreRow && <strong className="scoreName">{name}</strong>}
        {hostCaption !== undefined && <span className="hostCaption">
          <strong>{name}{copyNumber && ' #' + copyNumber}</strong>
          <small data-host-state={f.hostedState}>{hostCaption}</small>
        </span>}
        {pay && <span className="cardChip activation" aria-hidden="true">
          {richText(pay.amount + '₡')} {pay.full ? pay.amount > 0 && <Glyph name="check" /> : '+'}
        </span>}
        {!pay && intent?.badgeMessage && !blocked && (
          <span className="cardChip activation" data-menu={review || undefined} data-trash={intent.trash || undefined}>
            {intent.clicks && <>{intent.clicks > 1 && intent.clicks}<Glyph name="click" /> </>}
            {staged ? <><Glyph name="check" /> {t('Chosen')}</> : counters ? <>
              {selectedQuote ? translate(msg('Break {0}', controls.breaks.picked.length)) : t('Break all')}
              <span className="breakChipPrice">
                {!!credits && credits + '₡ + '}{counters.count}<StatGlyph kind={counters.type} />
              </span>
            </> : translate(intent.badgeMessage)}
            {intent.spend && <span className="breakChipPrice">−{intent.spend.count}<StatGlyph kind={intent.spend.type} /></span>}
            {review && <>&nbsp;<Glyph name="launch" /></>}
          </span>
        )}
        {v.pickProgress?.picked.includes(f.uid) && <span className="cardChip"><Glyph name="check" /> {t('Chosen')}</span>}
        <CardTokens stats={seen ? stats.filter(s => s.kind !== 'seen') : stats} />
        {limitNote && <AbilityNotches face={f} />}
      </button>
      {visible && <CardQuickMenu point={point} name={copy ? name + ' · ' + copy : name}
        controls={controls} close={() => setPoint(undefined)} inspect={showOptions} />}
      {!inZone && !scoreRow && <ChoiceBadge group={group} controls={controls} />}
      {!!f.hosted?.length && !zone?.host && <HostButton face={f} controls={controls} />}
      {(seen || (pay || intent || picked) && (art || stats.length > 0)) && (
        <button
          className={seen ? 'seenBadge' : 'peek'}
          aria-label={t('Inspect') + ' ' + name + (copy ? ' · ' + copy : '')}
          aria-description={seen}
          title={seen ? undefined : picked ? t('Read card') : intent?.partial ? t('Review selected breaks') : t('Inspect without playing')}
          onPointerDown={e => { peekMouse.current = e.pointerType === 'mouse' }}
          onClick={(e) => {
            e.stopPropagation()
            if (e.detail && peekMouse.current && quickMenu && !seen && !picked) controls.mouseInspected(f.uid)
            showOptions()
          }}
          onContextMenu={inspectCard}
        >
          {seen ? <><StatGlyph kind="seen" /><span>{t('Seen')}</span></> : <Glyph name="info" />}
        </button>
      )}
    </span>
  )
}

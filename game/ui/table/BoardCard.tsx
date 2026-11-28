import { useRef, type CSSProperties } from 'react'
import { breakPrice } from './Subroutines.tsx'
import { clickAbility, corpShortcut, isCardPick } from './board.ts'
import { cardStats } from '../cards/cardStats.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { cards } from '../../catalog.ts'
import type { Action, Face } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { text } from '../symbols.ts'
import { Mark, title } from '../shared.tsx'
import { cardActionLabel, faceArt, fullBreakLabel, here, resourceTrashLabel, spec } from './presentation.ts'
import { installIntent } from './InstallPreference.tsx'
import type { BoardControls } from './useTableControls.ts'
import './facedown.css'

type Props = {
  controls: BoardControls
  face: Face
  handIndex?: number
  destination?: Action
  destinationHint?: string
  scoreRow?: boolean
}

const noPlays: readonly Action[] = []

export function BoardCard({ controls, face: f, handIndex: i, destination: dest, destinationHint, scoreRow }: Props) {
  const lastClick = useRef<{ uid: string; advance: boolean } | undefined>(undefined)
  const {
    v, menu, chosen, zone, quick, guide, taught, control,
    pressed, select, cancel, inspect, open, setDrag,
  } = controls
  const our = v[v.side]
  const art = faceArt(f)
  const fromPile = zone?.discard && menu.piles[zone.discard].has(f)
  const plays = zone?.discard && !fromPile ? noPlays : menu.plays.get(f.uid) ?? noPlays
  // Lesson filtering mustn't turn a normal two-step choice into an instant play.
  const normal = taught && plays.length ? v.actions.filter(a => a.card === f.uid && !a.secondary) : plays
  const only = normal.length === 1 ? plays[0] : undefined
  const selectable = only && isCardPick(only) ? only : undefined
  const install = installIntent(v, selectable, controls.editInstall)
  const inHand = i !== undefined || (!!zone && our.hand.includes(f))
  const scored = scoreRow || (!!zone && (v.corp.scored.includes(f) || v.runner.scored.includes(f)))
  const actionable = !zone || fromPile || inHand || !!selectable || scored
  const scoreAbility = quick && scored && only?.kind === 'ability' ? only : undefined
  const activation =
    quick && only?.kind === 'ability' && !scored && i === undefined && !zone && !dest && chosen?.uid !== f.uid
      ? clickAbility(v, only, spec(f)?.text ?? '')
      : undefined
  const activationLabel =
    activation && only
      ? title(f) + ' · ' + text(only.label.replace(/^Spend 1 click to /, '')) + ' · 1 click'
      : undefined
  const corpPlay = corpShortcut(normal)
  const instant = (inHand || fromPile) && only?.kind === 'play' && !only.server ? only
    : !taught || corpPlay === taught ? corpPlay : undefined
  const count = controls.breaks.picked.length
  const matching = count ? controls.breaks.sources.filter(a => a.card === f.uid) : []
  const partial = quick && !zone && matching.length === 1 ? matching[0] : undefined
  const breaks = quick && !count ? plays.filter((a) => a.dynamic === 'auto-pump-and-break') : []
  const breakAll = breaks.length === 1 ? breaks[0] : undefined
  const direct =
    actionable && v.phase !== 'access' && chosen?.uid !== f.uid
      ? dest || selectable || scoreAbility || partial || breakAll || (activation ? only : quick ? instant : undefined)
      : undefined
  const canRez = plays.some(a => a.kind === 'rez')
  const canAdvance = plays.some(a => a.kind === 'advance')
  const advanceOrRez = canAdvance && canRez
  const trashResource = plays.find(a => a.kind === 'trash-resource')
  const canDrag = i !== undefined && plays.some((a) => a.kind === 'play')
  const chip = selectable
    ? install?.label ?? (selectable.pickPurpose === 'access' ? 'Access' : selectable.installCost != null ? 'Install ' + selectable.installCost + '₡' : 'Select')
    : partial
    ? 'Break ' + count + ' · ' + breakPrice(partial.breakQuote, count)
    : matching.length ? 'Break ' + count
    : breakAll
    ? fullBreakLabel(breakAll)
    : activation
    ? activation
    : instant && quick
    ? cardActionLabel(instant)
    : (inHand || fromPile) && plays.some((a) => a.kind === 'play')
    ? plays.some((a) => a.server)
      ? 'Place'
      : 'Play'
    : plays.some((a) => a.kind === 'score')
    ? 'Score'
    : advanceOrRez
    ? 'Advance / Rez'
    : canAdvance
    ? 'Advance'
    : canRez
    ? 'Rez'
    : trashResource
    ? cardActionLabel(trashResource)
    : scored && plays.length
    ? direct ? 'Use' : 'More'
    : plays.some((a) => menu.cards.has(a))
    ? 'Use'
    : ''
  const angle = i === undefined ? 0 : (i - (our.hand.length - 1) / 2) * Math.min(3, 22 / our.hand.length)
  const stats = cardStats(f, {
    strength: i === undefined && (f.rezzed || cards[f.id ?? '']?.side === 'runner'),
    unrezzed: !f.rezzed && !!art && cards[f.id!].type !== 'agenda' && (f.facedown || !canRez) &&
      v.servers.some((s) => s.ice.includes(f) || s.root.includes(f)),
    hosted: true,
  })
  const hint = direct
    ? (direct.clickCost ? direct.clickCost + (direct.clickCost === 1 ? ' click. ' : ' clicks. ') : '') + 'Shift-click to inspect'
    : plays.length ? 'Show card actions' : undefined
  const scoreHint = scored && direct ? (selectable ? 'Select' : text(direct.label)) + ' · Shift-click to inspect' : undefined
  const breakHint = partial ? title(f) + ' · ' + text(chip) + ' · Selected subroutines only'
    : breakAll && !taught && plays.some(a => (a.breakQuote?.eligible.length ?? 0) > 1) ? 'Break all · Select individual subroutines in the encounter panel' : undefined
  const trashHint = trashResource && text(resourceTrashLabel(trashResource, f)) + ' · Review before paying'
  const advanceHint = advanceOrRez && direct?.kind === 'advance' ? 'Advance facedown · Inspect for Rez' : undefined
  const actionHint = destinationHint ?? (direct && install?.hint) ?? scoreHint ?? breakHint ?? trashHint ?? advanceHint
  return (
    <span
      className={'cardWrap' + (f.uid === chosen?.uid ? ' picked' : '')}
      data-preview={art ?? (stats.length ? '' : undefined)}
      data-action-note={actionHint}
      style={
        i !== undefined
          ? ({ '--angle': angle + 'deg', '--rise': Math.abs(angle) ** 2 * 0.21 + 'px' } as CSSProperties)
          : undefined
      }
    >
      <button
        data-uid={f.uid}
        {...control(dest ? undefined : direct)}
        {...here((!zone || fromPile) && guide?.card === f.uid)}
        title={actionHint || activationLabel}
        aria-haspopup={direct && install?.dialog ? 'dialog' : undefined}
        aria-label={
          (partial && breakHint) || activationLabel || trashHint ||
          (direct ? (dest || breakAll || scored ? title(f) + ' · ' + text(direct.label) : text(direct.label)) : title(f))
        }
        aria-description={[...stats.map(s => s.description), destinationHint || install?.hint || advanceHint, hint].filter(Boolean).join('. ') || undefined}
        aria-pressed={f.uid === chosen?.uid}
        draggable={canDrag}
        onDragStart={(e) => {
          e.dataTransfer.setData('text/plain', f.uid)
          setDrag(f.uid)
          select(f)
        }}
        onDragEnd={() => setDrag('')}
        className={
          'face ' +
          (plays.length && !destinationHint ? 'available ' : '') +
          (f.uid === v.run?.ice && (v.run.phase === 'approach-ice' || v.run.phase === 'encounter-ice') ? 'encounter ' : '') +
          (f.uid === chosen?.uid ? 'lit' : '')
        }
        onClick={(e) => {
          e.stopPropagation()
          // The install target and first advance can occupy the same
          // pixel. Never carry a burst of advances into Score or Rez.
          const advance = direct?.kind === 'advance' && !e.shiftKey && !e.ctrlKey
          const previous = lastClick.current
          const repeat = previous?.uid === f.uid ? previous.advance : f.installedThisTurn
          const placing = inHand && canDrag && !direct && !chosen
          if (e.detail > 1 && !placing && !(advance && repeat)) return
          lastClick.current = { uid: f.uid, advance }
          if (direct && !e.shiftKey && !e.ctrlKey) {
            if (direct === partial) controls.breakSelected(direct)
            else pressed(direct.key)
          } else if (zone && (e.shiftKey || e.ctrlKey || (!fromPile && !plays.length && !f.hosted?.length)))
            inspect({ ...zone, detail: f })
          else if (chosen?.uid === f.uid) cancel()
          else select(f)
        }}
        onContextMenu={(e) => {
          e.preventDefault()
          if (zone) inspect({ ...zone, detail: f })
          else select(f)
        }}
      >
        {art ? (
          <img className="cardart" data-facedown={f.facedown || undefined} key={art} draggable={false} src={art} decoding="async" alt="" />
        ) : (
          <div className="cardback">
            <Mark />
          </div>
        )}
        {fromPile && <span className="pileTitle">{title(f)}</span>}
        {scoreRow && <strong className="scoreName">{title(f)}</strong>}
        {chip && actionable && !dest && chosen?.uid !== f.uid && (
          <span data-trash={!!trashResource || partial && breakPrice(partial.breakQuote, count) === 'Trash' || undefined}
            className={activation || breakAll || partial || trashResource || advanceOrRez || only?.clickCost || selectable?.installCost != null ? 'cardChip activation' : 'cardChip'}>
            {only?.clickCost && only.clickCost > 1
              ? <>{only.clickCost}<Glyph name="diamond" /> </>
              : activation && <><Glyph name="diamond" /> </>}
            {chip}{!direct && !scored && <> <Glyph name="launch" /></>}
          </span>
        )}
        {v.pickProgress?.picked.includes(f.uid) && <span className="cardChip"><Glyph name="check" /> Chosen</span>}
        <CardTokens stats={stats} />
      </button>
      {!scoreRow && (direct || canAdvance || canRez || fromPile || (zone && plays.length > 0)) && (art || stats.length > 0) && (
        <button
          className="peek"
          aria-label={'Inspect ' + title(f)}
          title={advanceOrRez ? 'Inspect · Advance or Rez' : 'Inspect without playing'}
          onClick={(e) => {
            e.stopPropagation()
            if (zone) return inspect({ ...zone, detail: f })
            select(f)
            if (taught?.card === f.uid || chosen?.uid === f.uid) open('detail')
          }}
        >
          <Glyph name="info" />
        </button>
      )}
    </span>
  )
}

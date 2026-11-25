import type { CSSProperties } from 'react'
import { clickAbility, isCardPick } from './board.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face } from '../../types.ts'
import { Mark, title } from '../shared.tsx'
import { faceArt, here, spec } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'

type Props = {
  controls: BoardControls
  face: Face
  handIndex?: number
  destination?: Action
}

export function BoardCard({ controls, face: f, handIndex: i, destination: dest }: Props) {
  const {
    v, actions, menu, chosen, zone, quick, highlight, guide, taught, control,
    pressed, select, cancel, inspect, open, setTarget, setDrag,
  } = controls
  const our = v[v.side]
  const art = faceArt(f)
  const fromPile = zone?.discard && menu.piles[zone.discard].has(f)
  const plays = zone?.discard && !fromPile ? [] : actions.filter((a) => a.card === f.uid && !a.secondary)
  // Lesson filtering mustn't turn a normal two-step choice into an instant play.
  const only =
    plays.length === 1 &&
    (!taught || !v.actions.some((a) => a !== taught && a.card === f.uid && !a.secondary))
      ? plays[0]
      : undefined
  const selectable = only && isCardPick(only) ? only : undefined
  const inHand = i !== undefined || (!!zone && our.hand.includes(f))
  const actionable = !zone || fromPile || inHand || !!selectable
  const activation =
    quick && only?.kind === 'ability' && i === undefined && !zone && !dest && chosen?.uid !== f.uid
      ? clickAbility(v, only, spec(f)?.text ?? '')
      : undefined
  const activationLabel =
    activation && only
      ? title(f) + ' · ' + only.label.replace(/^Spend 1 click to /, '') + ' · 1 click'
      : undefined
  const instant =
    only &&
    (((inHand || fromPile) && only.kind === 'play' && !only.server) ||
      ['rez', 'score', 'advance'].includes(only.kind))
      ? only
      : undefined
  const breaks = quick ? plays.filter((a) => a.dynamic === 'auto-pump-and-break') : []
  const breakAll = breaks.length === 1 ? breaks[0] : undefined
  const direct =
    actionable && v.phase !== 'access' && chosen?.uid !== f.uid
      ? dest || selectable || breakAll || (activation ? only : quick ? instant : undefined)
      : undefined
  const canDrag = i !== undefined && plays.some((a) => a.kind === 'play')
  const chip = selectable
    ? v.prompt === 'Choose the next card to access' ? 'Access' : selectable.installCost != null ? 'Install ' + selectable.installCost + '₡' : 'Select'
    : breakAll
    ? 'Break · ' + breakAll.label.split(' · ').at(-1)!.replace(' cr', '₡')
    : activation
    ? '◆ ' + activation
    : instant && quick
    ? instant.kind === 'score'
      ? 'Score'
      : instant.label.split(' ')[0] +
        (instant.label.includes(' · ') ? ' ' + instant.label.split(' · ').at(-1)!.replace(' cr', '₡') : '')
    : (inHand || fromPile) && plays.some((a) => a.kind === 'play')
    ? plays.some((a) => a.server)
      ? 'Place ↗'
      : 'Play ↗'
    : plays.some((a) => a.kind === 'score')
    ? 'Score ↗'
    : plays.some((a) => a.kind === 'rez')
    ? 'Rez ↗'
    : plays.some((a) => a.kind === 'advance')
    ? 'Advance ↗'
    : plays.some((a) => menu.cards.has(a))
    ? 'Use ↗'
    : ''
  const angle = i === undefined ? 0 : (i - (our.hand.length - 1) / 2) * Math.min(3, 22 / our.hand.length)
  const counters = Object.entries(f.counters || {}).filter(([, n]) => n)
  return (
    <span className={'cardWrap' + (f.uid === chosen?.uid ? ' picked' : '')} data-preview={art}>
      <button
        data-uid={f.uid}
        {...control(dest ? undefined : direct)}
        {...here((!zone || fromPile) && guide?.card === f.uid)}
        title={activationLabel}
        aria-label={
          activationLabel ||
          (direct ? (dest || breakAll ? title(f) + ' · ' + direct.label : direct.label) : title(f))
        }
        aria-description={
          direct
            ? (direct.clickCost ? direct.clickCost + ' clicks. ' : '') + 'Shift-click to inspect'
            : plays.length ? 'Show card actions' : undefined
        }
        aria-pressed={f.uid === chosen?.uid}
        draggable={canDrag}
        onDragStart={(e) => {
          e.dataTransfer.setData('text/plain', f.uid)
          setDrag(f.uid)
          select(f)
        }}
        onDragEnd={() => {
          setDrag('')
          setTarget('')
        }}
        className={
          'face ' +
          (plays.length ? 'available ' : '') +
          (highlight === f.uid ? 'aimedCard ' : '') +
          (f.uid === v.run?.ice ? 'encounter ' : '') +
          (f.uid === chosen?.uid ? 'lit' : '')
        }
        style={
          i !== undefined
            ? ({ '--angle': angle + 'deg', '--rise': Math.abs(angle) ** 2 * 0.21 + 'px' } as CSSProperties)
            : undefined
        }
        onClick={(e) => {
          e.stopPropagation()
          if (e.detail > 1) return
          if (direct && !e.shiftKey && !e.ctrlKey) pressed(direct.key)
          else if (zone && (e.shiftKey || e.ctrlKey || (!fromPile && !plays.length && !f.hosted?.length)))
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
          <img className="cardart" key={art} draggable={false} src={art} decoding="async" alt="" />
        ) : (
          <div className="cardback">
            <Mark />
          </div>
        )}
        {fromPile && <span className="pileTitle">{title(f)}</span>}
        {chip && actionable && !dest && chosen?.uid !== f.uid && (
          <span className={activation || only?.clickCost || selectable?.installCost != null ? 'cardChip activation' : 'cardChip'}>
            {only?.clickCost && only.clickCost > 1 ? only.clickCost + '◆ ' : ''}{chip}
          </span>
        )}
        {v.pickProgress?.picked.includes(f.uid) && <span className="cardChip">✓ Chosen</span>}
        <div className="tokens">
          {f.strength !== undefined &&
            i === undefined &&
            (f.rezzed || (spec(f) && cards[f.id!].side === 'runner')) && (
              <b className="str" title="Current strength">
                {f.strength}
              </b>
            )}
          {!f.rezzed &&
            art &&
            !chip.startsWith('Rez') &&
            v.servers.some((s) => s.ice.includes(f) || s.root.includes(f)) && <b title="Unrezzed">◌</b>}
          {counters.map(([k, n]) => (
            <b title={k} key={k + '-' + n}>
              {k === 'advancement'
                ? '◆'
                : k === 'credit'
                ? '₡'
                : k === 'virus'
                ? 'V'
                : k === 'power'
                ? 'P'
                : '●'}
              {n}
            </b>
          ))}
          {!!f.hosted?.length && <b title="Hosted">+{f.hosted.length}</b>}
        </div>
      </button>
      {(direct || fromPile || (zone && plays.length > 0)) && (art || counters.length > 0 || !!f.hosted?.length) && (
        <button
          className="peek"
          aria-label={'Inspect ' + title(f)}
          title="Inspect without playing"
          onClick={(e) => {
            e.stopPropagation()
            if (zone) return inspect({ ...zone, detail: f })
            select(f)
            if (taught?.card === f.uid) open('detail')
          }}
        >
          ⓘ
        </button>
      )}
    </span>
  )
}

import { cardLabel } from '../cards/names.ts'
import { CopyBadge } from '../cards/CopyBadge.tsx'
import { catalogKey } from '../i18n/messages.ts'
import { display as displayText } from '../i18n/slots.ts'
import { memo, type CSSProperties } from 'react'
import { msg } from '../../engine/messages.ts'
import { cards } from '../../catalog.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useFaceArt } from './presentation.ts'
import { cardStats, readingFace } from '../cards/cardStats.ts'
import type { CardTileProps } from './BoardCard.tsx'
import { sameJSON } from '../../engine/playbackDelta.ts'
import { CardTokens, StatGlyph } from '../cards/CardTokens.tsx'
import { AbilityNotches, abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { Sleeve } from '../cards/Sleeve.tsx'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { AgendaValue } from './OpenHand.tsx'
import './facedown.css'

// Wire snapshots re-create even unchanged faces. Compare only the small,
// plain display record, never entire views, callbacks or legal action lists.
export const CardTile = memo(function CardTile({ display, events, peekMouse, badge, hosted, quickMenuPanel }: CardTileProps) {
  const {
    f, owner, back, hand, angle, kept, stack, scoreRow, hostCaption, copyNumber, identify, fromPile, fromHost,
    picked, staged, blocked, review, counters, credits, dragHint, choiceNote, replace, agenda, committed,
    unrezzed, group, inZone, quote, rigDrop, programDrop, runHint, description, pay, intent, selectedCount, button,
  } = display
  const language = useLanguage()
  const { title, t, translate, text: spoken } = language
  const faceArt = useFaceArt()
  const art = faceArt(f)
  const card = cards[f.id ?? '']
  const stats = cardStats(f, {
    strength: !hand && (f.rezzed || card?.side === 'runner'),
    unrezzed: !!art && unrezzed,
    hosted: fromHost, language,
  })
  const actionHint = pay ? t('Use {0}₡', { 0: pay.amount }) + ' · ' + (pay.full ? t('Choose credit sources') : t('Spend one more'))
    : staged ? t('Deselect') : blocked ? t('Deselect another card first') : picked ? t('Back to board')
    : runHint ?? (intent && spoken(translate(intent.noteMessage)))
  const seen = stats.find(s => s.kind === 'seen')?.description
  const print = readingFace(f)
  const name = cardLabel(title(print))
  const copy = copyNumber ? translate(msg('Copy #{0}', copyNumber)) : undefined
  const limitNote = abilityLimitNote(f, t)
  const replaceHint = replace && t('Drag onto a program to review replacing it')
  const note = [copy, actionHint, dragHint && t(catalogKey(dragHint)), replaceHint, choiceNote].filter(Boolean).join(' · ')
  const label = !actionHint ? name : actionHint.includes(name) ? actionHint : name + ' · ' + actionHint
  return (
    <span
      className={'cardWrap' + (picked ? ' picked' : '')}
      data-choice-end={group && !inZone ? group : undefined}
      data-preview={art ?? (seen ? faceArt(print) : stats.length || group ? '' : undefined)}
      data-seen={seen}
      data-system={card?.set === 'heist' || undefined}
      data-action-note={note || undefined}
      data-limit-note={limitNote}
      data-rig-stack={stack}
      data-rig-host={quote?.uid}
      data-program-drop={!quote && !!programDrop || undefined}
      data-root-host={display.rootHost}
      data-drop={rigDrop ?? display.rootDrop}
      data-drop-label={display.rootDrop ? actionHint : undefined}
      data-alternatives={intent?.alternatives || undefined}
      style={
        hand
          ? ({ '--angle': angle + 'deg', '--rise': Math.abs(angle) ** 2 * 0.21 + 'px' } as CSSProperties)
          : undefined
      }
    >
      {quote && <span aria-hidden="true" className="rigDropLabel">{richText(translate(msg('Host · {0}₡', quote.cost)))}</span>}
      {!quote && programDrop && <span aria-hidden="true" className="programTarget" data-drop={programDrop}
        data-program-target={f.uid} data-drop-label={t('Replace {0}…', { 0: displayText(name + (copyNumber ? ' #' + copyNumber : '')) })} />}
      <button
        data-uid={f.uid}
        data-suppressed={f.suppressed?.source}
        {...button}
        aria-label={copy ? label + ' · ' + copy : label}
        aria-description={[hostCaption, choiceNote, limitNote, ...stats.map(s => s.description),
          kept && t('Stays on redraw'), intent && t('Shift-click to inspect'), description].filter(Boolean).join('. ') || undefined}
        aria-pressed={picked || staged}
        data-paying={!!pay || undefined}
        data-staged={staged || undefined}
        data-blocked={blocked || undefined}
        onClick={events.click}
        onContextMenu={events.inspectCard}
        onKeyDown={events.keyDown}
      >
        {art ? (
          <img className="cardart" data-facedown={f.facedown || undefined} key={art} draggable={false} src={art} decoding="async" alt="" />
        ) : (
          <Sleeve side={owner} back={back} />
        )}
        {!inZone && !stack && !scoreRow && <span className="cardShade" aria-hidden="true" />}
        {fromPile && <span className="pileTitle">{name}</span>}
        {kept && <span className="cardChip keptCard" aria-hidden="true">{t('Stays')}</span>}
        {copyNumber && hostCaption === undefined && <span className="rigCopy" data-identify={identify || undefined} aria-hidden="true">#{copyNumber}</span>}
        {agenda && <AgendaValue face={f} />}
        {scoreRow && <strong className="scoreName">{name}</strong>}
        {hostCaption !== undefined && <CopyBadge copy={copyNumber} />}
        {hostCaption !== undefined && <span className="hostCaption">
          <strong>{name}</strong>
          <small data-host-state={f.hostedState}>{hostCaption}</small>
        </span>}
        {pay && <span className="cardChip activation" aria-hidden="true">
          {richText(pay.amount + '₡')} {pay.full ? pay.amount > 0 && <Glyph name="check" /> : '+'}
        </span>}
        {!pay && intent?.badgeMessage && !blocked && (
          <span className="cardChip activation" data-menu={review || undefined} data-trash={intent.trash || undefined}>
            {intent.clicks && <>{intent.clicks > 1 && intent.clicks}<Glyph name="click" /> </>}
            {staged ? <><Glyph name="check" /> {t('Chosen')}</> : counters ? <>
              {selectedCount ? translate(msg('Break {0}', selectedCount)) : t('Break all')}
              <span className="breakChipPrice">
                {!!credits && credits + '₡ + '}{counters.count}<StatGlyph kind={counters.type} />
              </span>
            </> : translate(intent.badgeMessage)}
            {intent.spend && <span className="breakChipPrice">−{intent.spend.count}<StatGlyph kind={intent.spend.type} /></span>}
            {review && <>&nbsp;<Glyph name="launch" /></>}
          </span>
        )}
        {committed && <span className="cardChip"><Glyph name="check" /> {t('Chosen')}</span>}
        <CardTokens stats={seen ? stats.filter(s => s.kind !== 'seen') : stats} />
        {limitNote && <AbilityNotches face={f} />}
      </button>
      {quickMenuPanel}
      {badge}
      {hosted}
      {(seen || (pay || intent || picked) && (art || stats.length > 0)) && (
        <button
          className={seen ? 'seenBadge' : 'peek'}
          aria-label={t('Inspect') + ' ' + name + (copy ? ' · ' + copy : '')}
          aria-description={seen}
          title={seen ? undefined : picked ? t('Read card') : intent?.partial ? t('Review selected breaks') : t('Inspect without playing')}
          onPointerDown={e => { peekMouse.current = e.pointerType === 'mouse' }}
          onClick={e => events.peek(e, !!seen)}
          onContextMenu={events.inspectCard}
        >
          {seen ? <><StatGlyph kind="seen" /><span>{t('Seen')}</span></> : <Glyph name="info" />}
        </button>
      )}
    </span>
  )
}, (a, b) => a.events === b.events && a.peekMouse === b.peekMouse &&
  a.badge === b.badge && a.hosted === b.hosted && a.quickMenuPanel === b.quickMenuPanel && sameJSON(a.display, b.display))

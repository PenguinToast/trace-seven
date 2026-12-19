import { visibleLimit } from '../disabled.ts'
import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import type { Face } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { ChoiceTile, useFullArt } from '../cards/ChoiceTile.tsx'
import { Details, Modal } from '../shared.tsx'
import { cards } from '../../catalog.ts'
import { missingKeeps } from '../../story/keep.ts'
import { rigCopies } from './choiceLabels.ts'
import { breakerAdvice, discardAdvice, lessonAdvice } from './discardAdvice.ts'
import { displayKeywords } from './keywordText.tsx'
import { useFaceArt, here } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './turnDiscard.css'

// Marks are local to this decision. Only confirmation sends a move.
export function DiscardHand({ controls }: { controls: BoardControls }) {
  const language = useLanguage()
  const { title, t, translate } = language
  const faceArt = useFaceArt()
  const { v, pressed, disabled } = controls
  const { end, count, choices, coachingDeck, required } = controls.discard!
  const corp = v.side === 'corp'
  const hand = v[v.side].hand
  const copies = rigCopies(hand)
  const spread = useFullArt(hand.length)
  const available = new Set(end ? hand.map(f => f.uid) : choices.map(a => a.card!))
  const keep = available.size - count
  const locked = hand.length - available.size
  const [marked, mark] = useState<string[]>(() => keep ? [] : [...available])
  const missing = required ? missingKeeps(hand, marked, required) : []
  const advice = required ? undefined : discardAdvice(v, coachingDeck, available, count, marked)
  const hint = required ? lessonAdvice(required, missing, language) : advice && breakerAdvice(advice.lost, language)
  const [detail, inspect] = useState<Face>()
  const left = count - marked.length
  const ready = !left && !missing.length
  const guided = !!required && !controls.chosen
  const command = end ? msg('Discard & end turn') : msg('Discard {0}', count + locked)
  const label = left > 0 ? msg(marked.length ? 'Select {0} more' : 'Select {0}', left)
    : left < 0 ? msg('Deselect {0}', Math.abs(left)) : command
  const confirm = () => {
    const a = end ? choices[0] : choices.find(a => a.card === marked[0])
    if (a && ready) pressed(a.key, false, { discards: marked })
  }
  const tray = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    if (!required) tray.current?.scrollIntoView({ block: 'nearest' })
  }, [language.locale])

  return (
    <section ref={tray} className="discardHand" aria-label={t('End of turn discard')} tabIndex={-1}
      {...here(guided && !ready)}>
      <div className="discardBar">
        <div>
          <strong>{t('Discard')} {count}{locked ? ' ' + t('more') : ''} {t('from')} {corp ? t('HQ') : t('grip')}</strong>
          <small>{t('Keep')} {keep} · {corp ? t('Facedown to Archives') : t('Faceup to heap')}</small>
        </div>
        <button className="bare resetDiscards" aria-label={t('Clear discard selection')} title={t('Clear selection (Esc)')}
          disabled={disabled || visibleLimit(!keep || !marked.length, 'selection')} onClick={() => mark([])}><Glyph name="retry" /></button>
        <button className="commitDiscards" data-shortcut="end"
          {...here(guided && ready)} disabled={disabled || visibleLimit(!ready, 'selection')} onClick={confirm}>
          <span aria-live="polite" data-ready={translate(command)}><span>{translate(label)}</span></span>
        </button>
      </div>
      {hint && <div className="discardAdvice" role="status" data-warning={!!missing.length || advice?.warning || undefined}>
        {displayKeywords(hint, undefined, language)}
      </div>}
      <div className="discardScroll">
        <div ref={spread} className="discardSpread" style={{ '--hand-count': hand.length } as CSSProperties}>
          {hand.map((face, i) => {
            const uid = face.uid
            const fixed = !available.has(uid)
            const selected = fixed || marked.includes(uid)
            const name = title(face)
            const copy = copies.get(uid)
            const toggle = () => {
              if (fixed || !keep || disabled) return
              mark(ids => ids.includes(uid) ? ids.filter(id => id !== uid) : count === 1 ? [uid] : [...ids, uid])
            }
            return (
              <ChoiceTile key={uid} discard destructive face={face} art={faceArt(face)} title={name}
                copy={copy} inspect={() => inspect(face)} marked={fixed ? <Glyph name="lock" /> : selected}
                button={{
                  'aria-pressed': selected, 'aria-disabled': disabled || visibleLimit(fixed || !keep, 'selection'),
                  'aria-label': t(fixed ? 'Chosen' : 'Discard') + ' ' + name + (copy ? ' #' + copy : '') +
                    ' · ' + t('card') + ' ' + (i + 1),
                  onClick: toggle,
                }} />
            )
          })}
        </div>
      </div>
      {detail && <Modal close={() => inspect(undefined)} wide><Details card={cards[detail.id!]} face={detail} /></Modal>}
    </section>
  )
}

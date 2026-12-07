import { useLanguage } from '../i18n/language.tsx'
import { Select } from '../Select.tsx'
import { useMemo, useState, type CSSProperties, type ReactNode } from 'react'
import type { Action, Side, TraceBid } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { Details, Modal, richText } from '../shared.tsx'
import { Glyph } from '../icons.tsx'
import { keywordText } from './keywordText.tsx'
import { traceOffers } from './traceBids.ts'
import type { BoardControls } from './useTableControls.ts'
import './tracePanel.css'

function Strength({ side, base, spent = 0, preview, scale, target }: {
  side: Side; base: number; spent?: number; preview: boolean; scale: number; target?: number
}) {
  const { t } = useLanguage()
  const pct = (n: number) => 100 * n / scale + '%'
  return <div className={'traceStrength ' + side}>
    <div>
      <span>{keywordText(side === 'corp' ? 'Corp trace' : 'Runner link')}</span>
      <span>{base} + {spent}{preview && ' ' + t('· Preview')}</span>
      <strong>{base + spent}</strong>
    </div>
    <div className="traceMeter" aria-hidden="true" style={{ '--cell': pct(1) } as CSSProperties}>
      <i style={{ width: pct(base) }} />
      <i data-proposed={preview || undefined} style={{ width: pct(spent) }} />
      {scale <= 16 && <span />}
      {target !== undefined && <b style={{ left: pct(target) }} />}
    </div>
  </div>
}

export function TracePanel({ bid, actions, board, sub, log }: {
  bid: TraceBid; actions: Action[]; board: BoardControls; sub?: number; log: ReactNode
}) {
  const { t, phrase, card: localize } = useLanguage()
  const { pressed, disabled, control } = board
  const { spends, match, zero, needed } = useMemo(() => traceOffers(bid, actions), [bid, actions])
  const [custom, showCustom] = useState(false)
  const [selected, select] = useState<number>()
  const [hover, preview] = useState<number>()
  const [detail, inspect] = useState(false)
  const card = cards[bid.id]
  const corp = bid.corp === undefined
  const adjust = corp || custom
  const offer = spends.find(a => a.mode === (adjust ? selected : hover)) ?? match ?? zero
  const amount = offer?.mode ?? 0
  const index = offer ? spends.indexOf(offer) : -1
  const max = spends.at(-1)?.mode ?? 0
  const trace = bid.base + (bid.corp ?? amount)
  const link = bid.link + (corp ? 0 : amount)
  // Keep both scales aligned, even for large credit pools.
  const scale = Math.max(8, trace, link, Math.min(16, (corp ? bid.base : bid.link) + max))
  const verdict = corp
    ? trace <= link ? 'Runner can evade for free' : 'Runner needs ' + (trace - link) + '₡ to tie'
    : link === trace ? 'Tie · Runner evades' : link > trace ? 'Runner evades'
    : 'Trace succeeds · ' + needed + '₡ to tie'
  function quick(a: NonNullable<typeof offer>, label: string) {
    return <button {...control(a)} className={a === match ? 'primary' : undefined}
      onClick={() => pressed(a.key)}
      onFocus={() => preview(a.mode)} onBlur={() => preview(undefined)}
      onPointerEnter={e => { if (e.pointerType === 'mouse') preview(a.mode) }}
      onPointerLeave={() => preview(undefined)}>
      {richText(label + ' · ' + a.mode + '₡')}
    </button>
  }
  return <section className="traceBid" data-trace-uid={bid.uid} aria-label={t('Trace')}>
    <header>
      <button className="bare" data-preview={card.art} aria-haspopup="dialog" onClick={() => inspect(true)}>
        {localize(card).title}{sub !== undefined && ' · #' + sub} <Glyph name="launch" />
      </button>
      <span>{offer ? corp ? t('Boost trace') : t('Boost link') : corp ? t('Corp bid') : t('Runner bid')}</span>
      {log}
    </header>
    <div className="traceRisk">{t('If successful ·')} {keywordText(bid.consequence)}</div>
    <Strength side="corp" base={bid.base} spent={bid.corp ?? amount} preview={corp && !!offer} scale={scale} />
    <Strength side="runner" base={bid.link} spent={corp ? 0 : amount} preview={!corp && !!offer} scale={scale} target={trace} />
    {offer && <fieldset disabled={disabled}>
      <div className="traceVerdict" aria-live="polite">
        <strong>{richText(t(verdict))}</strong>
        <span>{richText(t(!corp && needed > max ? max + '₡ available' : (max - amount) + '₡ left'))}</span>
      </div>
      {adjust ? <>
        {spends.length > 1 && <div className="traceStep">
          <button aria-label={t('Spend one less')} disabled={!index} onClick={() => select(spends[index - 1].mode)}>−</button>
          <Select aria-label={t('Credits to spend')} value={amount} onChange={e => select(+e.target.value)}>
            {spends.map(a => <option key={a.key} value={a.mode}>{a.mode}₡</option>)}
          </Select>
          <button aria-label={t('Spend one more')} disabled={amount === max} onClick={() => select(spends[index + 1].mode)}>+</button>
        </div>}
        <div className="tracePair">
          {!corp && <button className="bare" onClick={() => showCustom(false)}>{t('Back')}</button>}
          <button className="primary" {...control(offer)} onClick={() => pressed(offer.key)}>
            {richText(t((corp ? 'Trace ' + trace : 'Link ' + link) + ' · Spend ' + amount + '₡'))}
          </button>
        </div>
      </> : <>
        <div className="tracePair">
          {zero && zero !== match && quick(zero, t('Accept trace'))}
          {match && quick(match, link > trace && needed === 0 ? t('Evade') : phrase('Match', 'Match trace strength'))}
        </div>
        {spends.some(a => a !== zero && a !== match) &&
          <button className="bare" onClick={() => { preview(undefined); showCustom(true) }}>{t('Other amount…')}</button>}
      </>}
    </fieldset>}
    {detail && <Modal wide close={() => inspect(false)}><Details card={card} /></Modal>}
  </section>
}

import { useEffect, useState, type CSSProperties } from 'react'
import type { Face } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { cardReveal } from './cardFlight.ts'
import { pileName } from './piles.ts'
import { useFaceArt } from './presentation.ts'
import type { PublicPileBatch } from './publicPileBatches.ts'
import './publicPool.css'

const labels = {
  aside: 'Set aside faceup',
  discard: 'Trashed',
  removed: 'Removed from game',
  reveal: 'Revealed',
} as const

type Named = { named?: readonly (string | undefined)[] }
export function PoolTitle({ batch, page, named }: Named & { batch: PublicPileBatch; page?: string }) {
  const { t, title } = useLanguage()
  const art = useFaceArt()
  const source = batch.source && !named?.includes(batch.source.id)
    ? { id: batch.source.id, face: batch.source.face, uid: 'public-source' } : undefined
  const src = source && art(source)
  return <div className="poolTitle" data-destination={batch.destination}>
    {src && <img className="poolSource" src={src} alt="" />}
    <div className="poolHeading">
      {source && <div className="poolName">{title(source)}</div>}
      <div className="poolMeta">
        <span>{t(labels[batch.destination])} · {batch.ids.length}</span>
        {batch.destination !== 'reveal' && <span className="poolRoute">
          {t(pileName(batch.side, batch.fromAside ? 'aside' : 'deck'))}
          {batch.destination === 'discard' && <><Glyph name="arrow" />{t(pileName(batch.side, 'discard'))}</>}
        </span>}
      </div>
    </div>
    {page && <span className="poolPage">{page}</span>}
  </div>
}

function PoolItems({ ids, inspect }: { ids: readonly string[]; inspect?: (face: Face) => void }) {
  const { title, t } = useLanguage()
  const art = useFaceArt()
  return <div className="poolItems">{ids.map((id, index) => {
    // Anonymous printings. No hand handles, activation targets or draft state.
    const face = { id, uid: 'public-' + index }
    const src = art(face), name = title(face)
    const contents = <>{src && <img src={src} alt="" />}<span>{name}</span></>
    const style = { '--index': Math.min(index, 5) } as CSSProperties
    return inspect ? <button key={index} className="poolItem bare" style={style} data-preview={src}
      aria-label={t('Inspect') + ' ' + name} onClick={() => inspect(face)}>{contents}</button>
      : <div key={index} className="poolItem" style={style}>{contents}</div>
  })}</div>
}

export function PickPublic({ batches, inspect, named }: Named & { batches: PublicPileBatch[]; inspect: (face: Face) => void }) {
  return <div className="pickPublic">
    {batches.map((batch, i) => <section key={i} data-destination={batch.destination}>
      <PoolTitle batch={batch} named={named} />
      <PoolItems ids={batch.ids} inspect={inspect} />
    </section>)}
  </div>
}

// The grid cell follows the board on resize. No viewport measurements,
// scroll handlers or per-frame React updates. Mount only the current page.
const pageSize = 6
export function PublicPool({ batches, play, inPicker }: { batches: PublicPileBatch[]; play: boolean; inPicker: boolean }) {
  // "View board" should not start another reveal behind the chooser.
  const [index, setIndex] = useState(inPicker ? batches.length : 0)
  const [offset, setOffset] = useState(0)
  const batch = batches[index]
  useEffect(() => {
    if (!batch) return
    const abort = new AbortController()
    const dismiss = () => { setOffset(0); setIndex(batches.length) }
    for (const event of ['pointerdown', 'keydown', 'wheel']) {
      window.addEventListener(event, dismiss, { capture: true, passive: true, signal: abort.signal })
    }
    return () => abort.abort()
  }, [batches, batch])
  if (!batch) return null
  const ids = batch.ids.slice(offset, offset + pageSize)
  const end = offset + ids.length
  const page = batch.ids.length > pageSize ? (offset + 1) + '–' + end : undefined
  // Match the play spotlight for a lone card, including its 250 ms exit.
  const span = ids.length === 1 ? cardReveal.release + 250 : 930 + 190 * ids.length
  return <div className="publicPool" data-play={play || undefined} role="status">
    <section key={index + '/' + offset} data-destination={batch.destination} data-count={ids.length}
      style={{ '--count': ids.length, '--pool-span': span + 'ms' } as CSSProperties}
      onAnimationEnd={e => {
        if (e.target !== e.currentTarget) return
        if (end < batch.ids.length) setOffset(end)
        else { setOffset(0); setIndex(index + 1) }
      }}>
      <PoolTitle batch={batch} page={page} />
      <PoolItems ids={ids} />
    </section>
  </div>
}

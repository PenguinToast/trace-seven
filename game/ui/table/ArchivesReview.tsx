import { useMemo, useState, type CSSProperties } from 'react'
import { createPortal } from 'react-dom'
import { cards } from '../../catalog.ts'
import type { Face, View } from '../../types.ts'
import { cardLabel } from '../cards/names.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { Details, Modal } from '../shared.tsx'
import { useFaceArt } from './presentation.ts'
import { latestArchivesFlips } from './zoneMoves.ts'
import './archivesReview.css'

// Read the printings at the breach. They may have since left Archives.
// Numbers refer to positions in this receipt, never current access offers.
export function ArchivesReview({ faces, close }: { faces: Face[]; close: () => void }) {
  const { title, t } = useLanguage()
  const art = useFaceArt()
  const [detail, inspect] = useState<Face>()
  const label = t('Archives') + ' · ' + t('Faceup') + ' +' + faces.length
  // Both the picker heading and the run target can open this dialog.
  // Portals still bubble through React. Reading a card cannot start a run.
  return createPortal(<div onClick={e => e.stopPropagation()}>
    <Modal wide={faces.length > 3} close={close} label={label}>
      <section className="archivesReview">
        <h2>{label}</h2>
        <ol style={{ '--columns': Math.ceil(faces.length / Math.ceil(faces.length / 6)) } as CSSProperties}>
          {faces.map((face, i) => {
            const name = cardLabel(title(face))
            const src = art(face)
            return <li key={face.uid}>
              <button className="bare" data-archives-copy={face.uid} data-preview={src}
                aria-label={t('Inspect') + ' · ' + (i + 1) + ' · ' + name} aria-haspopup="dialog"
                onClick={() => inspect(face)}>
                <img src={src} alt="" draggable={false} loading="lazy" />
                <span><b>{i + 1}</b> {name}</span>
              </button>
            </li>
          })}
        </ol>
      </section>
      {detail && <Modal wide close={() => inspect(undefined)} label={cardLabel(title(detail))}>
        <Details card={cards[detail.id!]} face={detail} />
      </Modal>}
    </Modal>
  </div>, document.body)
}

function ReceiptTab({ faces }: { faces: Face[] }) {
  const { t } = useLanguage()
  const [reading, read] = useState(false)
  const label = t('Archives') + ' · ' + t('Faceup') + ' +' + faces.length
  return <>
    <button className="bare archivesReceiptTab" data-archives-review title={label}
      aria-label={label} aria-haspopup="dialog"
      onClick={e => { e.stopPropagation(); read(true) }}>
      <Glyph name="watch" />+{faces.length}
    </button>
    {reading && <ArchivesReview faces={faces} close={() => read(false)} />}
  </>
}

export function ArchivesReceipt({ view }: { view: View }) {
  const faces = useMemo(() => latestArchivesFlips(view), [view])
  return faces?.length ? <ReceiptTab key={faces[0].uid} faces={faces} /> : null
}

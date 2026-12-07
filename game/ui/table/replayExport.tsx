import { useLanguage } from '../i18n/language.tsx'
import { useEffect, useState } from 'react'
import { canViewReplay, rival, type Brief, type ReplayResponse, type Tape } from '../../protocol.ts'
import { rpc } from '../client.ts'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Modal } from '../shared.tsx'
import { Perspectives } from './Perspectives.tsx'
import { downloadReplay, openReplay, type ReplayFile } from './replayFile.ts'

export async function fetchReplay(game: Brief, perspective: Tape['perspective']) {
  const compression = typeof DecompressionStream === 'function' ? 'gzip' : undefined
  const response = await rpc<ReplayResponse>('replay', { match: game.id, perspective, compression })
  const file = await openReplay(response)
  if (file.tape.branch !== game.branch || file.tape.perspective !== perspective) {
    throw Error('The replay changed. Open the match again.')
  }
  return file
}

export function ReplayDownloads({ tape, gzip }: ReplayFile) {
  const { t } = useLanguage()
  return <>
    <p>{t('Anyone with this file can see')} {tape.perspective === 'omni' ? t('both players’ private cards, decisions and deck order.')
      : 'the ' + sideName(tape.perspective) + '’s private cards and decisions.'}</p>
    <div className="replayDownloads">
      {gzip && <button title={t('Compressed JSON')} onClick={() => downloadReplay(tape, gzip)}>
        <Glyph name="download" /> {t('Download .json.gz')}
      </button>}
      <button onClick={() => downloadReplay(tape)}><Glyph name="download" /> {t('Download JSON')}</button>
    </div>
  </>
}

export function ExportReplay({ game, close }: { game: Brief; close: () => void }) {
  const { t: tr } = useLanguage()
  const [view, choose] = useState<Tape['perspective']>(game.side)
  const [result, ready] = useState<ReplayFile | string>()
  useEffect(() => {
    let current = true
    fetchReplay(game, view).then(
      file => { if (current) ready(file) },
      error => { if (current) ready(error.message) },
    )
    return () => { current = false }
  }, [view, game.id, game.branch])
  return <Modal label={tr("Export replay")} close={close}>
    <h2>{tr('Export replay')}</h2>
    {game.replayExpiresAt !== undefined && <p className="exportDeadline">{tr('Online copy expires')} {
      new Date(game.replayExpiresAt).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
    }.</p>}
    {canViewReplay(game, rival(game.side))
      ? <Perspectives value={view} bothSides={game.shared} disabled={false} choose={side => { ready(undefined); choose(side) }} />
      : <span><Glyph name="lock" /> {sideName(game.side)} {tr('view ·')} {game.heist
        ? tr('Prep replays keep the Corp’s defenses hidden.') : tr('Your opponent hasn’t shared their view.')}</span>}
    <div className="archiveDownloads">
      {!result ? <p role="status">{tr('Preparing replay…')}</p>
        : typeof result === 'string' ? <p role="alert">{result}</p>
        : <ReplayDownloads {...result} />}
    </div>
  </Modal>
}

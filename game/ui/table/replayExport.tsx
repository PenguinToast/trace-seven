import { display } from '../i18n/slots.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffect, useState } from 'react'
import { canViewReplay, rival, type Brief, type ReplayResponse, type Tape } from '../../protocol.ts'
import { rpc } from '../client.ts'
import { ReplayProblem } from '../ReleaseNotes.tsx'
import { Glyph } from '../icons.tsx'
import { sideName } from '../playerName.ts'
import { Modal } from '../shared.tsx'
import { Perspectives } from './Perspectives.tsx'
import { downloadReplay, openReplay, replayOptions, type ReplayFile } from './replayFile.ts'

export async function fetchReplay(game: Brief, perspective: Tape['perspective'], options?: { legacyMove?: number; stats?: boolean }) {
  const response = await rpc<ReplayResponse>('replay', { match: game.id, perspective, ...options, ...replayOptions })
  const file = await openReplay(response)
  if (file.tape.branch !== game.branch || file.tape.perspective !== perspective) {
    throw Error('The replay changed. Open the match again.')
  }
  return file
}

export function ReplayDownloads({ tape, gzip }: ReplayFile) {
  const { t } = useLanguage()
  return <>
    <p>{tape.perspective === 'omni'
      ? t('Anyone with this file can see both players’ private cards, decisions and deck order.')
      : t('Anyone with this file can see the {side}’s private cards and decisions.', { side: t(sideName(tape.perspective)) })}</p>
    <div className="replayDownloads">
      {gzip && <button title={t('Compressed JSON')} onClick={() => downloadReplay(tape, gzip)}>
        <Glyph name="download" /> {t('Download .json.gz')}
      </button>}
      <button onClick={() => downloadReplay(tape)}><Glyph name="download" /> {t('Download JSON')}</button>
    </div>
  </>
}

export function ExportReplay({ game, close }: { game: Brief; close: () => void }) {
  const { t: tr, locale } = useLanguage()
  const [view, choose] = useState<Tape['perspective']>(game.side)
  const [result, ready] = useState<ReplayFile | Error>()
  useEffect(() => {
    let current = true
    fetchReplay(game, view).then(
      file => { if (current) ready(file) },
      error => { if (current) ready(error) },
    )
    return () => { current = false }
  }, [view, game.id, game.branch])
  return <Modal label={tr("Export replay")} close={close}>
    <h2>{tr('Export replay')}</h2>
    {game.replayExpiresAt !== undefined && <p className="exportDeadline">{tr('Online copy expires {date}.', {
      date: display(new Date(game.replayExpiresAt).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' })),
    })}</p>}
    {canViewReplay(game, rival(game.side))
      ? <Perspectives value={view} bothSides={game.shared} disabled={false} choose={side => { ready(undefined); choose(side) }} />
      : <span><Glyph name="lock" /> {tr(`${sideName(game.side)} view` as const)} · {game.heist
        ? tr('Prep replays keep the Corp’s defenses hidden.') : tr('Your opponent hasn’t shared their view.')}</span>}
    <div className="archiveDownloads">
      {!result ? <p role="status">{tr('Preparing replay…')}</p>
        : result instanceof Error ? <p role="alert"><ReplayProblem error={result} /></p>
        : <ReplayDownloads {...result} />}
    </div>
  </Modal>
}

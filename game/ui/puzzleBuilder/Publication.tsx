import { pending } from '../disabled.ts'
import { useState } from 'react'
import { errorMessage } from '../../engine/messageError.ts'
import type { DraftSummary } from '../../puzzles/author.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { routeUrl } from '../routeUrl.ts'
import { Modal } from '../shared.tsx'
import { publish } from './client.ts'

export function ShareLink({ id, accessKey }: { id: string; accessKey?: string }) {
  const { t } = useLanguage()
  const url = location.origin + routeUrl({ page: 'puzzles', puzzlePage: { section: 'play', id, key: accessKey } })
  const [copied, setCopied] = useState('')
  const [manual, show] = useState(false)
  async function copy() {
    try {
      await navigator.clipboard.writeText(url)
      setCopied(url)
    } catch {
      show(true)
    }
  }
  return (
    <div className="puzzleShareLink">
      <button onClick={copy} aria-live="polite">
        <Glyph name={copied === url ? 'check' : 'copy'} /> {t(copied === url ? 'Link copied' : 'Copy link')}
      </button>
      {manual && (
        <input readOnly aria-label={t('Copy link')} value={url} autoFocus onFocus={e => e.target.select()} />
      )}
    </div>
  )
}

export function Publication({
  draft,
  updated,
  close,
}: {
  draft: DraftSummary
  updated: (summary: DraftSummary) => void
  close: () => void
}) {
  const { t, diagnostic } = useLanguage()
  const pub = draft.publication
  const [choice, choose] = useState(pub?.visibility ?? 'link')
  const [confirm, ask] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, fail] = useState<ReturnType<typeof errorMessage>>('')
  const unchanged = pub?.current && choice === pub.visibility
  const title = t(confirm ? 'Unpublish' : pub ? 'Share puzzle' : 'Publish puzzle')
  const removedComments = <p>{t('All comments on the current edition will be deleted.')}</p>
  async function apply(visibility: 'public' | 'link' | 'private') {
    setBusy(true)
    fail('')
    try {
      updated(await publish(draft, visibility))
      if (visibility === 'private') close()
    } catch (e) {
      fail(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }
  return (
    <Modal
      close={() => {
        if (!busy) close()
      }}
      label={title}
    >
      <h2>{title}</h2>
      <div className="puzzlePublish">
        <strong dir="auto">{draft.title || t('Untitled puzzle')}</strong>
        {confirm ? (
          <>
            <p>{t('New players lose access. Your draft and existing attempts stay saved.')}</p>
            {removedComments}
            <div className="puzzleRow">
              <button onClick={() => ask(false)}>{t('Cancel')}</button>
              <button disabled={pending(busy)} onClick={() => apply('private')}>
                {t('Unpublish')}
              </button>
            </div>
          </>
        ) : (
          <>
            <div className="puzzleVisibility">
              {(['link', 'public'] as const).map(v => (
                <button type="button" key={v} disabled={pending(busy)} aria-pressed={choice === v} onClick={() => choose(v)}>
                  <Icon name={v === 'link' ? 'lock' : 'lobby'} />
                  <span>
                    <strong>{t(v === 'link' ? 'Private link' : 'Public')}</strong>
                    {t(
                      v === 'link'
                        ? 'Anyone with the link can play and see your player name.'
                        : 'Listed in Community with your player name.',
                    )}
                  </span>
                  {choice === v && <Glyph name="check" />}
                </button>
              ))}
            </div>
            {pub && !pub.current && <>
              <p>{t('Publishing edits creates a new link. Existing attempts keep the previous version.')}</p>
              {removedComments}
            </>}
            {pub && pub.visibility === 'public' && choice === 'link' && pub.current && (
              <p>{t('New players need the private link. Existing attempts remain playable.')}</p>
            )}
            {!unchanged && (
              <button className="primary" disabled={pending(busy)} onClick={() => apply(choice)}>
                {t(busy ? 'Saving…' : pub ? 'Update publication' : 'Publish puzzle')}
              </button>
            )}
            {pub && (
              <div className="puzzleLive">
                <span role="status">
                  {t('Published')} · {t(pub.visibility === 'link' ? 'Private link' : 'Public')}
                </span>
                <div className="puzzleRow">
                  <ShareLink id={pub.id} accessKey={pub.key} />
                  <button
                    disabled={pending(busy)}
                    onClick={() => {
                      fail('')
                      ask(true)
                    }}
                  >
                    {t('Unpublish')}
                  </button>
                </div>
              </div>
            )}
          </>
        )}
        {error && (
          <p className="puzzleError" role="alert">
            {diagnostic(error)}
          </p>
        )}
      </div>
    </Modal>
  )
}

import { useEffect, useRef, useState } from 'react'
import { cards } from '../catalog.ts'
import { errorMessage } from '../engine/messageError.ts'
import { matchSummary } from '../matchSearch.ts'
import { isSkirmish, rival, type Brief } from '../protocol.ts'
import { isCommunityPuzzle } from '../puzzles/author.ts'
import { identityName } from './cards/names.ts'
import { boardCommand, rpc } from './client.ts'
import { useLanguage } from './i18n/language.tsx'
import { sideName } from './playerName.ts'
import { Modal } from './shared.tsx'
import './closeGames.css'

function GameName({ game, date }: { game: Brief; date: Intl.DateTimeFormat }) {
  const { t, card } = useLanguage()
  const { mode, opponent, detail } = matchSummary(game, t)
  const skirmish = isSkirmish(game)
  const { identities } = game
  const decks = skirmish && identities && [game.side, rival(game.side)]
    .map(side => cards[identities[side]]).filter(Boolean).map(c => identityName(card(c).title)).join(' / ')
  const title = game.puzzle ? t('Puzzle') + ' · ' + (isCommunityPuzzle(game.puzzle) ? game.title : t(game.title))
    : game.chapter && game.runId !== 'lessons' ? t('Campaign') + ' · ' + mode : mode
  return <span>
    <strong><bdi>{title}</bdi>{decks && ' · ' + decks}</strong>
    <small>{t(sideName(game.side))} · {date.format(game.at)}{detail && ' · ' + detail}
      {(game.room || skirmish) && <> · <bdi>{opponent}</bdi></>}</small>
  </span>
}

type Step = 'loading' | 'choose' | 'review' | 'working' | 'done' | 'failed'

export function CloseGames({ close }: { close: () => void }) {
  const { t, diagnostic, locale } = useLanguage()
  const [step, show] = useState<Step>('loading')
  const [games, list] = useState<Brief[]>([])
  const [selected, select] = useState(new Set<string>())
  const [progress, report] = useState<{ n: number; total: number }>()
  const [error, fail] = useState<ReturnType<typeof errorMessage>>('')
  const active = useRef(true)
  const working = useRef(false)
  useEffect(() => {
    active.current = true
    return () => { active.current = false }
  }, [])

  useEffect(() => {
    if (step !== 'loading') return
    let ignore = false
    rpc<Brief[]>('openMatches', {}, 'manual').then(rows => {
      if (ignore) return
      list(rows)
      // Only preselect solo games on first entry. Never include new games
      // or restore a cleared checkbox when refreshing after a stale board.
      select(previous => new Set(rows.filter(g => progress ? previous.has(g.id) : !g.room).map(g => g.id)))
      show(rows.length ? 'choose' : 'done')
    }).catch(e => {
      if (ignore) return
      fail(errorMessage(e))
      show('failed')
    })
    return () => { ignore = true }
  }, [step, progress])

  const chosen = games.filter(g => selected.has(g.id))
  async function concede() {
    if (step !== 'review' || working.current || !chosen.length) return
    working.current = true
    show('working')
    let n = 0
    const total = chosen.length
    report({ n, total })
    // Submit the exact revisions reviewed. A failed response might mean
    // another player moved, or the connection dropped after committing.
    for (const game of chosen) {
      if (!active.current) return
      try {
        const revision = await boardCommand<number>(game, 'move', { key: 'concede' }, 'manual')
        if (typeof revision === 'number') report({ n: ++n, total })
      } catch {
        // Re-read the list once after the batch, without retrying any move.
      }
    }
    working.current = false
    if (active.current) show(n === total ? 'done' : 'loading')
  }

  const review = step === 'review'
  const title = t(review ? 'Concede selected games?' : 'Close games')
  const date = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' })
  return <Modal key={step} label={title} close={() => { if (!working.current) close() }}>
    <h2>{title}</h2>
    <section className="closeGames" aria-busy={step === 'working'}>
      {progress && <strong role="status">{t('Conceded {n} of {total}', progress)}</strong>}
      {step === 'loading' && <p role="status">{t('Loading matches…')}</p>}
      {step === 'failed' && <>
        <p role="alert">{diagnostic(error)}</p>
        <button onClick={() => show('loading')}>{t('Try again')}</button>
      </>}
      {step === 'done' && <>
        <p>{t(progress ? 'You can start another game now.' : 'No open games left. Try starting a game again.')}</p>
        <button className="primary" onClick={close}>{t('Done')}</button>
      </>}
      {(step === 'choose' || review) && <>
        {review ? <p>{t('Each selected game ends in a loss. In multiplayer, your opponent wins.')}
          {chosen.some(g => g.heist) && <strong> {t('Conceding ends your current Heist.')}</strong>}</p>
          : progress ? <p role="alert">{t('Some games changed or could not be closed. Review the remaining games and try again.')}</p>
          : <p>{t('Choose which games to end. Multiplayer games start unchecked.')}</p>}
        <div className="row wrap">
          <strong aria-live="polite">{t('{n} of {total} selected', { n: chosen.length, total: games.length })}</strong>
          {!review && <button className="bare" disabled={!chosen.length} onClick={() => select(new Set())}>{t('Clear selection')}</button>}
        </div>
        <div className="closeGameList">
          {review ? chosen.map(g => <div key={g.id} className="closeGame"><GameName game={g} date={date} /></div>)
            : games.map(g => <label key={g.id} className="closeGame">
              <input type="checkbox" checked={selected.has(g.id)} onChange={e => {
                const next = new Set(selected)
                if (e.target.checked) next.add(g.id)
                else next.delete(g.id)
                select(next)
              }} />
              <GameName game={g} date={date} />
            </label>)}
        </div>
        <div className="row wrap">
          {review ? <>
            <button onClick={() => show('choose')}>{t('Back')}</button>
            <button className="primary" onClick={concede}>{t('Concede selected')}</button>
          </> : <>
            <button onClick={close}>{t('Cancel')}</button>
            <button className="primary" disabled={!chosen.length} onClick={() => show('review')}>{t('Review selection')}</button>
          </>}
        </div>
      </>}
    </section>
  </Modal>
}

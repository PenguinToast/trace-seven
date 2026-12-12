import { serverName as serverMessage } from '../../engine/messages.ts'
import type { Action } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { optionalProgramReview, serverName } from './installIntent.ts'
import { canKeepAll, isCardPick } from './board.ts'
import { Readout } from './Readout.tsx'
import type { BoardControls } from './useTableControls.ts'

export function InstallPreference({ board, actions }: { board: BoardControls; actions: Action[] }) {
  const { t, translate } = useLanguage()
  const { v, editInstall, setEditInstall } = board
  const picks = actions.filter(isCardPick)
  const program = board.memoryControls && picks.some(a => optionalProgramReview(v, a))
  const incoming = picks.find(a => a.fixedServer || a.serverInstall)
  const server = incoming?.fixedServer ?? incoming?.serverInstall?.server
  if (!program && !server) return null
  const label = program ? t('Choose programs to trash') : t('Choose installed cards to trash')
  const help = program
    ? t('For this install, choose which programs to trash even if you have enough memory. You can keep them all if they fit.')
    : t('For this install, review the ice or root cards at this server before you confirm. Required replacements always ask.')
  return (
    <div className="installPreference">
      {server && <strong><Glyph name="branch" /> {translate(serverMessage(serverName(v, server)))}</strong>}
      {(program || picks.some(canKeepAll)) && <div className="installCheck">
        <label>
          <input type="checkbox" checked={editInstall} disabled={board.disabled} aria-description={help}
            onChange={e => setEditInstall(e.target.checked)} />
          {label}
        </label>
        <Readout className="bare timingHelp" label={label} localizedLabel help={<>{help}</>}
          aria-label={t('{0} details', { 0: label })} preferAbove>
          <Glyph name="info" />
        </Readout>
      </div>}
    </div>
  )
}

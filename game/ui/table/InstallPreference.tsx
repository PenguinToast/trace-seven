import { serverName as serverMessage } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Action, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { optionalProgramReview, serverName } from './installIntent.ts'
import { canKeepAll, isCardPick } from './board.ts'

type Props = {
  view: View
  actions: Action[]
  editInstall: boolean
  setEditInstall: (edit: boolean) => void
}

export function InstallPreference({ view, actions, editInstall, setEditInstall }: Props) {
  const { t, translate } = useLanguage()
  if (actions.some(a => isCardPick(a) && optionalProgramReview(view, a))) return (
    <div className="installPreference">
      <label>
        <input type="checkbox" checked={editInstall} onChange={e => setEditInstall(e.target.checked)} />
        {t('Choose programs to trash')}
      </label>
    </div>
  )
  const incoming = actions.filter(a => isCardPick(a) && (a.fixedServer || a.serverInstall))
  if (!incoming.length) return null
  const server = incoming[0].fixedServer ?? incoming[0].serverInstall!.server
  const optional = incoming.some(canKeepAll)
  return (
    <div className="installPreference">
      <strong><Glyph name="branch" /> {translate(serverMessage(serverName(view, server)))}</strong>
      {optional && (
        <label>
          <input type="checkbox" checked={editInstall} onChange={e => setEditInstall(e.target.checked)} />
          {t('Choose installed cards to trash')}
        </label>
      )}
    </div>
  )
}

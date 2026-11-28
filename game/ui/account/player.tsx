import { useState } from 'react'
import { storyPlace, type useProfile } from '../profile.ts'
import { Modal } from '../shared.tsx'
import type { FormProps } from './forms.tsx'

export type PlayerProfile = ReturnType<typeof useProfile>

export function syncStatus(profile: PlayerProfile | undefined, online: boolean) {
  if (profile?.conflicts?.length) return 'Review conflicting saves'
  if (profile?.error) return 'Sync failed'
  if (!online) return 'Offline'
  return profile?.dirty ? 'Saving…' : 'Synced'
}

export function ProfilePanel({
  profile, options, sync, busy, choose, submit,
}: FormProps & { profile: PlayerProfile; sync: string }) {
  const { linkedEmail, verifiedEmail, hasPassword, passwordAction } = options
  const { dirty, conflicts } = profile
  const decks = Object.keys(profile.custom ?? {}).length
  return (
    <>
      <h2>Player profile</h2>
      <p role="status">
        {sync} · {decks} saved {decks === 1 ? 'deck' : 'decks'} · {storyPlace(profile.save)}
      </p>
      {!!conflicts.length && (
        <section className="accountConflict">
          <h3>Which changes do you want to keep?</h3>
          <p>
            Both versions changed. Your choice replaces the other version of the listed items only.
          </p>
          <div className="duel">
            {(['local', 'remote'] as const).map((side) => (
              <div key={side}>
                <h3>{side === 'local' ? 'This tab' : 'Server'}</h3>
                {conflicts.map((pair, i) => (
                  <p key={i}>{pair[side]}</p>
                ))}
                <button onClick={() => profile.resolve(side === 'local')}>
                  {side === 'local' ? 'Keep this tab' : 'Keep server'}
                </button>
              </div>
            ))}
          </div>
        </section>
      )}
      {profile.error && (
        <>
          <p role="alert">{profile.error}</p>
          <button onClick={profile.retry}>Retry sync</button>
        </>
      )}
      {dirty && <p>Keep this tab open until your changes sync.</p>}
      {linkedEmail && <p>Sign-in email · {linkedEmail}</p>}
      <button onClick={() => choose('display-name')}>Change display name</button>
      {!linkedEmail && verifiedEmail && hasPassword && (
        <button onClick={() => choose('link-email')}>Link Google sign-in</button>
      )}
      {!linkedEmail && !verifiedEmail && options.emailVerification &&
        <button onClick={() => choose('request-verification')}>Add a sign-in email</button>}
      <button onClick={() => choose('password')}>{passwordAction}</button>
      {hasPassword && <button onClick={() => choose('code')}>Replace recovery key</button>}
      <button
        className="bare"
        disabled={busy}
        onClick={() => (dirty ? choose('logout') : submit('logout'))}
      >
        Sign out
      </button>
    </>
  )
}

export function Recovery({
  user,
  code,
  retainedDraft,
  done,
}: {
  user: string
  code: string
  retainedDraft: boolean
  done: () => void
}) {
  const [status, note] = useState('')
  return (
    <Modal close={() => note('Save the key and confirm below to continue.')}>
      <div className="accountPanel">
        <small>{user}</small>
        <h2>Save your recovery key</h2>
        {retainedDraft && (
          <p role="alert">
            Browser storage couldn’t move your unsaved deck draft. The original remains with your guest saves.
          </p>
        )}
        <p>
          This is the only time it’s shown. Store it privately. Anyone with this key can reset your password
          once.
        </p>
        <code className="secret" translate="no">
          {code}
        </code>
        <button
          type="button"
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(code)
              note('Copied')
            } catch {
              note('Select the key to copy it manually.')
            }
          }}
        >
          Copy key
        </button>
        <span role="status">{status}</span>
        <button className="primary" onClick={done}>
          I saved my key
        </button>
      </div>
    </Modal>
  )
}

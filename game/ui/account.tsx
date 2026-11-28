import { type ReactNode, useEffect, useState } from 'react'
import { tab, local, guestToken, sameJson as same, stored, uid, AccountStorage, accountStorageKey, migrateAccountStorage } from './storage.ts'
import { campaignKey, guestCardBack, request, type Result, type Session, type SessionControl } from './profile.ts'
import { AccountForm, accountOptions, type Form, type AccountAction, type Entry } from './account/forms.tsx'
import { ProfilePanel, Recovery, syncStatus, type PlayerProfile } from './account/player.tsx'
import { Glyph, Icon } from './icons.tsx'
import { Mark, Wordmark } from './Brand.tsx'
import { Modal } from './shared.tsx'
import './account.css'

function passwordSignupRequested() {
  return new URLSearchParams(location.search).get('signup') === 'password'
}

function accountEntry(): Entry | undefined {
  const url = new URL(location.href)
  const params = new URLSearchParams(url.hash.slice(1))
  for (const kind of ['verify', 'link-email', 'google-email'] as const) {
    const token = params.get(kind)
    if (token !== null) return { kind, token }
  }
  const kind = url.searchParams.get('signin')
  if (kind === 'google-error' || kind === 'google-cancelled') return { kind }
}

// Remount the whole table, including its socket and pending commands, whenever
// the cookie changes. Never put the session cookie or recovery code in storage.
export function Accounts({ children }: { children: (control: SessionControl) => ReactNode }) {
  const [session, setSession] = useState<Session>()
  const [serial, next] = useState(0)
  const [entry, setEntry] = useState(accountEntry)
  const dismissEntry = () => {
    const url = new URL(location.href)
    if (entry && 'token' in entry) url.hash = ''
    if (entry?.kind === 'google-error' || entry?.kind === 'google-cancelled') url.searchParams.delete('signin')
    history.replaceState(history.state, '', url)
    setEntry(undefined)
  }
  const [secret, setSecret] = useState<{ account: string; user: string; code: string; retainedDraft: boolean }>()
  const check = () => {
    setSession(undefined)
    next((i) => i + 1)
  }
  function activate(value: Session) {
    if (value.user && passwordSignupRequested()) {
      const url = new URL(location.href)
      url.searchParams.delete('signup')
      history.replaceState(history.state, '', url)
    }
    const previousPlayer = tab.get('player')
    const player = value.user !== null ? accountStorageKey(value) : null
    setSecret(old => old?.account === player ? old : undefined)
    const sameLegacyPlayer = value.user !== null && value.legacyStorageName === previousPlayer
    if (previousPlayer !== player && !sameLegacyPlayer) {
      for (const key of ['page', 'match', 'room']) tab.set(key, null)
    }
    if (value.user !== null) migrateAccountStorage(value)
    tab.set('player', player)
    setSession(value)
    next((i) => i + 1)
  }
  function accept({ code, ...value }: Result, retainedDraft = false) {
    if (code && value.user) setSecret({ account: accountStorageKey(value), code, user: value.user, retainedDraft })
    activate(value)
    local.set('accountChange', uid())
  }
  useEffect(() => {
    const changed = (e: StorageEvent) => {
      if (e.key === 'accountChange' || (e.key === 'seatToken' && e.oldValue)) check()
    }
    const restored = (e: PageTransitionEvent) => {
      if (e.persisted) check()
    }
    const openedLink = () => {
      const link = accountEntry()
      if (link) {
        setEntry(link)
        next(i => i + 1)
      }
    }
    window.addEventListener('storage', changed)
    window.addEventListener('pageshow', restored)
    window.addEventListener('hashchange', openedLink)
    return () => {
      window.removeEventListener('storage', changed)
      window.removeEventListener('pageshow', restored)
      window.removeEventListener('hashchange', openedLink)
    }
  }, [])
  useEffect(() => {
    if (session) return
    let alive = true
    request<Session>('account').then(
      async (value) => {
        if (!alive) return
        if (!entry && value.user === null && value.verifiedEmail && value.emailRegistered &&
            !value.needsGoogleEmailVerification && !passwordSignupRequested() &&
            local.get('emailSignedOut') !== value.verifiedEmail) {
          try {
            const signed = await request<Session>('email', {})
            if (alive) activate(signed)
            return
          } catch {
            // Keep the explicit sign-in button available for a retry.
          }
        }
        if (alive) activate(value)
      },
      () =>
        setTimeout(() => {
          if (alive) check()
        }, 1500),
    )
    return () => {
      alive = false
    }
  }, [serial])
  return (
    <>
      {session && (entry || session.user === null && session.requiresAccount) ? (
        <AccountButton key={serial} account={{ session, accept, check }} entry={entry} dismissEntry={dismissEntry} online />
      ) : session ? (
        <AccountStorage.Provider key={serial} value={session.user !== null ? accountStorageKey(session) : null}>
          {children({ session, accept, check })}
        </AccountStorage.Provider>
      ) : (
        <main className="checkingAccount" role="status">
          <Mark />
          Connecting…
        </main>
      )}
      {session && secret && <Recovery {...secret} done={() => setSecret(undefined)} />}
    </>
  )
}

// The server claimed the guest saves. Remove only copies that have not
// changed during the request. Drafts stay with the guest if the move fails.
function moveGuestSaves(storageKey: string, token: string, data: PlayerProfile['data']) {
  let retainedDraft = false
  if (local.get('seatToken') === token) local.set('seatToken', uid())
  if (same(stored('custom', {}), data.custom)) local.set('custom', null)
  if (same(stored(campaignKey, null), data.campaign)) local.set(campaignKey, null)
  if (data.cardBack && guestCardBack() === data.cardBack) local.set('cardBack', null)
  for (const key of ['draft', 'chapter-loadout']) {
    const original = local.get(key)
    if (!original) continue
    if (tab.set(storageKey + '.' + key, original)) local.set(key, null)
    else if (key === 'draft') retainedDraft = true
  }
  return retainedDraft
}

function AccountPanel({
  standalone,
  close,
  children,
}: {
  standalone: boolean
  close: () => void
  children: ReactNode
}) {
  if (standalone) return <main className="signInPage">{children}</main>
  return <Modal close={close}>{children}</Modal>
}
export function AccountButton({
  account,
  profile,
  online,
  entry,
  dismissEntry = () => {},
}: {
  account: SessionControl
  profile?: PlayerProfile
  online: boolean
  entry?: Entry
  dismissEntry?(): void
}) {
  const { session, accept } = account
  const options = accountOptions(session)
  const { user, verifiedEmail, registration, emailRegistered, requiresAccount } = options
  const standalone = requiresAccount || !!entry
  const [form, show] = useState<Form | undefined>(() => {
    if (entry?.kind === 'verify') return user ? 'switch' : 'register'
    if (entry?.kind === 'link-email') return user ? 'link-email' : 'legacy-login'
    if (entry?.kind === 'google-email') return !user && verifiedEmail ? 'email' : user ? 'switch' : 'login'
    if (entry) return 'login'
    if (!standalone) return
    if (verifiedEmail && !options.googleLogin && passwordSignupRequested() && registration && !emailRegistered) return 'register'
    return verifiedEmail && (emailRegistered || registration) ? 'email' : 'login'
  })
  const [busy, send] = useState(false)
  const [error, report] = useState('')
  const [address, setAddress] = useState('')
  const [proofAddress, setProofAddress] = useState('')
  const proof = entry && 'token' in entry && (
    (entry.kind === 'verify' && form === 'register') ||
    (entry.kind === 'link-email' && form === 'link-email') ||
    (entry.kind === 'google-email' && form === 'email')
  ) ? entry : undefined
  useEffect(() => {
    if (!proof) return
    let active = true
    setProofAddress('')
    request<{ email: string }>('verification-details', {
      emailToken: proof.token, purpose: proof.kind,
      ...(session.user !== null && { user, accountId: session.accountId }),
    }).then(result => { if (active) setProofAddress(result.email) },
      (error: Error) => { if (active) report(error.message) })
    return () => { active = false }
  }, [proof, session])
  const [notice, note] = useState(() => {
    if (entry?.kind === 'google-error') return 'Google sign-in could not be completed. Please try again.'
    if (entry?.kind === 'google-cancelled') return 'Google sign-in was cancelled.'
    if (entry?.kind === 'google-email' && !verifiedEmail)
      return 'Sign in with the same Google account in this browser, then open the verification link again.'
    return ''
  })
  const dirty = profile?.dirty
  const conflict = !!profile?.conflicts.length
  const trouble = conflict || !!profile?.error
  const sync = syncStatus(profile, online)
  function choose(op?: Form) {
    report('')
    note('')
    show(op)
  }
  useEffect(() => {
    if (conflict) choose('profile')
  }, [conflict])
  async function submit(op: AccountAction, fields?: FormData) {
    if (busy || proof && !proofAddress) return
    send(true)
    report('')
    const token = op === 'register' && !requiresAccount ? guestToken() : undefined
    const data =
      token
        ? { custom: stored('custom', {}), campaign: stored(campaignKey, profile?.save), cardBack: guestCardBack() }
        : undefined
    try {
      const body = {
        ...(session.user !== null && { user, accountId: session.accountId }),
        token,
        data,
        ...Object.fromEntries(fields?.entries() || []),
      }
      if (op === 'request-verification') {
        const email = String(fields?.get('email') ?? '')
        await request(op, body)
        setAddress(email)
        if (form === 'sent') note('Another verification email was requested.')
        else choose('sent')
        return
      }
      const result = await request<Result>(op, proof ? { ...body, emailToken: proof.token, email: proofAddress } : body)
      if (proof || entry?.kind === 'google-error' || entry?.kind === 'google-cancelled') dismissEntry()
      if (op === 'logout' && verifiedEmail) local.set('emailSignedOut', verifiedEmail)
      else if (result.user) local.set('emailSignedOut', null)
      let retainedDraft = false
      try {
        if (op === 'register' && result.user && data && token)
          retainedDraft = moveGuestSaves(accountStorageKey(result), token, data)
      } finally {
        // Account creation is already committed. Never skip the one-time key.
        accept(result, retainedDraft)
      }
    } catch (e: any) {
      report(e.message)
    } finally {
      send(false)
    }
  }
  // Never collect passwords over an unencrypted network connection.
  if (location.protocol !== 'https:' && !['localhost', '127.0.0.1', '[::1]'].includes(location.hostname)) return null
  return (
    <>
      {!standalone && (
        <button
          className={'bare accountButton' + (trouble ? ' problem' : '')}
          aria-label={user ? 'Player profile' : 'Sign in'}
          title={user ? user + ' · ' + sync : 'Playing as a guest · Sign in'}
          onClick={() => choose(user ? 'profile' : 'login')}
        >
          <Icon name="account" />
          <span>{user || 'Sign in'}</span>
          {(trouble || dirty) && <b aria-label={sync}>{trouble && <Glyph name="badPub" />}</b>}
        </button>
      )}
      {form && (
        <AccountPanel
          standalone={standalone}
          close={() => {
            if (!busy) choose()
          }}
        >
          <div className="accountPanel">
            {standalone ? (
              <Wordmark caption />
            ) : (
              <small>{user || 'Playing as a guest'}</small>
            )}
            {entry && !('token' in entry) && user ? (
              <>
                <p role="status">{notice}</p>
                <button onClick={dismissEntry}>Continue as {user}</button>
              </>
            ) : form === 'profile' ? (
              profile && <ProfilePanel options={options} profile={profile} sync={sync} busy={busy} choose={choose} submit={submit} />
            ) : (
              <AccountForm form={form} options={options} busy={busy} choose={choose} submit={submit}
                entry={entry} dismissEntry={dismissEntry} address={address}
                notice={notice || (proof && !proofAddress && !error ? 'Checking the verification link…' : '')}
                proofAddress={proofAddress} awaitingProof={!!proof && !proofAddress} />
            )}
            {error && <p role="alert">{error}</p>}
          </div>
        </AccountPanel>
      )}
    </>
  )
}

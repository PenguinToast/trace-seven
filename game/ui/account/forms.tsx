import { minPasswordLength, maxPasswordLength } from '../../protocol.ts'
import type { Session } from '../profile.ts'

const titles = {
  login: 'Sign in',
  email: 'Continue',
  'link-email': 'Link email',
  register: 'Create account',
  recover: 'Reset password',
  password: 'Change password',
  code: 'Replace recovery key',
  logout: 'Sign out',
}
export type AccountAction = keyof typeof titles
export type Form = AccountAction | 'profile'

export function accountOptions(session: Session, passwordSignup: boolean) {
  const { user } = session
  const standalone = user === null && !!session.requiresAccount
  const registration = user === null && session.registration !== false
  const verifiedEmail = session.verifiedEmail
  const emailRegistered = user === null && !!session.emailRegistered
  const emailEntry = !!verifiedEmail && (emailRegistered || registration)
  const emailSignupOrigin = user === null && registration ? session.emailSignupOrigin : undefined
  const requestedSignup = !!verifiedEmail && passwordSignup
  const emailProof = user !== null && !!session.email && session.email === verifiedEmail
  const hasPassword = user !== null && session.hasPassword !== false
  const passwordAction = hasPassword ? (emailProof ? 'Reset password' : titles.password) : 'Set password'
  return {
    user, standalone, registration, verifiedEmail, emailRegistered, emailEntry,
    emailSignupOrigin, requestedSignup, emailProof, hasPassword, passwordAction,
    linkedEmail: user !== null ? session.email : undefined,
  }
}

export type FormProps = {
  options: ReturnType<typeof accountOptions>
  busy: boolean
  choose(op: Form): void
  submit(op: AccountAction, fields?: FormData): void
}

function formDetails(form: AccountAction, { emailRegistered, verifiedEmail, emailProof, passwordAction }: FormProps['options']) {
  const creating = form === 'register'
  const resetting = form === 'recover'
  const emailSignIn = form === 'email'
  const choosingName = emailSignIn && !emailRegistered
  const displayName = choosingName || (creating && !!verifiedEmail)
  const currentPasswordRequired = form === 'login' || form === 'link-email' ||
    ((form === 'password' || form === 'code') && !emailProof)
  const action = form === 'password' ? passwordAction : choosingName ? 'Create account' : titles[form]
  const title = emailSignIn ? (choosingName ? 'Choose your display name' : 'Sign in to Trace Seven') : action
  return { form, creating, resetting, emailSignIn, choosingName, displayName, currentPasswordRequired, action, title }
}

type Details = ReturnType<typeof formDetails>

function Fields({ options, details }: { options: FormProps['options']; details: Details }) {
  const { user, verifiedEmail } = options
  const { form, creating, resetting, emailSignIn, choosingName, displayName, currentPasswordRequired } = details
  return (
    <>
      {creating && verifiedEmail && (
        <label>
          Verified email
          <input name="email" type="email" readOnly value={verifiedEmail} />
        </label>
      )}
      {!user && (!emailSignIn || choosingName) && (
        <label>
          {displayName ? 'Display name' : 'Username'}
          <input
            autoFocus
            name="username"
            aria-label={displayName ? 'Display name' : 'Username'}
            autoComplete={displayName ? 'nickname' : 'username'}
            required
            spellCheck={false}
            autoCapitalize="none"
            minLength={3}
            maxLength={24}
            pattern="[a-zA-Z0-9_]{3,24}"
            title="3–24 letters, digits or underscores"
          />
          {(creating || choosingName) && <span>3–24 letters, digits or underscores.</span>}
        </label>
      )}
      {resetting && (
        <label>
          Recovery key
          <input
            name="code"
            type="password"
            autoComplete="off"
            required
            spellCheck={false}
            autoCapitalize="none"
          />
        </label>
      )}
      {currentPasswordRequired && (
        <label>
          {form === 'login' ? 'Password' : 'Current password'}
          <input type="password" autoComplete="current-password" name="password" required />
        </label>
      )}
      {(creating || resetting || form === 'password') && (
        <label>
          {creating ? 'Password' : 'New password'}
          <input
            type="password"
            autoComplete="new-password"
            aria-label={creating ? 'Password' : 'New password'}
            name={creating ? 'password' : 'newPassword'}
            minLength={minPasswordLength}
            required
          />
          <span>Use a unique password of {minPasswordLength}–{maxPasswordLength} characters.</span>
        </label>
      )}
    </>
  )
}

function AlternateForms({
  options, details, busy, choose,
}: Pick<FormProps, 'options' | 'busy' | 'choose'> & { details: Details }) {
  const { user, emailSignupOrigin, registration, emailEntry } = options
  const { form, emailSignIn, choosingName, creating } = details
  if (emailSignIn) return (
    <>
      {choosingName && (
        <button disabled={busy} onClick={() => choose('register')}>Create account with email and password</button>
      )}
      <button className="bare" disabled={busy} onClick={() => choose('login')}>
        Sign in with a password
      </button>
    </>
  )
  if (form === 'login') return (
    <>
      {emailSignupOrigin && (
        <a href={new URL('/?signup=password', emailSignupOrigin).href}>Create account with email and password</a>
      )}
      {emailEntry ? (
        <button disabled={busy} onClick={() => choose('email')}>Continue with Google email</button>
      ) : registration && (
        <button disabled={busy} onClick={() => choose('register')}>
          {emailSignupOrigin ? 'Create account without email' : 'Create account'}
        </button>
      )}
      <button className="bare" disabled={busy} onClick={() => choose('recover')}>
        Forgot password?
      </button>
    </>
  )
  const back = user ? 'profile' : creating && emailEntry ? 'email' : 'login'
  return <button className="bare" disabled={busy} onClick={() => choose(back)}>Back</button>
}

export function AccountForm({ form, options, busy, choose, submit }: FormProps & { form: AccountAction }) {
  const { standalone, registration, verifiedEmail, requestedSignup, emailRegistered } = options
  const details = formDetails(form, options)
  const { title, action, emailSignIn, choosingName, creating, displayName, resetting } = details
  return (
    <>
      <h2>{title}</h2>
      {emailSignIn && (
        <p>
          Google verified <strong>{verifiedEmail}</strong>.
          {choosingName && ' Other players will see your display name.'}
          {requestedSignup && emailRegistered && ' An account already exists for this email. Continue to sign in.'}
        </p>
      )}
      {form === 'link-email' && (
        <p>Confirm your password to sign in to this player account with <strong>{verifiedEmail}</strong>.</p>
      )}
      {form === 'login' && (
        <p>
          {!standalone
            ? 'Resume your matches, decks and story on this server. This browser’s guest saves stay separate.'
            : registration
            ? 'Sign in to play on this server.'
            : 'This server is open to existing accounts only.'}
        </p>
      )}
      {creating && (
        <p>
          {!standalone && 'Your guest matches, decks, card back and story move to this account. '}
          {displayName ? 'Your display name is visible in multiplayer.' : 'Your username is visible in multiplayer.'}
        </p>
      )}
      {form === 'password' && <p>Other devices will be signed out. You’ll get a new recovery key.</p>}
      {form === 'code' && <p>The new key replaces your old one immediately.</p>}
      {form === 'logout' && (
        <p>Some changes haven’t synced. Sign back in on this tab to resume syncing.</p>
      )}
      {resetting && (
        <p>This uses your recovery key, signs out other devices and gives you a new key.</p>
      )}
      <form
        key={form}
        onSubmit={(e) => {
          e.preventDefault()
          submit(form, new FormData(e.currentTarget))
        }}
      >
        <Fields options={options} details={details} />
        <button className="primary" disabled={busy}>
          {busy ? 'Working…' : action}
        </button>
      </form>
      <AlternateForms options={options} details={details} busy={busy} choose={choose} />
    </>
  )
}

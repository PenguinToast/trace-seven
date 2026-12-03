import { AwsClient } from 'aws4fetch'

const subject = 'Your Trace Seven account'
const sesRegion = 'us-west-2'
const sesEndpoint = 'https://email.us-west-2.amazonaws.com/v2/email/outbound-emails'

export function accountMailTransport(env: NodeJS.ProcessEnv, send: typeof fetch = fetch) {
  const { EMAIL_PROVIDER: provider, EMAIL_FROM: from } = env
  if ((provider ?? 'resend') === 'resend') {
    const key = env.RESEND_API_KEY
    if (provider === undefined && !key && !from) return undefined
    if (!key || !from) throw Error('Configure RESEND_API_KEY and EMAIL_FROM together.')
    return async (email: string, text: string) => {
      const response = await send('https://api.resend.com/emails', {
        method: 'POST', redirect: 'error', signal: AbortSignal.timeout(8000),
        headers: { Authorization: 'Bearer ' + key, 'Content-Type': 'application/json' },
        body: JSON.stringify({ from, to: [email], subject, text }),
      })
      await response.body?.cancel()
      if (!response.ok) throw Error('Resend did not accept the message.')
    }
  }
  if (provider !== 'ses') throw Error('Unsupported EMAIL_PROVIDER.')
  const { SES_ACCESS_KEY_ID: accessKeyId, SES_SECRET_ACCESS_KEY: secretAccessKey,
    SES_SESSION_TOKEN: sessionToken, SES_CONFIGURATION_SET: configSet } = env
  if (env.SES_REGION !== sesRegion || !accessKeyId || !secretAccessKey || !from)
    throw Error('SES requires SES_REGION=us-west-2, SES_ACCESS_KEY_ID, SES_SECRET_ACCESS_KEY and EMAIL_FROM.')
  if (configSet !== undefined && !/^[a-zA-Z0-9_-]{1,64}$/.test(configSet)) throw Error('Invalid SES_CONFIGURATION_SET.')
  const signer = new AwsClient({ accessKeyId, secretAccessKey, sessionToken, region: sesRegion, service: 'ses' })
  return async (email: string, text: string) => {
    // A lost response can mean SES already accepted the message. Send just once.
    const request = await signer.sign(sesEndpoint, {
      method: 'POST', redirect: 'error', signal: AbortSignal.timeout(8000), aws: { allHeaders: true },
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ FromEmailAddress: from, Destination: { ToAddresses: [email] },
        Content: { Simple: { Subject: { Data: subject, Charset: 'UTF-8' }, Body: { Text: { Data: text, Charset: 'UTF-8' } } } },
        ConfigurationSetName: configSet }),
    })
    const response = await send(request)
    if (!response.ok) {
      await response.body?.cancel()
      throw Error('SES did not accept the message.')
    }
    const receipt = await response.json()
    if (typeof receipt?.MessageId !== 'string' || !receipt.MessageId) throw Error('SES did not return a message ID.')
  }
}

// Report test identities directly. A thrown TypeError or a test timeout
// should never be mistaken for an assertion about a missing card effect.
export default async function* assertions(events) {
  for await (const { type, data } of events) {
    if (type === 'test:fail' && data.details.error?.cause?.code === 'ERR_ASSERTION')
      yield JSON.stringify(data.name) + '\n'
  }
}

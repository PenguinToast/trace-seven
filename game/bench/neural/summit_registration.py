"""E1290. Reserve four independent Summit streams after the Unroll slice."""
from hashlib import sha256


START, ROUNDS, MID = 3712, 240, 120
SEEDS = {'summit-a': (1907, 1913), 'summit-b': (1931, 1933)}
TABLE = '6753e9537979af6f8c5ba700c33a2db6eb033400a23f1ca1fd19c9c3f768f71a'
REGISTRATIONS = 'af0a0d2180317c11c8db9ce476523e5892705481ae66847a44e4b8fb3632d6c9'
WORKLOAD_BYTES = 99_567_239
WORKLOADS = {
    'summit-a-0': '82613ca58c63bdd842f2b372f070b273340ef68dd6c25eb07f786e49110637c9',
    'summit-a-1': 'd9512eb20bf0acd8ec0f313fa8a0bb5d4b622266dc14ea03bafcc9c5c71507dc',
    'summit-b-0': '4f1e4626943ba98c22b8ff8883612bcbd160cae13fa0975d0b324cd18a352ef3',
    'summit-b-1': 'df7f147745679910b9b3a6e5ba9a0039b0f93cce20188527597d42886e842071',
}


def table(*, generate=False):
    # Keep Unroll's deals reserved even if Sequence earns a replication.
    import fresh_registration
    import unroll_registration
    if START != unroll_registration.START + unroll_registration.ROUNDS:
        raise ValueError('Unexpected end of E1278')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1290 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)

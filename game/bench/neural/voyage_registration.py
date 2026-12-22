"""E1505. Reserve four fresh ordinary streams after Advance and the E1466 catalogue pilot."""
from hashlib import sha256


START, ROUNDS, MID = 4514, 240, 120
SEEDS = {'voyage-a': (2089, 2099), 'voyage-b': (2111, 2113)}
TABLE = '26258cad73a1c94c2fc757916bbc699cc75fb3d96919dab2e5dc7b968a704acd'
REGISTRATIONS = '12881fde50d5d904e442a5590808a9235ea059fda63b75957da94a3a4ac605c9'
WORKLOAD_BYTES = 99_629_445
WORKLOADS = {
    'voyage-a-0': '6a38f24561bddcd263f7581f3e1e7d745333ee4c2199fac1cdb1408edf758323',
    'voyage-a-1': 'dc03ea42e166720ff0e70e6c43ec780451ed40f1e961d9a05b4bfbee87a18838',
    'voyage-b-0': 'c9d13a0ac7c972c3a8f7406321502d83d5919a3fce8b946aca850077f62fb16c',
    'voyage-b-1': '65737c859e8f8f79ec2905113047274359a6ec811130a1e71ec66e98dbe40e4c',
}


class Catalog:
    """Reserve the entire E1466 control table, including its filtered pairs."""
    START, ROUNDS = 4512, 2
    TABLE = '6fffc353473a7bcc4d7281af7e0191778e89aded8ab0f982bb2f859a153490a0'

    @classmethod
    def table(cls, *, generate=False):
        import fresh_registration
        raw = fresh_registration.table(cls.START, cls.ROUNDS, generate=generate)
        if sha256(raw).hexdigest() != cls.TABLE:
            raise ValueError('Changed E1466 registrations')
        return raw


def table(*, generate=False):
    import advance_registration as advance
    import fresh_registration
    if (Catalog.START != advance.START + advance.ROUNDS or START != Catalog.START + Catalog.ROUNDS
            or (ROUNDS, MID) != (advance.ROUNDS, advance.MID)):
        raise ValueError('Unexpected Advance or E1466 boundary or Voyage length')
    # Advance sets the high-water mark for seeds in the ordinary rotation.
    seeds = [seed for pair in SEEDS.values() for seed in pair]
    if (len(seeds) != 4 or len(set(seeds)) != 4
            or min(seeds) <= max(seed for pair in advance.SEEDS.values() for seed in pair)):
        raise ValueError('Repeated or reserved Voyage seed')
    raw = fresh_registration.table(START, ROUNDS, generate=generate)
    if sha256(raw).hexdigest() != TABLE:
        raise ValueError('Changed E1505 registrations')
    return raw


def fingerprint(*, generate=False):
    from span_window import _bind
    import credit_live_registration as previous
    return _bind(previous.fingerprint, table=table)(generate=generate)

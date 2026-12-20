"""Authenticate the two E712 endpoints already extracted for E769."""
from hashlib import sha256


WORKER = '1ea4832c7ca2a1de740f90a2f4eff5f473b72ed61eb7be7b5ef28325e3f34015'
PARENTS = {
    'frontier-a': dict(job='range-a', lane=0, seed=1061, adam_steps=223574, worker=WORKER, update=240,
                       initial='8533ea2967016bb57c882dcc6e0c3a7974a1107055d17a4be16efa38044d1a39',
                       archive='a0d22840870e5d36fe476e8c0316430248677762e0d3fa69fe2f9d4bbb473aa3',
                       checkpoint='a609ac88d767cf95ff25d4c21cdcba2d8f3453ea2658567b8dad9334c642231b',
                       workload='48e27db7b381f5ecf4295af97a353e9d6023bd2d0df42fb090484e669c602bbf'),
    'frontier-b': dict(job='range-b', lane=1, seed=1087, adam_steps=221640, worker=WORKER, update=240,
                       initial='bdf2a3042088c085bd7b4028e96f96b9c5768d740571ebb9307e592b95439e36',
                       archive='bbdd6ef5bfe092f7b93ac33a1437ce1a974655f0efea00dd45e60750cee5bcc4',
                       checkpoint='58d86da19abb777b0dadcb580ad2d530ed5dbdd8ebb6ebf9cc43f74a86fcc774',
                       workload='dba7928d931ded9528c613dfda2fb5cf5329e697a2b94a69aabc1951c56c75e4'),
}


def parent_bytes(name):
    """Use only the verified local A0/B1 extracts. Never unpickle on the operator."""
    import e769_inputs as source
    import queue_range as original

    arm, pin = name[-1], PARENTS[name]
    job, slot = pin['job'], pin['lane']
    path = source.PARENTS[arm]
    if not (path.is_file() and path.resolve(strict=True) == path.absolute()
            and original.PARENTS[job] == pin['initial'] and original.ROUNDS == pin['update']
            and original.SEEDS[job][slot] == pin['seed'] and original.SCRIPTS['native.py'] == pin['worker']
            and original.WORKLOADS[f'{job}-{slot}'] == pin['workload']
            and source.AGES[arm] == pin['adam_steps'] and source.HASHES[arm] == pin['checkpoint']):
        raise ValueError('Changed E712 source, optimizer or checkpoint path')
    raw = path.read_bytes()
    if sha256(raw).hexdigest() != pin['checkpoint']:
        raise ValueError('Wrong E712 endpoint')
    return raw

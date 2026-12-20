"""E712. Bind both fresh pairs to the selected E542 endpoints and their optimizer ages."""
from hashlib import sha256
from pathlib import Path


ROOT = Path('.neural/cross-e651')
WORKER = '1ea4832c7ca2a1de740f90a2f4eff5f473b72ed61eb7be7b5ef28325e3f34015'
PARENTS = {
    'range-a': dict(job='span-a', lane=0, seed=769, adam_steps=127374, worker=WORKER, update=240,
                    initial='2d971bfa6b7f98d11de7960f8dfe92367834a7c0d36459ed79dae7a7581f8014',
                    archive='3468aaac15a1a2039a1ce778c6951ace5fcc60b25ee43b45a098dc2081c6735f',
                    checkpoint='8533ea2967016bb57c882dcc6e0c3a7974a1107055d17a4be16efa38044d1a39',
                    workload='8fc243b5422938ec3bacbafa5ed7cc486cca4e51bc03888b73fb834c597217db'),
    'range-b': dict(job='span-b', lane=1, seed=797, adam_steps=128160, worker=WORKER, update=240,
                    initial='270f3d180f0bf27e6dba90b1f92fe7966660c5dbb330508b40f7f335ecfcc2bb',
                    archive='181c02b81d6541a622086619779cedef40e33532695496018816c441cd28f7f6',
                    checkpoint='bdf2a3042088c085bd7b4028e96f96b9c5768d740571ebb9307e592b95439e36',
                    workload='0f8c34498cc2a0c58c20bc35c42a210eb7ef2a58f24416cce185b8e59e672f27'),
}


def parent_bytes(name):
    """Read just the authenticated A0 or B1 extract, without unpacking either run again."""
    pin = PARENTS[name]
    path = ROOT / f"{pin['job'][-1]}{pin['lane']}.pt"
    if path.resolve(strict=True) != path.absolute() or not path.is_file():
        raise ValueError('Unexpected E542 checkpoint path')
    raw = path.read_bytes()
    if sha256(raw).hexdigest() != pin['checkpoint']:
        raise ValueError('Wrong E542 checkpoint')
    return raw

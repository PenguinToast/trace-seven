"""E1017. Rebuild E979 changing only the serial cut in Rust's policy loop.

From the operator game/ use the linked actor_tail_build.py with Python -IB.
Compile offline on Windows. Keep the two small binaries and their receipts
in .neural/actor-tail-e1017. --check only verifies the pinned inputs.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import linux_actor as build
from linux_actor import check, regular
from gnu_actor import STOCK, ORIGINAL, SOURCE


COMMIT = '7e047162d1817ef30348d048af70fdc03a60efd7'
DEST = Path('.neural/actor-tail-e1017')
POLICY = 'bench/rust/src/policy.rs'
CUTS = (6, 24, 48)


def variant(files, cut):
    old = b'if n < width && n <= count {'
    check(cut in CUTS[1:] and files[POLICY].count(old) == 1, 'Unexpected serial threshold')
    return files | {POLICY: files[POLICY].replace(old, f'if n < width && n <= {cut} {{'.encode())}


def verify_stock():
    recorded = json.loads(regular(STOCK.with_name('sources.json')))
    raw = regular(STOCK)
    check(recorded['source'] == SOURCE and sha256(raw).hexdigest() == recorded['sha256'] == ORIGINAL
          and recorded['target'] == build.TARGET and recorded['rustc'] == build.VERSION
          and len(raw) == recorded['bytes'], 'Changed E979 actor')
    return recorded


def run(verify):
    check(os.name == 'nt' and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1', 'Use the offline Windows builder')
    from relay_plan import operator_directory
    check(operator_directory(Path(__file__).resolve().parents[2], Path.cwd()), 'Wrong operator checkout')
    files = build.inputs(COMMIT)
    stamp = build.stamp(files)
    check(verify_stock() == dict(stamp, binary=STOCK.name, sha256=ORIGINAL, bytes=STOCK.stat().st_size),
          'Unexpected archived source or binary')
    check(DEST.resolve() == DEST.absolute(), 'Unexpected output path')
    if not verify:
        DEST.mkdir()
    for cut in CUTS[1:]:
        changed = variant(files, cut)
        actor, receipt = DEST/f'sim-{cut}', DEST/f'build-{cut}.json'
        if verify:
            binary = regular(actor)
        else:
            with TemporaryDirectory(dir=DEST.absolute()) as temp:
                binary = build.compile_actor(Path(temp), changed, False)
        result = dict(build.stamp(changed), threshold=cut, base=SOURCE, commit=COMMIT, bytes=len(binary),
                      sha256=sha256(binary).hexdigest())
        if not verify:
            with actor.open('xb') as out:
                out.write(binary)
            with receipt.open('x') as out:
                print(json.dumps(result, sort_keys=True), file=out)
        check(regular(actor) == binary and json.loads(regular(receipt)) == result, 'Changed variant')
        print(json.dumps(dict(result, files=len(files))), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--check', action='store_true')
    run(cli.parse_args().check)

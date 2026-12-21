"""E1014. Build a private variant of the exact E991 credit library on Linux.

Run from the operator game directory under Ubuntu WSL with CUDA hidden.
Use -IB credit_cache.py to build and --check to verify without writing.
All variants use the original ABI and preserve every validation and emit.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import credit_linux as stock
from credit_linux import base, checked, require
from peak_fusion import edit, fuse


DIR = Path('.neural/credit-cache-e1014')
CONTROL = Path('.neural/credit-linux-e964/linux-a/libcredit_stream.so')
CANDIDATE = DIR/'libcredit_stream.so'
# Set after comparing two clean builds with the same toolchain.
PIN = '155d8b8b19e6b0f6dd1e4ce6ca6865b8a0e24d85ef4aa56cda149b3861fb5fdc'


def optimize(union):
    """Reuse the previous step's interned id only for an exactly equal key."""
    union = edit(union, '    pieces: HashMap<(Board, usize), Copies>,', '''    pieces: HashMap<(Board, usize), usize>,
    piece_copies: Vec<Copies>,
    previous_pieces: Vec<(Board, usize, usize)>,''')
    union = edit(union, '        self.pieces.clear();', '''        self.pieces.clear();
        self.piece_copies.clear();
        self.previous_pieces.clear();''')
    union = edit(union, '            let previous = self.next.len();', '''            let previous = self.next.len();
            self.previous_pieces.truncate(rows.len());''')
    return edit(union, '                let copies = self.pieces.entry((row, self.inbox[i])).or_default();',
                '''                // Compare the full normalized board and ordered inbox BEFORE
                // the split layout replaces that inbox with a physical slot.
                // Keep ids, never pointers into a growable hash table.
                let inbox = self.inbox[i];
                let id = match self.previous_pieces.get(i) {
                    Some(&(ref old, signature, id)) if signature == inbox && *old == row => id,
                    _ => {
                        let id = *self.pieces.entry((row, inbox)).or_insert_with(|| {
                            self.piece_copies.push(Copies::default());
                            self.piece_copies.len() - 1
                        });
                        if let Some(last) = self.previous_pieces.get_mut(i) {
                            *last = (row, inbox, id);
                        } else {
                            self.previous_pieces.push((row, inbox, id));
                        }
                        id
                    }
                };
                // Even a hit needs the normal multiplicity, mask and edge logic.
                let copies = &mut self.piece_copies[id];''')


def inputs():
    raw = {k: (stock.HERE.parent/'rust'/k).read_bytes().replace(b'\r\n', b'\n') for k in base.SOURCES}
    require({k: sha256(v).hexdigest() for k, v in raw.items()} == base.SOURCES, 'Changed E807 source')
    fused = fuse({k: v.decode() for k, v in raw.items()})
    require({k: sha256(v.encode()).hexdigest() for k, v in fused.items()} == stock.SOURCES, 'Changed E991 source')
    for name, pin in stock.SOURCES.items():
        checked(CONTROL.absolute().parent/name, pin)
    return fused | {'union_pack.rs': optimize(fused['union_pack.rs'])}


def compile_trial(sources, *, tests):
    # Keep large transient objects out of the operator archive.
    with TemporaryDirectory(dir=DIR) as tmp:
        folder = Path(tmp).absolute()
        env = dict(PATH='/usr/bin:/bin', LC_ALL='C', TMPDIR=str(folder))
        version = subprocess.check_output([stock.RUSTC, '-vV'], env=env, text=True).splitlines()
        require(version[0] == stock.VERSION and 'host: '+stock.TARGET in version, 'Wrong Rust toolchain')
        for name, text in sources.items():
            (folder/name).write_bytes(text.encode())
        rust = [stock.RUSTC, *stock.FLAGS, '--crate-name', 'credit_stream']
        if tests:
            subprocess.run([*rust, '--test', 'compact_stream.rs', '-o', 'check'], cwd=folder, env=env, check=True)
            subprocess.run([folder/'check', '--test-threads=1'], cwd=folder, env=env, check=True)
        subprocess.run([*rust, '--crate-type', 'cdylib', 'compact_stream.rs'], cwd=folder, env=env, check=True)
        path = folder/CANDIDATE.name
        symbols = subprocess.check_output(['readelf', '--dyn-syms', '--wide', path], text=True, env=env)
        exports = sorted((s[3], s[4], s[5], s[7]) for s in map(str.split, symbols.splitlines())
                         if len(s) >= 8 and s[6] != 'UND' and s[4] in ('GLOBAL', 'WEAK'))
        require(exports == [('FUNC', 'GLOBAL', 'DEFAULT', k) for k in stock.EXPORTS], 'Unexpected exports')
        return path.read_bytes()


def limits():
    require(sys.platform == 'linux' and os.environ.get('CUDA_VISIBLE_DEVICES') == '-1'
            and len(os.sched_getaffinity(0)) <= 4 and os.getpriority(os.PRIO_PROCESS, 0) >= 15,
            'Use Linux background CPUs and hide CUDA')


def libraries():
    for path, pin in ((CONTROL, stock.PIN), (CANDIDATE, PIN)):
        checked(path.absolute(), pin)
    return CONTROL, CANDIDATE


def run(check):
    limits()
    checked(CONTROL.absolute(), stock.PIN)
    sources = inputs()
    dest = DIR.absolute()
    require(dest.resolve() == dest and dest.parent.is_dir(), 'Unsafe study directory')
    if not check:
        dest.mkdir()
        binary = compile_trial(sources, tests=True)
        require(binary == compile_trial(sources, tests=False), 'Unreproducible candidate')
        pin = sha256(binary).hexdigest()
        require(pin == PIN, 'Unexpected build digest')
        with CANDIDATE.open('xb') as out:
            out.write(binary)
    else:
        libraries()
        pin = PIN
    reference = DIR.parent/'stream-linux-e840/linux-a/libcompact_stream.so'
    checked(reference.absolute(), stock.REFERENCE)
    base.probe(CONTROL)
    base.probe(CANDIDATE)
    require(stock.compare(reference, CONTROL) == stock.compare(reference, CANDIDATE), 'Changed tables')
    record = dict(source=sha256(sources['union_pack.rs'].encode()).hexdigest(), control=stock.PIN,
                  candidate=pin, rustc=stock.VERSION, flags=stock.FLAGS)
    receipt = DIR/'verified.json'
    if check:
        require(json.loads(receipt.read_bytes()) == record, 'Changed receipt')
    else:
        with receipt.open('x') as out:
            print(json.dumps(record), file=out)
    print(json.dumps(record), flush=True)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--check', action='store_true')
    run(**vars(cli.parse_args()))

"""E1051. Build only the private Linux observation-delta actor on Windows."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import linux_actor as linux

COMMIT = '600ad06b4ea465ad7bf2d548d485a2e826102b82'
SOURCE = 'd44c07730ecfb8ef50a3c97dbb05b73fa8ffcbde4731e5e724c04c809604412c'
CODEC = Path(__file__).resolve().parents[1]/'rust/policy_delta.rs'
CACHE = """        if !self.provisional || self.cache_lists || !spec.forced_passes
            || !spec.current_links || spec.structured_runs || spec.linked_choices
            || width != 384 || spec.games != 432 || magic != MAGIC + 31 {
            return Err("Expected full compact-9 shadow stream".into());
        }
        let mut previous = vec![Vec::new(); 2 * spec.games];
        let mut buf = Vec::new();"""
PREFIX = """            let mut expanded = 4 * done.len();
            if n > 0 {
                push(&mut buf, &[0]);
            }
            push(&mut buf, &done);"""
ENCODE = """                    expanded += 8 + 2 * row.words.len();
                    delta::encode(&mut buf, &mut previous, row.deal, &row.words)?;"""
SIZE = """            let buf = buf.as_flattened_mut();
            if n > 0 {
                if expanded > 16 << 20 || buf.len() - 16 > 16 << 20 {
                    return Err("Frame too large".into());
                }
                buf[..4].copy_from_slice(&(magic | 0x80000).to_le_bytes());
                buf[16..20].copy_from_slice(&(expanded as u32).to_le_bytes());
            }"""


def sources():
    files = linux.inputs(COMMIT)
    linux.check(linux.stamp(files)['source'] == SOURCE, 'Wrong E1048 source')
    key = 'bench/rust/src/policy.rs'
    for old, new in [
        ('use super::Workload;', '#[path = "policy_delta.rs"] mod delta;\nuse super::Workload;'),
        ('fn append_row(', '#[allow(dead_code)]\nfn append_row('),
        ('        let mut buf = Vec::new();', CACHE),
        ('            push(&mut buf, &done);', PREFIX),
        ('                    append_row(&mut buf, row);', ENCODE),
        ('            let buf = buf.as_flattened_mut();', SIZE),
    ]:
        linux.check(files[key].count(old.encode()) == 1, 'Changed policy driver')
        files[key] = files[key].replace(old.encode(), new.encode())
    files['bench/rust/src/policy_delta.rs'] = linux.regular(CODEC).replace(b'\r\n', b'\n')
    return files


def main(expected):
    files = sources()
    root = Path('.neural').resolve(strict=True)
    dest = root/'delta-e1051'
    path = dest/'trace7-sim'
    receipt = dest/'sources.json'
    if expected:
        data = linux.regular(path)
    else:
        linux.check(not dest.exists(), 'Existing E1051 build')
        with tempfile.TemporaryDirectory(dir=root) as tmp:
            data = linux.compile_actor(Path(tmp), files, False)
    proof = dict(linux.stamp(files), sha256=sha256(data).hexdigest(), bytes=len(data))
    if expected:
        linux.check(proof['sha256'] == expected and json.loads(linux.regular(receipt)) == proof, 'Changed build')
    else:
        dest.mkdir()
        path.write_bytes(data)
        receipt.write_text(json.dumps(proof, sort_keys=True, indent=2))
    print(proof['source'], proof['sha256'], proof['bytes'])


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--check', metavar='SHA256')
    main(cli.parse_args().check)

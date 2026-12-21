"""E963. Private Linux shared-frame transport experiment on pinned E951 sources.

Run on Windows from the operator game/ with the linked script and -IB.
Only the child with a fresh inherited memfd can use the optional transport.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import linux_actor as linux

COMMIT = '3126567b0ded07decf5dc28f722766837d451d42'
SOURCE = '67b01fe62aa328bd46ab331fc742bdae6b94d53b36f3c4b0e2daea49ad5e978e'
CHANNEL = """        let channel = match std::env::var_os("TRACE7_BODY_FD") {
            None => None,
            Some(fd) if self.provisional && !self.cache_lists
                && spec.forced_passes && spec.current_links && !spec.structured_runs
                && !spec.linked_choices && width == 384 && spec.games == 432 => {
                let id = fd.to_str().and_then(|s| s.parse::<u32>().ok())
                    .filter(|i| *i > 2).ok_or("Bad shared frame FD")?;
                let path = format!("/proc/self/fd/{id}");
                let link = std::fs::read_link(&path).map_err(|e| e.to_string())?;
                if link != std::path::Path::new("/memfd:trace7-e963 (deleted)") {
                    return Err("Expected private frame buffer".into());
                }
                let file = std::fs::OpenOptions::new().write(true).open(path)
                    .map_err(|e| e.to_string())?;
                let info = file.metadata().map_err(|e| e.to_string())?;
                if !info.is_file() || info.len() != 16 << 20 {
                    return Err("Bad shared frame size".into());
                }
                Some(file)
            }
            _ => return Err("Expected full shadow manual-compact-9-pass".into()),
        };
        let magic = MAGIC + 0x40000 * u32::from(channel.is_some())"""

SEND = """            // The header publishes a complete body. The sole writer waits
            // for the entire matching answer before reusing the buffer.
            let packet = if let Some(file) = &channel {
                use std::os::unix::fs::FileExt;
                if len > 16 << 20 {
                    return Err("Shared frame too large".into());
                }
                file.write_all_at(&buf[16..], 0).map_err(|e| e.to_string())?;
                &buf[..16]
            } else {
                &buf[..]
            };
            output
                .write_all(packet)"""


def sources(commit=COMMIT, source=SOURCE, channel=CHANNEL, send=SEND):
    files = linux.inputs(commit)
    linux.check(linux.stamp(files)['source'] == source, 'Wrong base actor')
    key = 'bench/rust/src/policy.rs'
    for old, new in [('        let magic = MAGIC', channel), ('            output\n                .write_all(buf)', send)]:
        linux.check(files[key].count(old.encode()) == 1, 'Changed simulator interface')
        files[key] = files[key].replace(old.encode(), new.encode())
    return files


def main(expected, *, files=None, study='map-e963'):
    linux.check(study in ('map-e963', 'map-e974'), 'Unexpected actor study')
    if files is None:
        files = sources()
    root = Path('.neural').resolve(strict=True)
    dest = root/study
    path = dest/'trace7-sim'
    receipt = dest/'sources.json'
    if expected:
        data = linux.regular(path)
    else:
        linux.check(not dest.exists(), 'Existing actor')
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

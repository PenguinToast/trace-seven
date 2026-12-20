"""E861. Build an isolated comparison actor with both transport modes.

From game/ on Windows use python -IB bench/neural/board_actor.py.
Add --sharded to prepare each row on its owning simulator thread.
Uses E860's pinned normalized sources and the offline MUSL compiler.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import linux_actor as linux


COMMIT = '96e321aa9eb40432c5095da4efa807f540039ce7'
SOURCE = '2f29c2b04bdb1b6c01c01eaa1294a6fd0e5401e279981717cf65c70d9b1f9b90'


def patch(files, sharded=False):
    key = 'bench/rust/src/policy.rs'
    new = files[key].decode()

    def replace(old, updated):
        nonlocal new
        linux.check(new.count(old) == 1, 'Unexpected policy interface')
        new = new.replace(old, updated)

    replace('use super::Workload;', 'use super::Workload;\nmod board_reuse;')
    replace('        let magic = MAGIC', '''        let mut reuse = match std::env::var_os("TRACE7_BOARD_REUSE") {
            None => None,
            Some(value) if value == "1" && self.provisional && !self.cache_lists
                && spec.forced_passes && spec.current_links && !spec.structured_runs
                && !spec.linked_choices && width == 384 && spec.games == 432 => {
                Some(board_reuse::Boards::new())
            }
            _ => return Err("Expected shadow manual-compact-9-pass".into()),
        };
        let magic = MAGIC + 0x20000 * u32::from(reuse.is_some())''')
    replace('            push(&mut buf, &done);', '''            if let Some(cache) = &mut reuse {
                cache.size = 4 * done.len() as u32;
                push(&mut buf, &[0]);
            }
            push(&mut buf, &done);''')
    replace('                if self.cache_lists {\n                    append_cached_row(',
            '''                if let Some(cache) = &mut reuse {
                    cache.write(&mut buf, row.deal, &row.words)?;
                } else if self.cache_lists {
                    append_cached_row(''')
    replace('            let buf = buf.as_flattened_mut();', '''            let buf = buf.as_flattened_mut();
            if let Some(cache) = &reuse {
                buf[16..20].copy_from_slice(&cache.size.to_le_bytes());
            }''')
    codec = Path('bench/rust/board_reuse.rs').read_bytes().replace(b'\r\n', b'\n')
    if sharded:
        # One cache per live slot. Dropping it on refill prevents any
        # prior deal from becoming the base for an unseen seat.
        replace('struct Slot {', '''struct Slot {
    packet: Option<(board_reuse::Boards, Vec<[u8; 2]>)>,''')
        replace('                        deal: next,', '''                        deal: next,
                        packet: reuse.as_ref().map(|_| (board_reuse::Boards::new(), Vec::new())),''')
        replace('        std::mem::swap(&mut row.actions, &mut encoder.choices);',
                '''        std::mem::swap(&mut row.actions, &mut encoder.choices);
        if let Some((cache, packet)) = &mut row.packet {
            packet.clear();
            cache.size = 0;
            cache.write(packet, row.deal, &row.words)?;
        }''')
        replace('                    cache.write(&mut buf, row.deal, &row.words)?;',
                '''                    let (local, packet) = row.packet.as_ref().ok_or("Missing prepared board")?;
                    cache.size = cache.size.checked_add(local.size).ok_or("Oversize frame")?;
                    buf.extend_from_slice(packet);''')
        for old, value in [(b'Vec::new(); 432 * 2', b'Vec::new(); 2'),
                           (b'previous[deal * 2 + words[4]', b'previous[words[4]')]:
            linux.check(codec.count(old) == 1, 'Changed board cache')
            codec = codec.replace(old, value)
    return files | {key: new.encode(), 'bench/rust/src/policy/board_reuse.rs': codec}


def build(sharded=False):
    base = linux.inputs(COMMIT)
    linux.check(linux.stamp(base)['source'] == SOURCE, 'Wrong E860 source')
    files = patch(base, sharded)
    root = Path('.neural').resolve(strict=True)
    dest = root/('board-e861-sharded' if sharded else 'board-e861')
    linux.check(not dest.exists(), 'Output already exists')
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        data = linux.compile_actor(Path(tmp), files, False)
    proof = dict(linux.stamp(files), sha256=sha256(data).hexdigest(), bytes=len(data))
    dest.mkdir()
    (dest/'trace7-sim').write_bytes(data)
    (dest/'sources.json').write_text(json.dumps(proof, sort_keys=True, indent=2))
    print(proof['source'], proof['sha256'])


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--sharded', action='store_true')
    build(cli.parse_args().sharded)

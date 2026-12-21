"""E917. Count exact original inbox maxima during E807's pre-union visit.

CPU only, from the operator's game directory with the linked source script:
python -IB bench/neural/peak_fusion.py E849_ATTEMPT a b
Build only in a disposable directory. No installed worker or ABI changes.
"""
import argparse
import ctypes as ct
import gc
from hashlib import sha256
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
from time import perf_counter, process_time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from stream_linux import SOURCES, probe, require


def edit(source, old, new):
    require(source.count(old) == 1, 'Unexpected E807 hook: '+old)
    return source.replace(old, new)


def fuse(sources):
    """Return a private source variant, keeping the original input and table layout."""
    union = sources['union_pack.rs']
    union = edit(union, '    inbox: Vec<usize>,', '''    inbox: Vec<usize>,
    deliveries: Vec<[u16; 2]>,
    peaks: [usize; 2],''')
    union = edit(union, '            for row in rows {', '''            // All real board rows are visited once, even duplicate senders.
            // Padding repeats the last step and never enters this loop.
            self.deliveries.clear();
            self.deliveries.resize(rows.len(), [0; 2]);
            for (sender, row) in rows.iter().enumerate() {
                for (channel, &target) in row[20..22].iter().enumerate() {
                    let dst = if target == 0 { sender } else { target as usize - 1 };
                    let count = &mut self.deliveries.get_mut(dst)?[channel];
                    *count += 1; // At most i16::MAX pieces per observation.
                    self.peaks[channel] = self.peaks[channel].max(*count as usize);
                }''')
    union = edit(union, '    offsets: &mut [[i32; 3]],\n) -> Option<()> {',
                 '    offsets: &mut [[i32; 3]],\n) -> Option<[usize; 2]> {')
    union = edit(union, '    Some(())\n}\n\n/// Return 1 on success,',
                 '    Some(group.peaks)\n}\n\n/// Return 1 on success,')
    # The instrumented internal function is never exported as the old ABI.
    union = edit(union, '#[unsafe(no_mangle)]\npub unsafe extern "C" fn trace7_encoder_pack_v1(',
                 'pub(super) unsafe fn encode_chunk(')
    union = edit(union, '    offsets: *mut [i32; 3],', '    offsets: *mut [i32; 3],\n    peaks: &mut [usize; 2],')
    union = edit(union, '    if result.is_some() { 1 } else { -1 }',
                 '    if let Some(counts) = result { *peaks = counts; 1 } else { -1 }')
    union = edit(union, '            trace7_encoder_pack_v1(', '            encode_chunk(')
    union = edit(union, '                offsets.as_mut_ptr(),', '                offsets.as_mut_ptr(), &mut [0; 2],')

    stream = sources['compact_stream.rs']
    stream = edit(stream, 'struct Tables {', 'struct Tables {\n    peaks: [usize; 2],')
    stream = edit(stream, 'union_pack::trace7_encoder_pack_v1(', 'union_pack::encode_chunk(')
    stream = edit(stream, '                self.offsets.as_mut_ptr(),',
                  '                self.offsets.as_mut_ptr(), &mut self.peaks,')
    stream = edit(stream, '        dense += scratch.board.len() - 1;', '''        for c in 0..2 {
            out.peaks[c] = out.peaks[c].max(scratch.peaks[c]);
        }
        dense += scratch.board.len() - 1;''')
    # A rejected chunk publishes no handle. There is no mutable cross-call state.
    stream += '''
/// # Safety
/// Supply a live owner from this library and two aligned writable usize slots.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn trace7_inbox_peaks_v1(handle: *const c_void, out: *mut usize) -> i32 {
    if handle.is_null() || out.is_null() || !out.is_aligned() {
        return 0;
    }
    unsafe { out.cast::<[usize; 2]>().write((*handle.cast::<Tables>()).peaks) };
    1
}
'''
    return sources | {'compact_stream.rs': stream, 'union_pack.rs': union}


def build(folder, fused, *, tests=False):
    sources = {k: (HERE.parent/'rust'/k).read_bytes().replace(b'\r\n', b'\n') for k in SOURCES}
    require({k: sha256(v).hexdigest() for k, v in sources.items()} == SOURCES, 'Changed E807 sources')
    strings = {k: raw.decode() for k, raw in sources.items()}
    folder.mkdir()
    for name, src in (fuse(strings) if fused else strings).items():
        (folder/name).write_bytes(src.encode())
    flags = ['rustc', '--edition', '2024', '-O', '-C', 'codegen-units=1']
    if tests:
        exe = folder/('check.exe' if os.name == 'nt' else 'check')
        subprocess.run([*flags, '--test', 'compact_stream.rs', '-o', exe], cwd=folder, check=True)
        subprocess.run([exe, '--test-threads=1'], cwd=folder, check=True)
    path = folder/('compact_stream.dll' if os.name == 'nt' else 'libcompact_stream.so')
    subprocess.run([*flags, '--crate-type', 'cdylib', 'compact_stream.rs', '-o', path], cwd=folder, check=True)
    return path


def reader(path):
    lib = ct.PyDLL(str(path.resolve(strict=True)))
    read = lib.trace7_inbox_peaks_v1
    read.argtypes = [ct.c_void_p, ct.POINTER(ct.c_size_t)]
    read.restype = ct.c_int
    return read


def capture(attempt, arm):
    import completed_stage as replay
    frames, results = replay.capture(attempt, arm)
    storage = replay.Frames()
    pending = {}
    for done, data, meta, seats, moves, output, width in frames:
        for i in done:
            for side in replay.native.SEATS:
                pending[i, side][-1][0][3] = 1 if results[i]['winner'] == side else -1
        if seats:
            rows = storage.retain(data, meta)
            replay.baseline._record(pending, seats, rows, moves, output.copy(), width, False)
    histories = [pending[k] for k in sorted(pending)]
    seqs, masks, rollout, behavior, count, _ = replay.native._prepare_credit(results, histories, 432, False, None)
    require(not masks, 'Unexpected supervision')
    return storage, seqs, dict(rollout=rollout.hexdigest(), behavior=behavior.hexdigest(), decisions=count,
                               rows=sum(len(s.rows) for s in seqs))


def measure(storage, seqs, library, fused):
    import descriptor_stage as base
    import stream_epoch
    import streaming_resident as stream

    # Both sides retain descriptor construction, checked scatter, layout and
    # CPU tensor copies. Only the extra inbox pass changes.
    run, free = stream._bindings(library)
    counts = (ct.c_size_t * 2)()
    read = reader(library) if fused else None

    def pack(*args):
        handle = run(*args)
        if handle and read is not None and read(handle, counts) != 1:
            free(handle)
            raise ValueError('Rejected inbox counts')
        return handle

    gc.collect()
    with patch.object(stream, '_bindings', return_value=(pack, free)):
        start, cpu = perf_counter(), process_time()
        layout = storage.stage(seqs, base.SPEC, 'cpu', library)
        built = perf_counter()
        peaks = list(counts) if fused else stream_epoch.peaks(seqs)
        end, used = perf_counter(), process_time() - cpu
    proof = dict(tables=base.fingerprint(layout), peaks=peaks)
    return proof, dict(build_s=built-start, extra_s=end-built, stage_s=end-start, cpu_s=used)


def compare(attempt, arm, control, candidate):
    import streaming_resident as stream
    storage, seqs, evidence = capture(attempt, arm)
    # Require the current pinned DLL's output as well as the matched rustc build.
    gold, _ = measure(storage, seqs, stream.LIBRARY, False)
    paths = {'A': control, 'B': candidate}
    for code, path in paths.items():
        proof, _ = measure(storage, seqs, path, code == 'B')
        require(proof == gold, 'Changed PPO layout or counts during warmup')
    order = 'ABBABAAB' if arm == 'a' else 'BAABABBA'
    trials = []
    for code in order:
        proof, times = measure(storage, seqs, paths[code], code == 'B')
        require(proof == gold, 'Changed PPO layout or counts during timing')
        trials.append(dict(arm=code, **times))
    means = {code: {field: statistics.mean(t[field] for t in trials if t['arm'] == code)
                    for field in times} for code in paths}
    print(json.dumps(dict(tape=arm, **evidence, **gold, means=means, trials=trials), allow_nan=False), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('attempt', type=Path)
    parser.add_argument('arms', nargs='+', choices=('a', 'b'))
    args = parser.parse_args()
    require(len(set(args.arms)) == len(args.arms), 'Repeated tape')
    # Run the loader in a child so Windows releases DLLs before scratch cleanup.
    with tempfile.TemporaryDirectory(prefix='e917-') as tmp:
        root = Path(tmp).resolve()
        paths = [build(root/name, flag) for name, flag in (('control', False), ('fused', True))]
        env = dict(os.environ, CUDA_VISIBLE_DEVICES='-1', OMP_NUM_THREADS='1',
                   MKL_NUM_THREADS='1', OPENBLAS_NUM_THREADS='1')
        command = """import sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import peak_fusion as test
import torch
torch.set_num_threads(1)
test.require(not torch.cuda.is_available(), 'Expected CPU only')
control, candidate, attempt = map(Path, sys.argv[2:5])
for path in (control, candidate):
    test.probe(path)
for arm in sys.argv[5:]:
    test.compare(attempt, arm, control, candidate)"""
        subprocess.run([sys.executable, '-IB', '-c', command, HERE, *paths, args.attempt.resolve(strict=True),
                        *args.arms], env=env, check=True)


if __name__ == '__main__':
    main()

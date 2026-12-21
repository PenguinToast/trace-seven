"""Exercise all private E1041 projections against the full frozen TS encoder.

Run this module with Python -IB on Linux from the operator game directory.
Use the E878 changing-position exercise, explicitly enabling direct packing.
The signed CLI also checks this condition at open and seal during full games.
"""
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lean_verifier as lean
from verified_referee import BASE, GAME, digest, read, replace, require


def probe():
    # Resolve the fixture imports before moving the driver into a temporary
    # directory. The reference and all candidates use the same live fixture.
    source = read(GAME/'bench/rust/audit_compact_probe.ts').replace(b'\r\n', b'\n')
    source = source.replace(b"from '../../", b"from '"+GAME.as_posix().encode()+b"/")
    source = replace(source, b"resolve('.neural/audit-e878/source/bench/rust', filename)",
                     b"resolve(filename)")
    source = replace(source, b"const oracle = await load('tensor.ts'), direct = await load('tensor_direct.ts')",
                     b"""const oracle = await load(process.argv[2]), direct = await load(process.argv[3])
const { auditLabels } = await import(pathToFileURL(process.argv[4]).href)
auditLabels.render = false
let checks = 0""")
    source = replace(source, b'  const actual = pack(v, previous, index)',
                     b'  const actual = pack(v, previous, index)\n  checks++')
    source = replace(source, b"v.phase = 'access'", b"""// Duplicate hidden placeholders have no selectable identity.
v.corp.hand = [{ uid: 'private' }, { uid: 'private' }]
v.actions = [option({ card: 'child', target: 'b', triggerSubject: 'a', server: 'hq' }),
  option({ card: 'child', triggerSubject: 'a', server: 'rd' }),
  option({ card: 'child', fixedServer: 'rd' }), option({ mode: 'hq' })]
for (let i = 0; i < v.actions.length; i++) compare(i)
v.phase = 'access'""")
    return source + b'\nassert.equal(checks, 10)\n'


def run():
    runtime = Path('.neural/cloud-a/bun').absolute()
    read(runtime, lean.relay.RUNTIME)
    with TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        folder = root/'overlay'
        folder.mkdir()
        commands = lean.build(folder)
        driver = root/'probe.ts'
        driver.write_bytes(probe())
        print('Probe', digest(read(driver)))
        for label, command in zip(lean.ARMS, commands, strict=True):
            tree = command.parents[2]
            result = subprocess.check_output([runtime, driver, folder/BASE/lean.TENSOR,
                                              tree/lean.TENSOR, tree/'engine/messages.ts'])
            require(result.startswith(b'Matched direct packing'), 'Missing probe verdict')
            print(label, result.decode().strip())


if __name__ == '__main__':
    run()

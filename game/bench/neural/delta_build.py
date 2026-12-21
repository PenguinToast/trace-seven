"""E1051. Build and test the decoder twice with the offline Linux compiler."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from offset_linux import RUSTC, VERSION, TARGET, FLAGS, require


def build():
    root = Path('.neural').absolute()
    dest = root/'restore-e1051'
    require(root.resolve(strict=True) == root and not dest.exists(), 'Use a fresh private output')
    env = dict(PATH='/usr/bin:/bin', LC_ALL='C')
    version = subprocess.check_output([RUSTC, '-vV'], text=True, env=env).splitlines()
    require(version[0] == VERSION and 'host: '+TARGET in version, 'Wrong offline compiler')
    sources = {name: (HERE.parent/'rust'/name).read_bytes().replace(b'\r\n', b'\n')
               for name in ('policy_restore.rs', 'policy_delta.rs')}
    libraries = []
    for i in range(2):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for name, data in sources.items():
                (folder/name).write_bytes(data)
            cmd = [RUSTC, 'policy_restore.rs', *FLAGS]
            if not i:
                subprocess.run([*cmd, '--test', '-o', 'tests'], cwd=folder, env=env, check=True)
                subprocess.run([folder/'tests'], cwd=folder, env=env, check=True)
            subprocess.run([*cmd, '--crate-type', 'cdylib'], cwd=folder, env=env, check=True)
            libraries.append((folder/'libpolicy_restore.so').read_bytes())
    require(libraries[0] == libraries[1], 'Non-reproducible build')
    proof = dict(files={k: sha256(v).hexdigest() for k, v in sources.items()},
                 sha256=sha256(libraries[0]).hexdigest(), rustc=VERSION, flags=FLAGS)
    dest.mkdir()
    (dest/'libpolicy_restore.so').write_bytes(libraries[0])
    (dest/'sources.json').write_text(json.dumps(proof, indent=2, sort_keys=True))
    print(proof)


if __name__ == '__main__':
    build()

#!/bin/bash
# From repository root in WSL: bash desktop/setup/stage.sh "$WINDOWS_BUILD_DIRECTORY"
set -eu -o pipefail
out=${1:?pass a new absolute Windows-mounted build directory}
[[ $out == /mnt/?/* ]]
mkdir "$out"
mkdir "$out/integration" "$out/desktop"
cp LICENSE LICENSE.FreeHand desktop/setup/{backend.sh,requirements.txt,setup.nsi} skills/swarm/SKILL.md "$out/"
cp integration/*.{js,css,py,inc} "$out/integration/"
cp -r examples "$out/"
cp -r desktop/{src,assets,build.rs,Cargo.lock,Cargo.toml} "$out/desktop/"
cp desktop/assets/freehand.ico "$out/"
CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=/builder" cargo build --locked --target x86_64-unknown-linux-musl --release
cp target/x86_64-unknown-linux-musl/release/freehand-tree "$out/"
# Validate on a disposable, pinned upstream copy. End users need neither Node nor Rust.
check=$(mktemp -d)
trap 'rm -rf -- "$check"' EXIT
uv venv --no-config -q --python /usr/bin/python3 "$check/py"
uv pip sync --no-config --require-hashes --only-binary :all: --python "$check/py/bin/python" --default-index https://pypi.org/simple "$out/requirements.txt" -q
HOME=$check PATH="$check/py/bin:$out:$PATH" python3 -B "$out/integration/install.py"
HOME=$check "$check/py/bin/python" -I tests/time_machine.py
HOME=$check "$check/py/bin/python" -I tests/chat_history.py
HOME=$check "$check/py/bin/python" -I tests/media_web.py
HOME=$check "$check/py/bin/python" -I tests/model_usage.py
"$check/py/bin/python" -I - <<'PY' >"$out/integration/js.sha256.json"
from pathlib import Path
import hashlib, json, freehand
web = Path(freehand.__file__).parent / 'web'
print(json.dumps({'web/' + p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in web.glob('*.js')}))
PY
(
  cd "$out/desktop"
  target=$(realpath -m "${WINDOWS_TARGET:-target}")
  win_target=$(wslpath -w "$target")
  userprofile=$(cmd.exe /d /c 'echo %USERPROFILE%' | tr -d '\r')
  export CARGO_ENCODED_RUSTFLAGS='-Ctarget-feature=+crt-static'$'\x1f'"--remap-path-prefix=$userprofile=C:\builder"
  export WSLENV="CARGO_ENCODED_RUSTFLAGS/w${WSLENV:+:$WSLENV}"
  cargo.exe test --release --locked --target-dir "$win_target"
  cargo.exe build --release --locked --target-dir "$win_target"
  cp "$target/release/freehand-desktop.exe" ../
  cmp "$target/release/freehand-desktop.exe" ../freehand-desktop.exe
  if objdump -p ../freehand-desktop.exe | grep -i 'DLL Name: VCRUNTIME'; then
    echo 'Unexpected dynamic MSVC dependency.' >&2; exit 1
  fi
)

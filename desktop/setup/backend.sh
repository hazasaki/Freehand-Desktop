#!/bin/bash
# Run as the default Ubuntu user. Never patch the user's uv tool or shell files.
set -euo pipefail
umask 077
export PATH=/usr/bin:/bin
export LANG=C.UTF-8
if (( EUID == 0 )); then echo 'Finish creating a non-root Ubuntu account first.' >&2; exit 42; fi
if [[ $(uname -m) != x86_64 || $(uname -r) != *WSL2* ]]; then echo 'Ubuntu on WSL2 x64 is required.' >&2; exit 43; fi
for cmd in curl git python3 ss setpriv flock /bin/kill; do
    command -v "$cmd" >/dev/null || exit 44
done
[[ -s /etc/ssl/certs/ca-certificates.crt ]] || exit 44
[[ ${1:-} != --check ]] || exit 0
base="$HOME/.local/share/freehand-desktop"
mkdir -p "$base" "$HOME/.freehand/skills/swarm"
exec 9>"$base/setup.lock"
flock -n 9 || { echo 'Another setup is running.' >&2; exit 1; }
work=$(mktemp -d)
release=$(mktemp -d "$base/runtime.XXXXXXXX")
cleanup() {
    rm -rf -- "$work"
    if [[ $(readlink "$base/current" || :) != "$release" ]]; then rm -rf -- "$release"; fi
}
trap cleanup EXIT
fetch() {
    curl --disable --fail --silent --show-error --proto '=https' --proto-redir '=https' --location --connect-timeout 15 --max-time 240 --retry 2 -o "$work/$1" "$2"
    (cd "$work"; echo "$3  $1" | sha256sum -c -)
}
echo 'Preparing an isolated FreeHand 0.1.5 environment...'
fetch uv.tar.gz https://github.com/astral-sh/uv/releases/download/0.11.16/uv-x86_64-unknown-linux-musl.tar.gz 1bc4be1be0a000f893b0d1db97906cf392b63fa22fda9a0ecf33d0d4bbb4bc9a
tar -xzf "$work/uv.tar.gz" -C "$work" --strip-components=1 uv-x86_64-unknown-linux-musl/uv
export UV_LINK_MODE=copy UV_NO_CONFIG=1 UV_NO_PYTHON_DOWNLOADS=1 UV_NO_PROGRESS=1 UV_CACHE_DIR="$work/cache"
"$work/uv" venv -q --python /usr/bin/python3 "$release"
"$work/uv" pip sync --require-hashes --only-binary :all: --python "$release/bin/python" --default-index https://pypi.org/simple requirements.txt
echo 'Installing Jujutsu and Swarm...'
fetch jj.tar.gz https://github.com/jj-vcs/jj/releases/download/v0.48.0/jj-v0.48.0-x86_64-unknown-linux-musl.tar.gz 8b9f6a597d9c06a6e12cc4462438ce0b19c8bf493344423f8d66a099601ffd2e
tar -xzf "$work/jj.tar.gz" -C "$release/bin" ./jj ./LICENSE
install -m755 freehand-tree "$release/bin/"
export PATH="$release/bin:$PATH"
jj --version
python -B integration/install.py
freehand-tree plan examples/tasks
skill="$HOME/.freehand/skills/swarm/SKILL.md"
# Replace only a known, unmodified bundled skill. Never follow an existing symlink.
if [[ ! -L $skill ]]; then
    if [[ ! -e $skill ]]; then
        install -m600 SKILL.md "$skill"
    elif [[ -f $skill && $(sha256sum < "$skill" | cut -d' ' -f1) == 1b7de6771867c167fe9fd829d46049b6e411dc53fc88201df59173644ab2e83d ]]; then
        cp "$skill" "$release/swarm-skill.previous"
        next=$(mktemp "${skill}.XXXXXXXX")
        install -m600 SKILL.md "$next"
        mv -T "$next" "$skill"
    fi
fi
ln -s "$release" "$release.next"
mv -Tf "$release.next" "$base/current"
echo 'Freehand Desktop backend ready.'

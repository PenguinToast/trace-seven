# Load before "mise activate zsh" so the first shell snapshot has the tools.
# Do not source scripts or run git commands from a candidate checkout.
_trace7_worktree_mise() {
  emulate -L zsh
  local base=$HOME/.codex/worktrees main=$HOME/workspace/personal/netrunner
  local mise_bin=$HOME/.local/bin/mise root admin file state trusted
  local -a inputs=(mise.toml mise.lock game/rust/kache.toml)

  # Leave the user's mise state alone outside a matching checkout.
  if [[ -n ${TRACE7_MISE_STATE-} && ${MISE_STATE_DIR-} == "$TRACE7_MISE_STATE" ]]; then
    unset TRACE7_MISE_STATE MISE_STATE_DIR MISE_PARANOID
  fi
  [[ "$PWD/" == "$base/"*/netrunner/* ]] || return 0
  [[ -z ${MISE_STATE_DIR+x} && -z ${MISE_PARANOID+x} ]] || return 0
  local relative=${PWD#"$base/"}
  root=$base/${relative%%/*}/netrunner
  [[ "$PWD/" == "$root/"* && $root == ${root:A} && $main == ${main:A} ]] || return 0

  # Require both halves of Git's worktree registration in this repository.
  [[ -f $root/.git && ! -L $root/.git && -f $main/.git/HEAD ]] || return 0
  [[ $(<"$main/.git/HEAD") == 'ref: refs/heads/main' ]] || return 0
  admin=$(<"$root/.git")
  [[ $admin == 'gitdir: '* ]] || return 0
  admin=${admin#gitdir: }
  [[ ${admin:h} == "$main/.git/worktrees" && $admin == ${admin:A} ]] || return 0
  [[ -f $admin/gitdir && $(<"$admin/gitdir") == "$root/.git" ]] || return 0
  [[ -f $admin/commondir && $(<"$admin/commondir") == ../.. ]] || return 0

  for file in $inputs; do
    local candidate=$root/$file reference=$main/$file
    [[ -f $candidate && $candidate == ${candidate:A} && -f $reference && $reference == ${reference:A} ]] || return 0
    /usr/bin/cmp -s "$reference" "$candidate" || return 0
  done
  # The trusted checkout must still be on main with the reviewed files.
  trusted=$(
    builtin cd -q "$main" || exit 1
    /usr/bin/git --no-optional-locks diff --quiet --no-ext-diff --no-textconv HEAD -- $inputs || exit 1
    CI=false MISE_YES=0 "$mise_bin" trust --show
  ) || return 0
  [[ $trusted == '~/workspace/personal/netrunner: trusted' ]] || return 0

  # Normal mise trust covers a directory. Use file hashes in a private store
  # so no path-based grants leak into ordinary mise sessions.
  state=$(/usr/bin/getconf DARWIN_USER_TEMP_DIR) || return 0
  [[ -d $state && -O $state ]] || return 0
  state=${state%/}/trace7-mise-state
  [[ ! -L $state ]] || return 0
  (builtin cd -q / && MISE_STATE_DIR="$state" MISE_PARANOID=1 \
    "$mise_bin" trust --quiet "$root/mise.toml") || return 0
  # A concurrent edit during trust must not activate an unchecked config.
  for file in $inputs; do
    /usr/bin/cmp -s "$main/$file" "$root/$file" || return 0
  done
  export TRACE7_MISE_STATE=$state MISE_STATE_DIR=$state MISE_PARANOID=1
}
autoload -Uz add-zsh-hook
add-zsh-hook chpwd _trace7_worktree_mise
_trace7_worktree_mise

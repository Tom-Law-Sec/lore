#!/usr/bin/env bash
# Simulate a user service upgrade. No live services, network or learner data.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/home" PATH="$tmp/bin:$PATH"
mkdir -p "$tmp/bin" "$tmp/package/web"
cp "$(dirname "$0")/../install.sh" "$tmp/package/"
cd "$tmp/package"
touch web/index.html
printf '#!/bin/sh\nexit 0\n' > lore-api
cat >"$tmp/bin/systemctl" <<'STUB'
#!/bin/bash
set -eu
if [[ $2 == restart && -f $HOME/fail-restart ]]; then
  rm "$HOME/fail-restart"
  exit 1
fi
STUB
cat >"$tmp/bin/curl" <<'STUB'
#!/bin/bash
[[ $* == *--retry* ]] || exit 7
if [[ -f $HOME/fail-health ]];then exit 7;fi
echo '{"service":"lore-api","status":"ok"}'
STUB
chmod +x lore-api "$tmp/bin/"*
unit="$HOME/.config/systemd/user/lore.service"
link="$HOME/.local/share/lore/current"
key="$HOME/.config/lore/access.key"
bash install.sh --https https://first.example.org
original=$(readlink "$link")
cp "$unit" "$tmp/expected"
cp "$key" "$tmp/key"
for failure in restart health;do
  touch "$HOME/fail-$failure"
  if LORE_PORT=8881 bash install.sh --local >"$tmp/log" 2>&1;then exit 1;fi
  grep -q 'Restored the previous release' "$tmp/log"
  rm -f "$HOME/fail-$failure"
  cmp "$unit" "$tmp/expected"
  cmp "$key" "$tmp/key"
  test "$original" = "$(readlink "$link")"
done
bash install.sh --foreground
test "$original" = "$(readlink "$link")"
echo 'Upgrade rollback and foreground isolation passed'

#!/usr/bin/env bash
# Install the prebuilt release for an unprivileged Linux user.
set -euo pipefail
umask 077
cd -- "$(dirname -- "$0")"
fail(){ printf '%s\n' "$*" >&2; exit 1; }
[[ $EUID != 0 ]] || fail "Run as your dedicated Lore user, without sudo."
[[ $(uname -sm) == 'Linux x86_64' ]] || fail "Use the Linux x86_64 bundle."
for cmd in openssl curl python3 install; do command -v "$cmd" >/dev/null || fail "Install $cmd first."; done
[[ -x lore-api && -f web/index.html ]] || fail "Extract the server release, then run its install.sh."
mode=${1:---local}
origin=${2:-}
port=${LORE_PORT:-8880}
[[ $port =~ ^[1-9][0-9]{3,4}$ && $port -le 65535 && $port -ge 1024 ]] || fail "Invalid LORE_PORT"
case "$mode" in
  --tailscale)
    command -v tailscale >/dev/null || fail 'Install Tailscale and sign in first.'
    origin=https://$(tailscale status --json | python3 -c 'import json,sys; print(json.load(sys.stdin)["Self"]["DNSName"].rstrip("."))')
    ;;
  --local|--foreground) origin='' ;;
  --https) [[ -n $origin ]] || fail "Supply the public HTTPS origin." ;;
  *) fail 'Usage: ./install.sh [--local | --tailscale | --https https://learn.example.org | --foreground]' ;;
esac
if [[ -n $origin ]]; then
  [[ $origin =~ ^https://[a-z0-9][a-z0-9.-]*[a-z0-9](:[1-9][0-9]{0,4})?$ ]] || fail 'Supply a lowercase HTTPS origin without a trailing slash.'
fi
root="$HOME/.local/share/lore"
cfg="$HOME/.config/lore"
unit="$HOME/.config/systemd/user/lore.service"
if [[ $mode != --foreground ]]; then
  systemctl --user show-environment >/dev/null || fail 'Start a user systemd session or use --foreground.'
  if [[ -e $unit ]] && ! grep -Fxq '# Managed by Lore installer' "$unit"; then fail 'Existing unrelated lore.service found.';fi
fi
if curl -sS --noproxy '*' --max-time 1 "http://127.0.0.1:$port/health" >/dev/null 2>&1; then
  if [[ $mode == --foreground || ! -f $unit ]] || ! grep -Fxq "ExecStart=%h/.local/share/lore/current/lore-api 127.0.0.1:$port" "$unit" || ! systemctl --user is-active --quiet lore.service; then
    fail "Port in use. Set LORE_PORT."
  fi
fi
if [[ ! -d $root/accounts ]]; then
  # Subscription sign-in from the app. The access key protects it. Delete the file to turn it off.
  install -d -m700 "$root" "$root/accounts"
  : > "$root/accounts/enabled"
fi
install -d -m700 "$cfg" "$root" "$root/accounts" "$root/data"
key="$cfg/access.key"
if [[ ! -e $key ]]; then
  # Rename last. An interrupted run would leave an empty key that blocks every retry.
  openssl rand -hex 32 > "$key.new"
  mv -n "$key.new" "$key"
fi
chmod 600 "$key"
[[ $(<"$key") =~ ^[0-9a-fA-F]{64}$ ]] || fail 'Invalid access key. Preserve it and check the installation.'
stage=$(mktemp -d "$root/release.$(date +%Y%m%d-%H%M%S).XXXX")
previous=$(readlink "$root/current" || true)
install -m700 lore-api "$stage/lore-api"
cp -R web "$stage/web"
if [[ -d scripts ]]; then cp -R scripts "$stage/scripts";fi
if [[ -f LICENSE ]]; then cp LICENSE "$stage/LICENSE";fi
printf 'Your private access key is in %s\n' "$key"
if [[ $mode == --foreground ]]; then
  cd "$root/data"
  unset LORE_ORIGIN LORE_UNIX_SOCKET
  export LORE_DATABASE_URL="sqlite://lore.db?mode=rwc" LORE_KEY_FILE="$key" LORE_WEB_DIST="$stage/web"
  exec "$stage/lore-api" "127.0.0.1:$port"
fi
mkdir -p "$(dirname "$unit")"
unit_new=$(mktemp "$unit.XXXXXXXX")
trap 'rm -f -- "$unit_new"' EXIT
if [[ -f $unit ]]; then cp "$unit" "$stage/previous.service";fi
cat > "$unit_new" <<UNIT
# Managed by Lore installer
[Unit]
Description=Lore private learning server
After=network.target

[Service]
WorkingDirectory=%h/.local/share/lore/data
ExecStart=%h/.local/share/lore/current/lore-api 127.0.0.1:$port
Environment=LORE_WEB_DIST=%h/.local/share/lore/current/web
Environment=LORE_DATABASE_URL=sqlite://lore.db?mode=rwc
Environment=LORE_KEY_FILE=%h/.config/lore/access.key
Environment=PATH=%h/.cargo/bin:%h/.local/bin:/usr/local/bin:/usr/bin:/bin
UMask=0077
NoNewPrivileges=yes
LimitCORE=0
TasksMax=512
# Learner programs run inside this service. Contain a runaway one, and keep the
# server up when the kernel stops it.
MemoryMax=4G
OOMPolicy=continue
Restart=on-failure
RestartSec=5
UNIT
if [[ -n $origin ]]; then echo "Environment=LORE_ORIGIN=$origin" >> "$unit_new";fi
printf '\n[Install]\nWantedBy=default.target\n' >> "$unit_new"
ln -s "$stage" "$stage.link"
mv -Tf "$stage.link" "$root/current"
if ! mv -Tf "$unit_new" "$unit" ||
   ! systemctl --user daemon-reload ||
   ! systemctl --user enable lore.service ||
   ! systemctl --user restart lore.service ||
   ! curl --noproxy '*' -fsS --retry 8 --retry-delay 1 --retry-connrefused "http://127.0.0.1:$port/health" |
     python3 -c 'import json,sys; p=json.load(sys.stdin); sys.exit(p.get("service")!="lore-api" or p.get("status")!="ok")'; then
  if [[ -n $previous && -d $previous && -f $stage/previous.service ]]; then
    ln -s "$previous" "$stage.link"
    mv -Tf "$stage.link" "$root/current"
    cp "$stage/previous.service" "$unit_new"
    mv -Tf "$unit_new" "$unit"
    systemctl --user daemon-reload
    systemctl --user restart lore.service
    fail 'Update failed. Restored the previous release and service settings. Check journalctl --user -u lore.service.'
  fi
  fail 'Lore did not start. See journalctl --user -u lore.service'
fi
if [[ $mode == --tailscale ]]; then
  tailscale serve --bg "http://127.0.0.1:$port"
fi
echo "Open ${origin:-http://127.0.0.1:$port}"
echo 'For subscription sign-in install the official tools and follow the README.'

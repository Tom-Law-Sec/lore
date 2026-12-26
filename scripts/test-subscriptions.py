"""Run from the repo root after cargo build --release -p lore-api on Linux.

Only local fake executables run. No provider credentials or network calls.
"""
import json
from pathlib import Path
import secrets
import socket
import subprocess
import tempfile
import time
from urllib import request
from urllib.error import HTTPError

FAKE = """#!/bin/sh
if [ "$1" = logout ]; then rm "$HOME/simulated";exit;fi
case "$2" in
status|--status) test -f "$HOME/simulated" || exit 1;echo 'Logged in using ChatGPT' >&2;exit 0;;
--device-auth) echo 'https://auth.openai.com/codex/device';echo 'ABCD-12345';sleep 1;;
--no-browser) echo 'https://accounts.google.com/test?client_id=test';read -r code;test "$code" = mocktest || exit 1;;
esac
touch "$HOME/simulated"
"""


def check(base, provider):
    session = secrets.token_hex(16)

    def call(action, key=session, code='', origin=base):
        body = json.dumps(dict(action=action, session=key, code=code)).encode()
        headers = {'Authorization': 'Bearer '+token, 'Origin': origin, 'Content-Type': 'application/json'}
        req = request.Request(f'{base}/api/ai/accounts/{provider}', data=body, headers=headers)
        try:
            with request.urlopen(req, timeout=5) as response:
                assert response.headers.get('Cache-Control') == 'no-store'
                return json.load(response)
        except HTTPError as error:
            return error.code

    def wait_for(phase):
        for _ in range(60):
            time.sleep(.1)
            value = call('poll')['phase']
            if value == phase:
                return
            assert value != 'failed', provider
        raise AssertionError((provider, phase))

    assert call('start', origin='https://other.invalid') == 403
    assert not call('status')['connected']
    assert call('start')['phase'] == 'starting'
    assert call('poll', secrets.token_hex(16)) == 404
    wait_for('waiting')
    if provider == 'agy':
        time.sleep(.4)
        assert call('finish', code='mocktest')['phase'] == 'checking'
    wait_for('connected')
    assert call('status')['connected']
    assert call('start')['phase'] == 'starting'
    wait_for('waiting')
    assert call('cancel')['phase'] == 'cancelled'
    assert call('status')['connected']
    assert call('disconnect')['phase'] == 'disconnected'
    assert not call('status')['connected']
    print(provider, 'simulated login, cancelled replacement and logout passed')


with tempfile.TemporaryDirectory() as directory:
    home = Path(directory)
    store = home / '.local/share/lore/accounts'
    store.mkdir(parents=True)
    (store / 'enabled').touch()
    commands = home / '.local/bin'
    commands.mkdir(parents=True)
    for name in ['codex', 'agy']:
        (commands / name).write_text(FAKE)
        (commands / name).chmod(0o700)
    secret=secrets.token_hex(32)
    key=home / 'access.key'
    key.write_text(secret)
    key.chmod(0o600)
    env = dict(LORE_KEY_FILE=str(key), HOME=directory, PATH='/usr/local/bin:/usr/bin:/bin',
               LORE_DATABASE_URL=f'sqlite://{directory}/test.db?mode=rwc',
               LORE_PROVIDERS_FILE=f'{directory}/test.json')
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        addr = f'127.0.0.1:{sock.getsockname()[1]}'
    api = subprocess.Popen(['target/release/lore-api', addr], env=env, stdout=subprocess.DEVNULL)
    try:
        time.sleep(1)
        assert api.poll() is None
        base='http://'+addr
        try:
            request.urlopen(base+'/api/courses')
            raise AssertionError('missing authentication')
        except HTTPError as error:
            assert error.code == 401
            assert error.headers.get('Cache-Control') == 'no-store'
        auth=request.Request(base+'/api/session',method='POST',headers={'Authorization':'Bearer '+secret})
        token=json.load(request.urlopen(auth))['session']
        for name in ['codex', 'agy']:
            check('http://' + addr, name)
        headers = {'Authorization': 'Bearer ' + token}
        try:
            request.urlopen(request.Request(base+'/api/logout', headers=headers))
            raise AssertionError('logout requires POST')
        except HTTPError as error:
            assert error.code == 405
        with request.urlopen(request.Request(base+'/api/courses', headers=headers)) as response:
            assert response.status == 200
        with request.urlopen(request.Request(base+'/api/logout', method='POST', headers=headers)) as response:
            assert response.status == 204
        try:
            request.urlopen(request.Request(base+'/api/courses', headers=headers))
            raise AssertionError('logout did not end session')
        except HTTPError as error:
            assert error.code == 401
    finally:
        api.terminate()
        api.wait()

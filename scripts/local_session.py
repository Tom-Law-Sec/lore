"""Pair local developer checks with a loopback-only Lore server."""
from functools import lru_cache
import http.client
import json
import os
from pathlib import Path


@lru_cache(maxsize=1)
def session():
    path = Path(os.environ.get("LORE_KEY_FILE", "~/.config/lore/access.key")).expanduser()
    client = http.client.HTTPConnection("127.0.0.1", 8880, timeout=5)
    try:
        client.request("POST", "/api/session", headers={"Authorization": "Bearer " + path.read_text().strip()})
        response = client.getresponse()
        if response.status != 200:
            raise RuntimeError("Check LORE_KEY_FILE and the local test server")
        return json.load(response)["session"]
    finally:
        client.close()

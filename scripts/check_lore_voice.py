"""Run against the loopback test API with lore-voice enabled. Only synthetic examples."""
import base64
import io
import json
from local_session import session
import urllib.request
import wave

PHRASES = {
    'en':'Good morning', 'ko':'안녕하세요', 'ja':'こんにちは', 'ar':'صباح الخير',
    'bg':'Добро утро', 'cs':'Dobré ráno', 'da':'Godmorgen', 'de':'Guten Morgen',
    'el':'Καλημέρα', 'es':'Buenos días', 'et':'Tere hommikust', 'fi':'Hyvää huomenta',
    'fr':'Bonjour', 'hi':'नमस्ते', 'hr':'Dobro jutro', 'hu':'Jó reggelt',
    'id':'Selamat pagi', 'it':'Buongiorno', 'lt':'Labas rytas', 'lv':'Labrīt',
    'nl':'Goedemorgen', 'pl':'Dzień dobry', 'pt':'Bom dia', 'ro':'Bună dimineața',
    'ru':'Доброе утро', 'sk':'Dobré ráno', 'sl':'Dobro jutro', 'sv':'God morgon',
    'tr':'Günaydın', 'uk':'Доброго ранку', 'vi':'Xin chào',
}


def call(**payload):
    request = urllib.request.Request("http://127.0.0.1:8880/api/speech",
        json.dumps(payload).encode(), {"Content-Type": "application/json", "Authorization": "Bearer " + session()})
    with urllib.request.urlopen(request, timeout=100) as response:
        return json.load(response)


if __name__ == "__main__":
    for lang, text in PHRASES.items():
        data = base64.b64decode(call(text=text, lang=lang)["wav"])
        with wave.open(io.BytesIO(data)) as wav:
            assert wav.getnframes() > wav.getframerate() / 10
            assert any(wav.readframes(wav.getnframes()))
            print(lang, wav.getnframes(), flush=True)
    silent = base64.b64encode(bytes(32000)).decode()
    assert not call(text="Hello", lang="en", audio=silent).get("match")
    print("Audio generated in all languages and silence rejected.")

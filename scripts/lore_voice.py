"""Single-user Lore speech sidecar. Run in a directory with tts/ and stt/."""
import base64
import difflib
import io
import json
import math
import unicodedata
from http.server import BaseHTTPRequestHandler, HTTPServer

import numpy as np
import soundfile as sf
from faster_whisper import WhisperModel
from supertonic import TTS

LANGS = "en ko ja ar bg cs da de el es et fi fr hi hr hu id it lt lv nl pl pt ro ru sk sl sv tr uk vi".split()
DEVICE = "zh bn ur pa mr te ta gu th fa sw ms tl he kn ml ha yo ne am my uz yue".split()
RATE = 16000


def normalize(text):
    return "".join(c for c in unicodedata.normalize("NFKC", text).casefold()
                   if c.isalnum() or unicodedata.category(c).startswith("M"))


def profile(samples):
    """Estimate relative pitch in voiced frames only, never absolute voice height."""
    if len(samples) < 800:
        return None
    frames = np.lib.stride_tricks.sliding_window_view(samples, 800)[::320]
    energy = np.mean(frames ** 2, axis=1)
    active = np.flatnonzero(energy > max(1e-6, energy.max() * .008))
    if len(active) < 6:
        return None
    pitches = []
    for frame in frames[active]:
        wave = frame - frame.mean()
        corr = np.correlate(wave, wave, "full")[799:1030]
        peaks = np.flatnonzero((corr[1:-1] > corr[:-2]) & (corr[1:-1] >= corr[2:])) + 1
        peaks = peaks[(peaks >= 36) & (corr[peaks] > .43 * corr[0])]
        if peaks.size:
            lag = peaks[np.argmax(corr[peaks])]
            pitches.append(12 * np.log2(RATE / lag))
    if len(pitches) < 10:
        return None
    contour = np.array([np.median(part) for part in np.array_split(pitches, 5)])
    contour -= np.median(contour)
    return (int(active[-1] - active[0]) * .02 + .05, contour.round(1).tolist())


def coaching(reference, attempt):
    if not reference or not attempt:
        return {"tip": "Too little voiced audio for a pitch comparison. Try a longer phrase."}
    duration, expected = reference
    actual, heard = attempt
    tips = []
    if actual > duration * 1.35:
        tips.append("Try linking the words a little faster.")
    elif actual < duration * .73:
        tips.append("Slow down and give each syllable room.")
    delta = (heard[-1] - heard[-2]) - (expected[-1] - expected[-2])
    if abs(delta) >= 2:
        tips.append("Try a more " + ("falling" if delta > 0 else "rising") + " ending to echo the example.")
    elif max(expected) - min(expected) > max(heard) - min(heard) + 2:
        tips.append("Listen for the pitch changes. Your delivery was flatter than the example.")
    else:
        tips.append("Replay and compare where the voice rises and falls. Other accents can sound different.")
    return {"tip": " ".join(tips), "reference": expected, "attempt": heard,
            "seconds": [round(duration, 2), round(actual, 2)]}


def comparable(text, lang):
    clean = normalize(text)
    if lang == "ja":
        # Identical kana sounds can be transcribed in either script.
        clean = "".join(chr(ord(c) - 96) if "ァ" <= c <= "ヶ" else c for c in clean)
    return clean


# Whisper cannot transcribe one or two isolated sounds: it invents whole sentences.
# For those, ask how well the audio fits the target kana compared with similar kana.
ROWS = "あいうえお かきくけこ がぎぐげご さしすせそ ざじずぜぞ たちつてと だぢづでど なにぬねの はひふへほ ばびぶべぼ ぱぴぷぺぽ まみむめも や_ゆ_よ らりるれろ わ___を".split()


# A single sound is compared with every basic kana; longer words only with near slips.
GOJUON = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをん"


def alternatives(target):
    """The target, then every one-sound slip: same row, same vowel, any vowel or ん."""
    found = dict.fromkeys([target] + (list(GOJUON) if len(target) == 1 else []))
    for i, char in enumerate(target):
        near = "あいうえおん"
        for row in ROWS:
            if char in row:
                # Include voiced and semi-voiced neighbours such as は, ば and ぱ.
                column = row.index(char)
                near += row + "".join(other[column] for other in ROWS)
        for swap in near:
            if swap != "_":
                found[target[:i] + swap + target[i + 1:]] = None
    return list(found)


def fit_scores(samples, candidates):
    """Log probability of each kana string given the audio. The audio is encoded once."""
    from faster_whisper.audio import pad_or_trim
    from faster_whisper.tokenizer import Tokenizer
    tokens = Tokenizer(recognizer.hf_tokenizer, True, task="transcribe", language="ja")
    features = recognizer.feature_extractor(samples)
    frames = min(features.shape[-1], 3000)
    encoded = recognizer.encode(pad_or_trim(features))
    scores = {}
    for text in candidates:
        ids = tokens.encode(text)
        probs = recognizer.model.align(encoded, tokens.sot_sequence, [ids], frames,
                                       median_filter_width=7)[0].text_token_probs[:len(ids)]
        # An empty alignment would otherwise score zero and beat every real candidate.
        if not ids or len(probs) != len(ids):
            return {}
        scores[text] = float(np.sum(np.log(np.maximum(probs, 1e-9))))
    return scores


def judge_sounds(samples, target):
    scores = fit_scores(samples, alternatives(target))
    retry = {"tip": "I couldn't hear that clearly. Say it once, close to the microphone."}
    if target not in scores or len(scores) < 2 or not all(map(math.isfinite, scores.values())):
        return retry
    best = max(scores, key=scores.get)
    # Check confidence first. The target is always first in the candidate list,
    # so max alone would award it a pass on a tie.
    if scores[best] <= -5 * len(target) or sum(s == scores[best] for s in scores.values()) != 1:
        return retry
    if len(target) == 1 and len(samples) <= 2 * RATE and scores[best] < -3:
        # A tiny isolated sound can be confused with the start of another.
        # Give the model more context without feeding it the expected answer.
        top = sorted(scores, key=scores.get, reverse=True)[:3]
        if scores[best] - scores[top[1]] <= 1:
            repeated = np.concatenate((samples, np.zeros(int(.15 * RATE), dtype=np.float32), samples))
            pairs = [c * 2 for c in top]
            check = fit_scores(repeated, pairs)
            if set(check) != set(pairs) or not all(map(math.isfinite, check.values())):
                return retry
            first, second = sorted(check, key=check.get, reverse=True)[:2]
            if check[first] <= -10 or check[first] - check[second] < 1:
                return retry
            best = first[0]
            if best == target:
                return {"heard": best, "match": True}
            return {"heard": best, "match": False, "tip": f"That sounded closer to “{best}”. Listen and try “{target}” again."}
    rank = 1 + sum(score > scores[target] for score in scores.values())
    behind = scores[best] - scores[target]
    # Thresholds measured on the recorded kana in lore-web/public/kana.
    if scores[target] > -7 * len(target) and (behind <= 1 or (rank <= 2 and behind <= 2.6)):
        return {"heard": target, "match": True}
    return {"heard": best, "match": False, "tip": f"That sounded closer to “{best}”. Listen and try “{target}” again."}


def recognize(samples, lang, text, free=False):
    quiet = {"tip": "Too quiet or short. Check the microphone and try again."}
    if len(samples) < 2000:
        return quiet
    # Ignore DC offset and long quiet tails without amplifying silence.
    samples = samples - samples.mean()
    frames = samples[:len(samples)//320*320].reshape(-1, 320)
    rms = np.sqrt(np.mean(frames**2, axis=1))
    if (rms > .002).sum() < 3:
        return quiet
    samples *= min(8., .9 / max(.001, float(np.max(np.abs(samples)))))
    # Silence around the speech is what Whisper fills with made-up sentences.
    loud = np.flatnonzero(rms > max(.002, .08 * rms.max()))
    voiced = len(loud) * .02
    samples = samples[max(0, loud[0] - 10) * 320:(loud[-1] + 11) * 320]
    kana = comparable(text, lang)
    if lang == "ja" and not free and len(kana) <= 3 and all("ぁ" <= c <= "ゖ" for c in kana):
        return judge_sounds(samples, kana)
    # Do not prime Whisper with the target. Tight VAD can swallow a single mora.
    short = not free and len(comparable(text, lang)) <= 3
    segments, _ = recognizer.transcribe(samples, language=lang, beam_size=5,
        temperature=0, condition_on_previous_text=False, word_timestamps=True,
        vad_filter=not short, vad_parameters={"min_speech_duration_ms": 80, "speech_pad_ms": 280})
    parts = list(segments)
    heard = "".join(s.text for s in parts).strip()
    # Nobody says more than about 12 written characters a second.
    if not normalize(heard) or len(normalize(heard)) > 12 * voiced + 6 or any(s.avg_logprob < -1 or s.no_speech_prob > .7 for s in parts):
        return {"tip": "I couldn't hear that clearly. Try again in a quieter place."}
    weak = next((w.word.strip() for s in parts for w in (s.words or [])
                 if w.probability < .25 and normalize(w.word)), None)
    if weak and not free:
        return {"tip": f"I’m unsure about “{weak}”. Try once more at a steady pace."}
    target, actual = comparable(text, lang), comparable(heard, lang)
    result = {"heard": heard, "match": target == actual}
    if not result["match"]:
        if lang == "ja" and all("ぁ" <= c <= "ゖ" for c in target):
            if not all("ぁ" <= c <= "ゖ" for c in actual):
                return {"heard": heard, "tip": "The transcript used a different writing system. Try saying each sound separately."}
            index = next((i for i, pair in enumerate(zip(target, actual)) if pair[0] != pair[1]),
                         min(len(target), len(actual)))
            result["tip"] = (f"Listen again to sound {index + 1}, “{target[index]}”."
                             if index < len(target) else "Try stopping after the last sound.")
            return result
        words = text.split() if len(text.split()) > 1 else list(normalize(text))
        other = heard.split() if len(text.split()) > 1 else list(normalize(heard))
        diff = difflib.SequenceMatcher(None, list(map(normalize, words)), list(map(normalize, other)))
        focus = next((" ".join(words[i:j]) for op, i, j, _, _ in diff.get_opcodes()
                      if op != "equal" and i < j), "")
        result["tip"] = ("Replay slowly and focus on “" + focus + "”." if focus else
                         "Listen for extra words and try again.") + " Recognition can miss valid variants."
    return result


# One single-threaded sidecar. Retain at most ~12 MiB of synthetic examples,
# never recordings or transcripts. Clear on restart. No disk cache.
examples = {}


def synthesize(text, lang, slow):
    key = (text, lang, slow)
    if key in examples:
        return examples[key]
    np.random.seed(42)
    wave, _ = voice.synthesize(text, voice_style=style, lang=lang, total_steps=8,
                               speed=.8 if slow else 1.)
    wave = wave.reshape(-1)
    if len(text) <= 64 and wave.nbytes <= 1024 * 1024:
        if len(examples) >= 12:
            del examples[next(iter(examples))]
        examples[key] = wave.copy()
    return wave


def practice(req):
    text, lang = req["text"].strip(), req["lang"]
    encoded = req.get("audio")
    if lang not in (LANGS + DEVICE if encoded is not None else LANGS) or not normalize(text) or len(text) > (160 if encoded is not None else 500):
        raise ValueError()
    if encoded is not None:
        raw = base64.b64decode(encoded, validate=True)
        if len(raw) > RATE * 2 * 15:
            raise ValueError()
        samples = np.frombuffer(raw, dtype="<i2").astype(np.float32) / 32768
        result = recognize(samples, lang, text, bool(req.get("free")))
        if req.get("free"):
            return {"heard": result.get("heard", ""), "tip": result.get("tip", "")}
        if not result.get("match"):
            return result
        if lang in DEVICE:
            return {**result, "tip": "Transcript match only. Listen to a native example for pronunciation."}
        if lang == "ja" and len(comparable(text, lang)) <= 5 and all("ぁ" <= c <= "ゖ" for c in comparable(text, lang)):
            return {**result, "tip": "Try saying it again without looking."}
    wave = synthesize(text, lang, bool(req.get("slow")) and encoded is None)
    if encoded is not None:
        reference = np.interp(np.arange(0, len(wave), voice.sample_rate / RATE),
                              np.arange(len(wave)), wave).astype(np.float32)
        result.update(coaching(profile(reference), profile(samples)))
        return result
    buf = io.BytesIO()
    sf.write(buf, wave, voice.sample_rate, format="WAV", subtype="PCM_16")
    return {"wav": base64.b64encode(buf.getvalue()).decode("ascii")}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        try:
            self.connection.settimeout(8)
            size = int(self.headers.get("Content-Length", "0"))
            if self.path != "/practice" or not 1 <= size <= 680000 or self.headers.get_content_type() != "application/json":
                raise ValueError()
            reply = json.dumps(practice(json.loads(self.rfile.read(size)))).encode()
        except (ValueError, KeyError, TypeError, AttributeError):
            return self.send_error(400)
        except Exception as error:
            print(type(error).__name__, flush=True)
            return self.send_error(503)
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)


if __name__ == "__main__":
    voice = TTS(model_dir="tts", auto_download=False, intra_op_num_threads=3, inter_op_num_threads=1)
    style = voice.get_voice_style("F1")
    recognizer = WhisperModel("stt", device="cpu", compute_type="int8", cpu_threads=8, local_files_only=True)
    HTTPServer(("127.0.0.1", 18879), Handler).serve_forever()

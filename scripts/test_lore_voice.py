"""Fast voice regressions with synthetic samples and stub models."""
import unittest
from types import SimpleNamespace
from unittest.mock import Mock, patch
import sys
import numpy as np

with patch.dict(sys.modules, {"faster_whisper": Mock(), "supertonic": Mock()}):
    import lore_voice as lv


class VoiceTests(unittest.TestCase):
    def setUp(self):
        lv.examples.clear()
        self.samples = .1 * np.sin(np.arange(16000) * .1)
        self.model = Mock()
        handle = patch.object(lv, "recognizer", self.model, create=True)
        handle.start()
        self.addCleanup(handle.stop)

    def transcript(self, heard, confidence=.9):
        word = SimpleNamespace(word=heard, probability=confidence)
        segment = SimpleNamespace(text=heard, avg_logprob=-.2, no_speech_prob=.05, words=[word])
        self.model.transcribe.return_value = ([segment], None)

    def test_silence_and_spikes(self):
        signal = np.zeros(16000)
        for t in (0, 1):
            signal[0] = t
            self.assertNotIn("match", lv.recognize(signal, "ja", "あ"))
        self.model.transcribe.assert_not_called()

    def test_short_sounds_are_scored_not_transcribed(self):
        def fits(heard, score):
            return lambda _, candidates: {c: score if c == heard else -12. for c in candidates}
        with patch.object(lv, "fit_scores", fits("う", -1.)):
            self.assertTrue(lv.recognize(self.samples, "ja", "う")["match"])
            wrong = lv.recognize(self.samples, "ja", "お")
            self.assertEqual((wrong["heard"], wrong["match"]), ("う", False))
        with patch.object(lv, "fit_scores", fits("う", -9.)):
            self.assertNotIn("heard", lv.recognize(self.samples, "ja", "お"))
        self.model.transcribe.assert_not_called()

    def test_impossibly_long_transcript_is_rejected(self):
        self.transcript("ご視聴ありがとうございました" * 3)
        self.assertNotIn("heard", lv.recognize(self.samples, "ja", "おはようございます"))

    def test_kana(self):
        for heard, target in [("シリトリ", "しりとり"), ("ｶｷｸｹｺ", "かきくけこ")]:
            self.transcript(heard)
            self.assertTrue(lv.recognize(self.samples, "ja", target)["match"])
        self.assertNotIn("initial_prompt", self.model.transcribe.call_args.kwargs)

    def test_no_unreliable_pass(self):
        self.transcript("カキクケ", .12)
        self.assertNotIn("match", lv.recognize(self.samples, "ja", "かきくけ"))

    def test_specific_hint(self):
        self.transcript("かきこけこ")
        result = lv.recognize(self.samples, "ja", "かきくけこ")
        self.assertFalse(result["match"])
        self.assertIn("3", result["tip"])
        self.assertIn("く", result["tip"])

    def test_synthetic_cache(self):
        with patch.object(lv, "voice", create=True) as voice, patch.object(lv, "style", create=True):
            voice.synthesize.return_value = (self.samples, None)
            for slow in (False, False, True):
                lv.synthesize("Bonjour", "fr", slow)
            self.assertEqual(voice.synthesize.call_count, 2)
            for number in range(24):
                lv.synthesize(str(number), "fr", False)
            self.assertEqual(len(lv.examples), 12)


if __name__ == "__main__":
    unittest.main()

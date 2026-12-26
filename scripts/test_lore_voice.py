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

    def test_short_sounds_compare_voiced_kana(self):
        for target, heard in [("カ", "が"), ("はな", "ばな"), ("ば", "ぱ"), ("と", "ど")]:
            with self.subTest(target=target, heard=heard):
                def fits(_, candidates):
                    return {c: -1. if c == heard else -20. for c in candidates}
                with patch.object(lv, "fit_scores", fits):
                    result = lv.recognize(self.samples, "ja", target)
                    self.assertEqual(result.get("heard"), heard)
                    self.assertFalse(result["match"])

    def test_uncertain_sounds_request_retry_without_claiming_a_match(self):
        for scores in [
                {"う": -6., "お": -9.},  # Even the best score is below the reliable audio threshold.
                {"う": -2., "お": -2.},
                {"う": -1., "お": float("nan")},
                {"う": -1.},
                {}]:
            with self.subTest(scores=scores), patch.object(lv, "fit_scores", return_value=scores):
                result = lv.recognize(self.samples, "ja", "う")
                self.assertNotIn("match", result)
                self.assertNotIn("heard", result)
                self.assertTrue(result["tip"])

    def test_weak_single_sound_rechecks_only_likely_alternatives(self):
        first = {"か": -3.8, "お": -4.3, "け": -5.2, "い": -9.}
        second = {"かか": -6.9, "おお": -8., "けけ": -5.4}
        for target in first:
            with self.subTest(target=target), patch.object(lv, "fit_scores", side_effect=[first, second]) as fit:
                result = lv.recognize(self.samples, "ja", target)
                self.assertEqual(fit.call_args.args[1], ["かか", "おお", "けけ"])
                self.assertEqual(result["heard"], "け")
                self.assertEqual(result["match"], target == "け")
        for uncertain in [{}, dict(second, かか=-5.5), dict(second, おお=float("nan"))]:
            with patch.object(lv, "fit_scores", side_effect=[first, uncertain]):
                self.assertNotIn("match", lv.recognize(self.samples, "ja", "け"))

    def test_free_dictation_never_uses_target_scores(self):
        self.transcript("カ")
        with patch.object(lv, "fit_scores") as scores:
            result = lv.recognize(self.samples, "ja", "き", free=True)
            self.assertEqual(result["heard"], "カ")
            scores.assert_not_called()

    def test_partial_alignment_cannot_become_the_best_score(self):
        audio, tokenizer = Mock(), Mock()
        tokenizer.Tokenizer.return_value.encode.return_value = [1, 2]
        self.model.feature_extractor.return_value = np.zeros((80, 30))
        with patch.dict(sys.modules, {"faster_whisper.audio": audio, "faster_whisper.tokenizer": tokenizer}):
            for probs in ([], [.9]):
                self.model.model.align.return_value = [SimpleNamespace(text_token_probs=probs)]
                self.assertEqual(lv.fit_scores(self.samples, ["かな"]), {})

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

# Desktop testing with a self-hosted Lore server

On Linux with Rust, the wasm32 target, Trunk and Bubblewrap installed, build the client and serve both halves from the same origin.

~~~sh
(cd lore-web && trunk build --release)
umask 077
export LORE_KEY_FILE=$(mktemp)
openssl rand -hex 32 > "$LORE_KEY_FILE"
export LORE_DATABASE_URL="sqlite://local.db?mode=rwc"
cargo run --release -p lore-api -- 127.0.0.1:8880
~~~

Open http://127.0.0.1:8880 on the host. For a remote server use a private HTTPS reverse proxy that routes both the web assets and the API. Keep provider settings, the terminal and lab review behind access controls. This is a trusted single-user deployment. Provider configuration and lab workspaces are shared by clients of the same server.

## Connect a model

Open /settings/ai and choose Local. Enter the OpenAI-compatible base URL as seen by the Lore server, the chat path and the exact model identifier. For example, a local Strata service might expose http://127.0.0.1:18881/v1 with /v1/chat/completions. Use the actual model ID returned by /v1/models. Save and test. An engine that requires authentication also needs its own bearer token. When changing a saved authenticated endpoint provide the new token explicitly.

An agent such as Hermes must expose a compatible chat API and support system messages and structured output. Point the same form at its endpoint. Connecting directly to Strata uses the model without the agent’s tools or memory.

See [Subscription accounts](teaching-team.md) for official sign-in options.

## Diagrams and illustrations

Pip and teaching cards share the same validated SVG format. Code flow, timelines and processes use concept_flow. Data plots use function_graph. Force vectors and labeled bar comparisons are also available. Model output controls whether each visual appears.

An optional ComfyUI service can provide illustrations on request. On the Lore host, export a trusted ComfyUI API workflow with a CLIPTextEncode positive prompt whose entire text is LORE_SUBJECT and a SaveImage PNG output. Set LORE_COMFY_WORKFLOW to that JSON file for lore-api. The button appears on diagram cards only when the workflow validates and a local listener exists on port 8188. The adapter uses /prompt, /history and /view. Lore never downloads a model. Keep ComfyUI on loopback.

For a concrete example use [the SD-Turbo workflow](../scripts/lore-comfy-workflow.json) with the matching sd_turbo.safetensors checkpoint in ComfyUI's models/checkpoints directory. Check the model license before use. To keep the GPU available for local chat, start ComfyUI with `--cpu --listen 127.0.0.1 --port 8188 --disable-all-custom-nodes` and set `LORE_COMFY_CPU=1` on lore-api only for a CPU renderer. This flag allows one illustration alongside inference. Otherwise the two share a lock. Lore times out after 180 seconds and does not cancel already submitted jobs. SaveImage retains results in the ComfyUI output directory. Review storage periodically.

Use the trace slider to read coordinates and step through a process with the navigation buttons. Generated images are optional illustrations. The SVG controls and plotted values work independently of ComfyUI.

## Video playback

With the Piped setting empty, Play NewPipe starts the local [NewPipe Extractor](https://github.com/TeamNewPipe/NewPipeExtractor) service through Lore's API. The browser uses [dash.js](https://github.com/Dash-Industry-Forum/dash.js) 5.3.0 to play separate MP4 video and audio tracks together. The BSD-licensed modern UMD build and notices are in lore-web/public/vendor. The YouTube button is independent and follows the current playback time. Position is stored in this browser. A configured Piped instance still takes precedence.

Run the separate GPL-3.0-or-later adapter under an unprivileged user with Java 21 and Python 3. From scripts/newpipe, run the following commands. The installer fetches NewPipeExtractor v0.27.2 and dependencies from JitPack and Maven Central and stops if a file does not match its recorded checksum. Keep the lib directory out of version control.

~~~sh
python3 install.py
javac -cp 'lib/*' LorePlayer.java
java -Xmx384m -cp '.:lib/*' LorePlayer
~~~

YouTube's terms restrict watching outside its own player and automated access. Running this adapter is your decision and your responsibility. Leave it off and use the YouTube button to stay within them.

Keep this service on 127.0.0.1:18880 alongside lore-api. The adapter streams requested byte ranges from public videos. It keeps short-lived playback URLs in memory and does not store videos. It needs a compatible AVC and AAC track pair. Restricted, live or unavailable videos may fail. Open the separate YouTube link in that case. Use the private reverse proxy for Lore and keep range requests intact.

## Manage courses

Use the course switcher to add a course or open Manage courses. Rename the course and its units after generation finishes. These edits keep IDs, content and progress intact. Adding the same subject again creates an independent course. Deletion requires a confirmation and removes the server copy and its jobs. Independent exports, backups and offline browser data may remain. Keep this single-user server private.

## Voice and language practice

In a language lesson, read the example in context and listen at normal or slow speed. Record a repetition for phrase matching. Open **Read, write & talk with Pip** to explain what the line means or respond in character. Speak a reply or write it, review the text, then ask Pip for feedback. The conversation uses recent turns while the practice panel stays mounted. The same tools are available with an editable phrase in /labs. Choose the spoken language manually when a prompt mixes scripts or automatic selection is wrong.

The design draws on [Pingo's conversation practice](https://pingo.ai/), [the CEFR action-oriented approach](https://rm.coe.int/cefr-webinar-series-2021-6-background-reading/1680a40268) and [ACTFL guidance on authentic texts](https://www.actfl.org/educator-resources/guiding-principles-for-language-learning/use-authentic-texts). A model-written dialogue is a practice example. Check important language and cultural claims with a fluent speaker.

### Optional private speech service

The tested CPU setup uses Python 3.13 in a separate environment with supertonic==1.3.1, faster-whisper==1.2.1, soundfile==0.14.0, numpy==2.5.5, onnxruntime==1.32.0 and ctranslate2==4.9.4. Use a private working directory outside the web root.

1. Place the onnx directory and voice_styles/F1.json from [Supertonic 3](https://huggingface.co/Supertone/supertonic-3/tree/3cadd1ee6394adea1bd021217a0e650ede09a323) under tts/. Keep its [OpenRAIL-M license and use restrictions](https://huggingface.co/Supertone/supertonic-3/blob/main/LICENSE), including disclosure of generated audio. Review the terms before offering access to others.
2. Place the model.bin and JSON files from [Whisper large-v3-turbo for CTranslate2](https://huggingface.co/dropbox-dash/faster-whisper-large-v3-turbo/tree/0a363e9161cbc7ed1431c9597a8ceaf0c4f78fcf) in stt/. No weights are in the repository.
3. Run scripts/lore_voice.py from that directory with HF_HUB_OFFLINE=1 and the virtual environment's Python. It listens only on 127.0.0.1:18879. Set LORE_VOICE=1 on lore-api and restart the API. Use HTTPS or localhost for microphone access. Run scripts/check_lore_voice.py against the loopback API on port 8880 to check synthesis and silence handling.
4. The 31 built-in voices cover the languages in the check script. Another 23 use a matching offline browser voice when installed. Those choices still use server transcription but lack pitch comparisons. No automatic translation or cloud speech fallback is enabled.

Recording is explicit. Stop & check or the 15 second cutoff sends mono PCM to the Lore host. Discard before submission sends nothing. The speech service processes recordings in memory. Asking Pip for a review sends text to the configured model, which may be external. Do not log request bodies. The transcript check ignores case and punctuation. Speech recognition can miss valid variants. Pitch feedback compares five relative pitch samples and duration with one synthetic reading. It cannot certify accent, speech quality or individual phoneme accuracy.

## Acceptance checks

Install the dependencies and Chromium in tests/visual. Run the normal browser suite with the static application and an isolated browser. The fixture suite simulates provider responses. To exercise a real local Qwen deployment, explicitly run the following command.

~~~sh
LORE_KEY_FILE=~/.config/lore/access.key node tests/visual/live-web.cjs http://127.0.0.1:8880
~~~

The live check asks three questions, verifies the Rust diagram, runs a shell command in the sandbox and submits two Rust programs for model review. It creates a temporary browser context and uses the configured local engine. The Run button shows execution output. Check with Pip also evaluates the assignment. Generated examples with expected_stdout must match after trimming whitespace. Programs without an output target receive a compiler or syntax check and a model review. A single output example cannot establish general correctness.

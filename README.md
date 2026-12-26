# Lore

A self-hosted learning app for one learner. Build a course with your own AI provider, study in a browser or on Android and keep progress on your server. Lessons combine worked examples, practice, diagrams, spoken activities and optional coding labs.

## Screenshots

Demo data shown.

<p><img src="docs/screenshots/path.png" alt="Lesson path" width="200"> <img src="docs/screenshots/lesson.png" alt="A lesson" width="200"> <img src="docs/screenshots/study.png" alt="Study tools" width="200"> <img src="docs/screenshots/pip.png" alt="Ask Pip, the tutor" width="200"></p>
<p><img src="docs/screenshots/me.png" alt="Progress and daily goals" width="200"> <img src="docs/screenshots/widgets.png" alt="Android home screen widgets" width="270"></p>
<p><img src="docs/screenshots/desktop.png" alt="Lore in a desktop browser" width="820"></p>

## Start here

Open **Releases → lore-v43** and download `lore-server-linux-x86_64.tar.gz` and `SHA256SUMS` to your server. The package supports Linux x86-64 with glibc 2.39 or newer, such as Debian 13 or Ubuntu 24.04. Use a dedicated non-root account. Install Bash, Python 3, OpenSSL, curl, ca-certificates, tar and a working user systemd session.

```sh
sha256sum --ignore-missing -c SHA256SUMS
tar xzf lore-server-linux-x86_64.tar.gz
cd lore-server
./install.sh --local
```

Open [Lore on this computer](http://127.0.0.1:8880). The installer generates an access key on first use and prints its file location. View it in a private terminal with `cat ~/.config/lore/access.key`. Keep it out of screenshots, URLs and logs. Anyone with this key has the same access to the profile, provider accounts and usage limits as you.

For a short local trial without systemd, use `./install.sh --foreground`. Use `LORE_PORT=8890 ./install.sh --local` to change the loopback port. Repeat the same installation command with a newer bundle to update. Existing data and the key are retained. The installer leaves earlier release folders available for rollback.

## Connect a phone or another computer

Choose one HTTPS setup. You can run it instead of the local setup above.

* **Private network** — Install [Tailscale](https://tailscale.com/download) on both devices, sign in and enable HTTPS for the tailnet. On a dedicated host with no other service using Serve on port 443, run `./install.sh --tailscale`. This calls [Tailscale Serve](https://tailscale.com/kb/1312/serve) in the background. Your server account needs permission to configure Serve. Restrict access to your devices.
* **Existing HTTPS proxy** — Run `./install.sh --https https://learn.example.org`, substituting your own HTTPS origin without a trailing slash. Reverse-proxy the entire site to `http://127.0.0.1:8880`. Use a valid TLS certificate, preserve Origin and Authorization headers and disable request body and authorization logging. Keep the proxy private. The installer does not change DNS, firewall or proxy configuration.

Download **lore-v43-android-arm64.apk** from Releases on an ARM64 Android device. Install it, open Lore and enter the printed HTTPS address and the same server access key. In a desktop browser, open that HTTPS address and enter the key. If the machine must run without an interactive login, ask its administrator to enable systemd lingering for the dedicated account.

**Upgrading from v42 or earlier?** Sync pending work and back up your data first. Use the same install mode, port and origin as before with the new server bundle. Install the APK over the previous public version. The APK alone does not update the server or web app. If you run the optional voice service, update its copy of `scripts/lore_voice.py` and restart that service separately.

The new Android package installs separately from older development versions. Sync your old device before moving. Confirm your courses appear on the new installation before removing any older app. Local-only data cannot migrate automatically.

## Android home screen widgets

The Android app has eight widgets: Continue learning, Daily goal, Streak, Flashcards, Courses, Question of the day, Learning heatmap and Quick learn.

* **Add one:** open **Me → Home screen widgets** and press **Add**, or hold your home screen, choose **Widgets** and find Lore.
* **Change course:** tap the course name on the widget and pick another. Each widget keeps its own course.
* **Customise:** hold the widget and tap the pencil. Set the course, pinned courses, look (colourful, light or dark), colour and background strength.
* **Resize:** hold the widget and drag its handles. Larger sizes show more.

Widgets work offline from what the app last saved. A flashcard rating made on a widget is scheduled the next time you open Lore. Widgets show course names, questions and cards to anyone who can see your home screen. Open Lore to apply pending ratings before disconnecting. Disconnecting clears the widget content and any unapplied ratings.

## Add a teacher

Open **Me → AI Providers**. Choose a local OpenAI-compatible endpoint reachable from the server, or configure a provider account. A model is required for generating courses. The installer does not download a model or activate paid services. For a local engine, set a context length of at least 16,384 tokens, and 32,768 if it fits. Some engines default to 4,096 and silently drop the teaching rules. **Test connection** warns you when it can tell. See [Choosing a model](docs/teaching-methods.md#choosing-a-model).

For ChatGPT or Antigravity, install the official Codex or Antigravity command under the service account. New installations allow account linking from the app. On an older one run `touch ~/.local/share/lore/accounts/enabled`. Delete that file to turn linking off. Open **Subscription accounts**, sign in, select your lead or reviewers and save the team. Anthropic does not allow other apps to sign in with a Claude plan. Max, Ultra and Team plans include [monthly API credits](https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers) that work with a Claude API key. See [Teaching team](docs/teaching-team.md).

## Study with Pip

* **Inside a lesson**, tap the Pip avatar. Choose **Clarify** to restate the task, **Explain** for a different example, or **Hint** for the next step. For written exercises, **Check my working → Use my draft for review** copies your draft into the message for you to edit. Close Pip to return to the same answer. Graded questions keep their answer restrictions.
* **In Study**, type a topic in the existing practice box, or choose **Practise with Pip using a topic or your notes**. You can learn a topic, check your working, or prepare for an exam. Inspect the proposed steps before starting. Practise one question at a time, rate your confidence and review first attempts under **Practice history**. These checks do not change lesson grades. AI feedback can be wrong.
* Expand **Use my own study material** to paste or preview notes, source code, DOCX or PPTX. Use your device's file picker to select files from a connected drive. Review the selected excerpt before sending. Pip receives at most 10,000 characters per excerpt. Choose a smaller extract for models with short context windows.
* For searchable PDFs up to 8 MiB, the Linux host needs `bubblewrap`, working unprivileged user namespaces, `prlimit` from `util-linux`, and `poppler-utils`. PDF import is unavailable if the sandbox cannot start. For scans, extract the text first or paste your notes.
* **In Pip**, reopen chats for this course or start a new one. Stop a pending reply without losing newer typing. The prompt library lets you personalise a question, preview it and add it to your draft. Dictation uses the optional local speech service. Check the transcript before sending.

## Optional features

* For code labs, install Bubblewrap and the compilers or runtimes you need. Use a system supporting unprivileged user namespaces. Keep sandbox restrictions in place.
* [Media and voice setup](docs/web-testing.md) covers the optional local NewPipe, voice and ComfyUI services. They have separate dependencies and model licenses. Keep them on loopback. The server bundle includes the helper scripts.
* [Teaching methods](docs/teaching-methods.md) and [lesson design](docs/teaching-playbook.md) describe the shared curriculum.

## Operations and privacy

* Check the service with `systemctl --user status lore.service` or `journalctl --user -u lore.service`. Stop it with `systemctl --user disable --now lore.service`. Remove any proxy or Serve mapping separately.
* Back up `~/.local/share/lore/data` while the service is stopped. Protect `~/.config/lore` and `~/.local/share/lore/accounts` as secrets. Never commit them. Do not mount the home directory or data directory as a web root.
* A device stays signed in, so you enter the key once on each. It is forgotten after 90 days without use. Sign a device out in **AI Providers**. A new key signs every device out. Rotate a lost key with `(umask 077; openssl rand -hex 32 > ~/.config/lore/access.key.new && mv ~/.config/lore/access.key.new ~/.config/lore/access.key)`, then restart the service.
* [What Lore stores and what it sends](PRIVACY.md) lists every outside service. Local course copies remain available on the device. Clear site or application data before giving a device to someone else or connecting it to a different server. Android cloud backup is disabled. Your selected providers may receive prompts, lesson context or submitted answers.
* The API listens only on loopback. The optional Unix socket is owner-only. Static files and health are public to anyone reaching the host. This is a private, single-learner service. It has no tenant isolation.

## Build and test

Use Rust stable with the wasm32-unknown-unknown target and Trunk 0.22.2. Build the client with `(cd lore-web && trunk build --release)` and the API with `cargo build --locked --release -p lore-api`. Run `cargo test --workspace` and `python3 scripts/test-subscriptions.py`. See [developer setup](docs/web-testing.md) for running the pair. Android uses Tauri 2, Java 21, the Android SDK and NDK. Build with `cargo tauri android build --apk --target aarch64` and sign with your own private signing key.

Run `bash scripts/test-installer.sh` on Linux for installer rollback checks and `python3 scripts/test_lore_voice.py` in a Python environment with NumPy for voice checks. After changing dependencies, run `python3 scripts/third_party_licenses.py` so the shipped notices stay complete.

## Accuracy

An AI model writes most lessons, questions and feedback, and it can be wrong. Lore checks structure, runs code where it can and matches some claims to sources. It cannot confirm that a lesson is correct. Check anything that matters, above all in health, law, money and safety, with a qualified person or an authoritative source.

## License

Lore is distributed under [GPL-3.0-or-later](LICENSE). Bundled fonts, icons, libraries and crates keep their own licenses, collected in [THIRD_PARTY_LICENSES.txt](lore-web/public/licenses/THIRD_PARTY_LICENSES.txt) and in the app under **Me → Open-source licenses**. Lore is not affiliated with the products and services it names.

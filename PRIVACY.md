# Privacy

Lore runs on your own server. The project has no accounts, analytics, advertising or central service, and its authors receive nothing from your copy.

## What is stored, and where

| Data | Where |
| --- | --- |
| Courses, progress, flashcards and settings | `~/.local/share/lore/data` on your server |
| A copy for offline use | Browser or app storage on each device |
| Provider keys, storage passwords and the server key | `~/.config/lore`, readable only by the server account |
| Subscription sign-ins | `~/.local/share/lore/accounts`, managed by the vendor's own command |
| Terminal practice files | `~/.local/share/lore/terminal` |

Android home screen widgets keep a copy of course names, progress, review cards and questions in the app's private storage and show them on your home screen. They send nothing anywhere. Disconnecting clears this widget copy, course selections and any unapplied ratings. Display preferences remain. Other offline course data remains in the app or browser. Clear site or app data before handing a device to someone else.

Disconnecting forgets the session locally even if the server is unreachable. If Lore cannot confirm sign-out, the old session may still be valid on the server. Rotate the server key to sign all devices out if needed.

Voice recordings are checked in memory by the optional local speech service and are not saved.

Pip chat history and recovered drafts stay in the app or browser on that device. A follow-up can include recent turns and excerpts from earlier messages. Stopping a reply cancels the device request. Your provider may continue processing it. Prompt library usage counts stay on the device. Template links omit your answers and include the site address when copied in a browser.

Study reads plain text, code, DOCX and PPTX locally. Selecting a PDF sends the file to your Lore server for sandboxed extraction in memory. Starting practice sends the selected text and topic to your teacher. Later requests can include that text, submitted working, recent feedback and confidence. The session remains in memory unless you opt to save a copy on this device. Practice history syncs the latest 200 first-attempt records across courses, including the topic or pasted question, correctness, confidence and time. File contents and written answers are excluded from that history.

## What leaves your server

| Service | What it receives | When |
| --- | --- | --- |
| Your chosen AI provider | Topic, goals, lesson text, chat messages and submitted answers | Building courses, asking Pip, reviewing work. Nothing leaves with a local model |
| Your SearXNG server, and the search engines it uses | Topic and lesson titles | Building courses and finding materials |
| Wikipedia | Topic | Building courses |
| Apple Books search (UK) | Topic | Finding books |
| YouTube | Video IDs and your server's address | Reading chapter lists, and playback through NewPipe |
| A Piped server, if you set one | Video IDs and your device's address | Watching clips |

Your provider's own terms decide how long it keeps what you send and whether it trains on it. Check them before you share personal or confidential material.

## Removing your data

Delete a course under **Manage courses**. To remove everything, uninstall the service, delete the folders above and clear the site or app data on each device.

## Running Lore for other people

Lore is built for one learner and has no separation between users. If you host it for someone else you become responsible for their data. In the UK that usually means duties under UK GDPR, with extra care for children. Take advice before you do.

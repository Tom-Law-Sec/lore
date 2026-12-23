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

Android home screen widgets keep a copy of course names, progress, review cards and questions in the app's private storage and show them on your home screen. They send nothing anywhere.

Voice recordings are checked in memory by the optional local speech service and are not saved.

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

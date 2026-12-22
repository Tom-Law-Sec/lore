# Teaching team and Library

One private Lore server holds one learner profile. Keep the web app and API on your private network. Anyone with access to this instance can change its settings and use its configured providers.

## Choose a lead and reviewers

Open **Me → AI Providers → Teaching team**. The default lead follows the active individual provider. Selecting a subscription lead overrides the active provider for generation, Pip and grading. To switch back, choose **Active individual provider** and save.

The **Subscription accounts** section checks the official command line apps under the Lore service account. Install them in the service user's ~/.local/bin, ~/.npm-global/bin, /usr/local/bin or /usr/bin. Sign in from this panel before testing. The **Test** buttons send a short request. No subscription cookie, OAuth token or CLI password belongs in the API key field.

- [Codex authentication](https://developers.openai.com/codex/auth) supports eligible ChatGPT plans. Run `codex login --device-auth` on a headless server. Lore uses ephemeral read-only sessions with the shell tool and web search disabled.
- [Antigravity CLI](https://antigravity.google/docs/cli/headless/) uses `agy login`. Lore sends a text prompt in plan mode with command, file, URL and MCP operations denied. Check [AI credit overages](https://antigravity.google/docs/plans/) in the provider settings.
- [Claude account rules](https://code.claude.com/docs/en/legal-and-compliance) distinguish subscriptions from application API usage. For a subscription, copy the brief into Claude and paste advice back into the matching subject field. Saving a blank brief removes it. Automated Claude requests require a separately configured API key. Max, Ultra and Team plans include [monthly API credits](https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers) for one.

Pick up to three reviewers. A good starting point is a local lead and one reviewer for course plans. Each enabled task sends relevant text to each selected reviewer in parallel. Reviewers receive course topics, lesson objectives and excerpts, or, for the corresponding practice types, the current question, submitted code and test results, or the language exercise and learner's reply. Reviewers do not receive voice recordings. The lead evaluates the suggestions before answering. No reviewer is called for active quiz hints. Prepared lessons such as the introductory Rust unit do not call a lesson writer.

Reviewers can add up to 40 seconds per request. A failed reviewer is skipped. If the lead fails, Lore reports the failure. No paid fallback is selected automatically. Open the team settings again to see the last review report. Configured API calls can incur charges, and CLI calls consume the connected account's allowance.

## Discover materials

**Library → Find more materials** searches for the course topic and merges new links without regenerating lessons. New course creation includes this search. The configured SearXNG instance handles format-specific searches. Apple Books UK receives the topic to look up ebooks and price availability. Search listings are optional study resources and do not count as evidence for generated claims. Check current prices, region and device compatibility at the publisher. A source may label a free trial as free. Lore displays **Check access** for ambiguous listings.

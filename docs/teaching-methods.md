# How Lore plans a lesson

## What every provider receives

Lore embeds [the teaching skill](../skills/teach-a-lesson/SKILL.md) at build time. The shared provider adapter supplies it once per instructional request, including refinement, planning, revision, explanation, grading and short local-model retries. Connection checks are excluded. No provider has to discover the file on disk. Rebuild the API when changing the skill.

The lesson writer receives a short excerpt from the last available lesson. This is context for a recap, never evidence that a learner has mastered it. Generated lessons must include at least three teaching cards and an example. The additional beginner checks compare vocabulary and answers with the cards. These checks cannot guarantee that an explanation is clear or that a model has followed every instruction.

Replies to one learner use [a second skill](../skills/tutor-a-learner/SKILL.md) in its place. It covers hints, corrections and feedback, and it is less than half as long, which leaves a small local model more room for the conversation.

Every lesson also passes fixed checks after the model replies. A question is sent back when its options repeat, when it uses “all of the above”, when the right answer is far longer than the others, or when the question shows its own answer. Lore then moves the right answer out of the slot the model chose, because models favour the first one.

## Choosing a model

Any provider can teach. What matters is that the model follows long instructions and returns complete JSON.

- **Hosted.** The defaults are current as of December 2026. Vendors retire models, so choose another in **AI Providers** if a lesson fails with a 404. Lore moves its own retired defaults forward for you.
- **Local.** Use an instruction-tuned model of about 8B parameters or more, and the largest that fits in memory with a 16,384 token context. 32,768 is better. A lesson request holds the teaching rules, the sources and the previous lesson. For Ollama set `OLLAMA_CONTEXT_LENGTH=32768` on the server. For llama.cpp start `llama-server -c 32768`. Lore asks the engine to constrain its output to JSON when it supports that.
- **Both.** Let a local model write the lessons and add a hosted reviewer under [Teaching team](teaching-team.md), or the reverse.

## Checking the Rust lessons

The [Rust lesson data](../lore-api/lessons) contains worked examples, output, variations, video chapter offsets and reference solutions. The lessons API omits reference solutions. With a local Lore API running, use `python3 scripts/check_rust_course.py` to compile the examples and solutions through the same sandbox the learner uses. This checks output only. The practical review also asks the selected model to evaluate the submitted approach.

The first unit is shared by new introductory Rust courses. Later units of newly generated courses follow the learner's own outline. The existing twelve-unit course has a full reviewed sequence. The last unit introduces a concrete expense calculation after the learner has practised the required types, borrowing and error handling.

Lore asks the same planning questions before generating a syllabus, writing a unit, or revising one. The API loads the [teaching playbook](teaching-playbook.md) for all providers and searches the configured SearXNG server for the topic and for instruction in that subject. The lookup accepts excerpts from selected educational domains. If search is unavailable or irrelevant, the playbook remains available offline. Syllabus and lesson generation still require a configured model.

## Why these methods

The [IES practice guide on instruction and study](https://ies.ed.gov/ncee/wwc/Docs/PracticeGuide/20072004.pdf) covers worked examples, active recall and spacing. The [Education Endowment Foundation](https://educationendowmentfoundation.org.uk/education-evidence/guidance-reports/supporting-high-quality-teaching-for-pupils-with-SEND/) describes modeling, guided practice and gradual removal of support. Lore applies these principles by limiting the number of new elements, changing one detail at a time and revisiting concepts in subsequent lessons. Two new items is a product choice for beginners, not a universal learning threshold.

| Task | First attempt | Later attempt | Basis |
| --- | --- | --- | --- |
| Spoken language | Listen, notice the symbol and reproduce one sound | Respond to a familiar situation with less support | [ACTFL proficiency guidelines](https://www.actfl.org/uploads/files/general/Resources-Publications/ACTFL_Proficiency_Guidelines_2024.pdf), [CEFR action-oriented approach](https://rm.coe.int/cefr-webinar-series-2021-6-background-reading/1680a40268) |
| Programming | Predict the result of a small working example and run it | Change one line, trace the effect, then build | [Raspberry Pi Foundation computing pedagogy](https://www.raspberrypi.org/teach/pedagogy) |
| Mathematics | Label a concrete diagram, then connect numbers to it | Use a representation to solve a new case | [IES mathematical problem solving](https://ies.ed.gov/ncee/wwc/Docs/practiceguide/mps_pg_052212.pdf) |
| History | Describe details of an account and who produced it | Compare the evidence with a second account | [Library of Congress oral history guide](https://memory.loc.gov/static/programs/teachers/getting-started-with-primary-sources/documents/Analyzing_Oral_Histories.pdf) |

Educational guidelines inform the design. These examples do not establish that one method is best for every learner. The learner's own practice and assessment results matter. Model instructions can guide the progression but cannot guarantee the quality of every lesson.

## Citations and limits

A generated teaching point can display two source links when its claim occurs in the explanation and two distinct snippets from different publisher domains contain matching text. Lore checks the quoted text against the retrieved excerpts and uses their URLs. A missing match is disclosed. This is a conservative text comparison. It cannot establish independent authorship, resolve every disagreement or establish that a whole lesson is accurate. The curated kana lessons have manually selected chart references. Other lesson material and videos are not certified by the comparison.

## Beginner Japanese audio credits

The first two units use ten sounds, following [the Japan Society and Japan Foundation chart](https://www.japansociety.org.uk/rsn/lessons/resources/RSN-Resources-Hiragana.pdf) and [Tofugu’s guide](https://www.tofugu.com/japanese/learn-hiragana/). New users begin with single sounds, then pairs, then a short row review. This sequence is for reading and writing practice. It does not supply meanings for sound drills.

Wikimedia Commons recordings are public domain according to each file page. Lore trimmed a single utterance, adjusted level and converted to mono WAV. Hakatanoshio117117 recorded the following sounds.

- [Ja-A.oga](https://commons.wikimedia.org/wiki/File:Ja-A.oga)
- [Japanese_I.ogg](https://commons.wikimedia.org/wiki/File:Japanese_I.ogg)
- [Japanese_U.ogg](https://commons.wikimedia.org/wiki/File:Japanese_U.ogg)
- [Ja-E.oga](https://commons.wikimedia.org/wiki/File:Ja-E.oga)
- [Ja-Ka.oga](https://commons.wikimedia.org/wiki/File:Ja-Ka.oga)
- [Japanese_ki.ogg](https://commons.wikimedia.org/wiki/File:Japanese_ki.ogg)
- [Japanese_ku.ogg](https://commons.wikimedia.org/wiki/File:Japanese_ku.ogg)
- [Japanese_ke.ogg](https://commons.wikimedia.org/wiki/File:Japanese_ke.ogg)
- [Japanese_ko.ogg](https://commons.wikimedia.org/wiki/File:Japanese_ko.ogg)

[Ja-O.oga](https://commons.wikimedia.org/wiki/File:Ja-O.oga) lists the author as presumed Spacecat2. The short recordings play locally. Other spoken examples may use the AI voice service. Neither speech recognition nor pitch matching is a reliable way to grade a learner's accent.

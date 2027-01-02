# Documentation

| Path | What it is | Changes? |
|---|---|---|
| [design/](design/README.md) | The vision and principles |  Yes, kept current |
| [design/technical/](design/technical/README.md) | How the system is built, one subject per file | Yes, kept current |
| [design/visual/](design/visual/README.md) | How the system looks and feels | Yes, kept current |
| [decisions.md](decisions.md) | The log of decisions, each with the design document it is written into | Append only |
| [implementation-plan.md](implementation-plan.md) | The order in which the first release is built, and how threads work at the same time. Agreed | Yes, while building |
| [implementation-packages.md](implementation-packages.md) | What each part of the plan builds, needs and is done by. Agreed | Yes, while building |
| [implementation-kickoff.md](implementation-kickoff.md) | When each thread can start, with its one-line goal and the rules a thread follows. Agreed | Yes, while building |
| [web-app-iphone-plan.md](web-app-iphone-plan.md) | What the web app needs to serve an iPhone and an iPad, in parts | Yes, while building |
| [feedback-plan.md](feedback-plan.md) | The plan for the third feedback: its 24 reports in categories, their causes, and the threads that fix them | Yes, while building |
| [own-assistant-plan.md](own-assistant-plan.md) | The plan for figures and cloned voices of a household's own, and for the clearer assistant page, in seven threads | Yes, while building |
| [install-web-app.md](install-web-app.md) | For the people of a household: how to use Heem in a browser. A part of the install guide, which is not written yet | Yes |
| [development-machine.md](development-machine.md) | The tools and keys on the machine the threads run on | Yes |
| [open-questions.md](open-questions.md) | Every open question in one list, for the owner to answer from | Yes |
| [reference/existing-voice-assistant.md](reference/existing-voice-assistant.md) | Findings from the earlier voice assistant project | Rarely |
| [reference/agent-harness-latency.html](reference/agent-harness-latency.html) | Measured delays of agent harnesses, as charts | Rarely |
| [reference/gpui.md](reference/gpui.md) | Research into GPUI as a toolkit, and into A2UI on it | Rarely |
| [reference/ui-toolkits.md](reference/ui-toolkits.md) | A survey of UI toolkits for the desktop, the phones and the web | Rarely |
| [reference/javascript-front-end.md](reference/javascript-front-end.md) | Research into a JavaScript front end over the Rust core: React Native, web shells, long lists and the character | Rarely |
| [reference/tauri.md](reference/tauri.md) | Research into Tauri 2 as the shell on Linux and Android, checked against the design language | Rarely |
| [reference/core-in-the-browser.md](reference/core-in-the-browser.md) | Research into the Rust core compiled to WebAssembly, and what a page cannot do | Rarely |
| [reference/ios.md](reference/ios.md) | Research into Heem on an iPhone and an iPad: as the web app, and as an iOS app without a Mac | Rarely |
| [reference/repository-layouts.md](reference/repository-layouts.md) | Research into how nine projects lay out a repository of Rust and TypeScript, and which Rust tools they use | Rarely |
| [reference/tag-timing.md](reference/tag-timing.md) | Research into lining a reply tag up with the speech: the estimate, the voices' own timings, splitting the text, and lining up afterwards | Rarely |
| [reference/listening-pages.md](reference/listening-pages.md) | Two measurements that can be repeated: how many listening pages a small server can hear, and what the figure costs a slow browser | Rarely |
| [sources/](sources/) | The original brief and design conversation, unedited | Never |

## Rules for these documents

- What a design document states is decided. What is not decided is under
  its "Open questions".
- Answering a question means removing it from "Open questions", writing
  the answer into the design, and adding a line to `decisions.md`, in the
  same change.
- A section whose heading starts with "Proposal" is not decided yet. It
  was written for the owner to review, and its file lists "agree to the
  proposal" under "Open questions".
- Say what is verified and what is assumed.
- The plan lives here as Markdown for now, not in GitHub issues.

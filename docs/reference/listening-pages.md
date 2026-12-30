# Listening pages and the figure

Two measurements for the household page of the web app: how many pages a
small server can hear at once, and what the figure costs a slow browser.
Both run in GitHub Actions, and anybody can repeat them.

This page says how they are done and what they found. It decides nothing.
The design is in [wake word](../design/technical/voice/wake-word.md) and
[rendering](../design/technical/figure/rendering.md).

Status: the measurements are built. The tables are still empty.

## Several listening pages on a small server

A household page streams its microphone while it is visible, and the
server looks for the wake word. So each page costs the server work, also
while nobody speaks.

### How it is measured

- A release build of the server on GitHub's ARM runner, with its local
  speech models. The kernel holds it to 4 processor cores and 4 GB of
  memory, and in a second job to 2 cores and 4 GB. The program reads the
  limit back from the kernel, and stops when it does not hold.
- 1, 2, 4 and 8 pages. Each is registered as a household device of the
  form `web_app`, approved by an admin, and sends a frame of 20 ms every
  20 ms.
- Each room repeats 40 seconds: the wake phrase with a question, silence
  for the answer, five sentences without the wake phrase, and silence.
  The same is done with silence only.
- Two rooms never say the wake phrase together. Of devices that hear it
  within 0.2 seconds only one answers.
- The server is started anew for each row, and wakes once before the
  measurement begins.

| Column | What it is |
|---|---|
| Processor, mean and highest second | The processor time the kernel counted for the server, as a part of the whole limit |
| Memory, highest | The memory of the server's process, looked at each second |
| Phrases heard | Phrases after which a conversation began, before the talk in that room started |
| First message | From the end of the whole sentence with the wake phrase to the first message of the conversation. The server's wait for silence is in it |
| Woke without the phrase | Conversations that began at another moment |
| Works on after the sound | How long the server was still busy after the last frame |
| Fell behind | Yes when it worked on for more than 1 second, or a first message took more than 3 seconds. Both limits were chosen for this table |

### What is real and what is not

| Real | Not real |
|---|---|
| The release build, its speech models, and who spoke is looked up | The runner's processor. It may be much faster than that of a small server |
| The connection, the messages and the format of the sound | The pages: a program plays them, without a browser |
| The limit on cores and memory | The voice: the server's own, the same for everybody, in a quiet room |
| The spoken answer, which the server makes itself | The language model: a stand-in that answers at once |

- The program that plays the pages runs on the same machine. With 4 cores
  it shares them with the server. The output says how much it used, and
  how late its latest frame was.
- The small speech model misses a phrase now and then, also with time to
  spare. Compare a row with the one of 1 page.
- The output has the runner's processor and its result in
  `openssl speed -seconds 5 rsa2048`, which uses one core. Run the same on
  a small server to compare the two. It says little about how fast a
  speech model runs.

### What was found

With 4 cores and 4 GB:

| Pages | Sound | Processor, mean | Processor, highest second | Memory, highest | Phrases heard | First message, median | First message, slowest | Fell behind |
|---|---|---|---|---|---|---|---|---|
| 1, 2, 4, 8 | Silence and talk | to be filled in from the run | | | | | | |

With 2 cores and 4 GB:

| Pages | Sound | Processor, mean | Processor, highest second | Memory, highest | Phrases heard | First message, median | First message, slowest | Fell behind |
|---|---|---|---|---|---|---|---|---|
| 1, 2, 4, 8 | Silence and talk | to be filled in from the run | | | | | | |

The runner's processor and its one-core result: to be filled in from the
run.

## The figure

The budget is at most 30 frames a second, and 8 ms for each frame on a
tablet of about five years old. See
[the budget](../design/technical/figure/rendering.md#the-budget).

### How it is measured

- The web app has a page for it, at `/app/?measure=figure`. It draws the
  default figure, the butterfly, at the size of the stage: about 30
  seconds at rest and about 30 seconds speaking.
- It needs no sign-in: the figure's package comes with the web app, and
  is loaded only on this page.
- The time of a frame is how long the page itself works on it: the pose,
  the springs and the draw calls. What the graphics card does after that
  is not in it. A card that is too slow shows as fewer frames a second.
- In GitHub Actions the page runs in Chromium at the runner's own speed,
  and with the processor slowed down 4 and 6 times.

### What is real and what is not

| Real | Not real |
|---|---|
| The built web app, its figure, and the code that draws it | In GitHub Actions: the graphics card. There is none, so Chromium draws in software |
| The movement of the mouth, from the loudness of speech | The speech: there is no sound, and the figure makes no gestures |
| On a tablet: everything about the device | In GitHub Actions: the slow processor. Only the page's own work is slowed down |

So the numbers from GitHub Actions are rough. Those of a tablet count.

### What was found

In GitHub Actions, rough:

| Slowed down | The figure | Frames a second | Page's work a frame, mean | Page's work a frame, 95th percentile |
|---|---|---|---|---|
| 1, 4 and 6 times | At rest and speaking | to be filled in from the run | | |

On a real tablet, in slice 14:

| Tablet and browser | The figure | Frames a second | Page's work a frame, 95th percentile |
|---|---|---|---|
| to be filled in from the tablet | At rest and speaking | | |

## Repeating it

| What | How |
|---|---|
| Both, in GitHub Actions | Actions, Measure, Run workflow. The tables are in the summary of the run |
| The pages, on a Linux machine | `just measure-listening-pages 4 4`: the cores, and the memory in GB. It needs systemd, sudo without a password, and port 11434 free |
| The pages, on a small server without building there | The same, with `SERVER=` and the path of an unpacked release |
| The figure, slowed down | `just licences`, then `just measure-figure` |

The workflow also runs on a pull request that changes the measuring
itself, and on no other.

### On a tablet

1. Charge it, and close other apps.
2. Open the household's address with `/app/?measure=figure` behind it.
3. Leave it in view and do not touch it, for a little over a minute. A
   page that went out of view says so: load it again.
4. Read off, for "At rest" and "Speaking": the frames a second and the
   milliseconds a frame. The screen and the browser are below them. A
   screenshot holds it all.

Good is close to 30 frames a second while speaking, and at most 8 ms a
frame.

## Not checked

- The processor of a real small server, such as a Raspberry Pi.
- Real voices, noise and echo in a real room.
- Two rooms that say the wake phrase at the same moment.
- The work of the graphics card for one frame, and the power it uses.

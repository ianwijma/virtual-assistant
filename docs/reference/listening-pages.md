# Listening pages and the figure

Two measurements for the household page of the web app: how many pages a
small server can hear at once, and what the figure costs a slow browser.
Both run in GitHub Actions, and anybody can repeat them.

This page says how they are done and what they found. It decides nothing.
The design is in [wake word](../design/technical/voice/wake-word.md) and
[rendering](../design/technical/figure/rendering.md).

Status: measured on 30 December 2026, in
[this run](https://github.com/ianwijma/virtual-assistant/actions/runs/52663873269).
The figure on a real tablet follows in slice 14 of the web app (decision
2750).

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
- Each wake counts for the phrase before it, and each phrase has one wake
  at most.

| Column | What it is |
|---|---|
| Kept up with the sound | See below |
| Processor, mean and highest second | The processor time the kernel counted for the server, as a part of the whole limit |
| Memory, highest | The memory of the server's process, looked at each second |
| Phrases heard in time | The first message of the conversation came at most 3 seconds after the phrase |
| Late | It came later than that. A wake after the talk began counts here too, and the talk may have caused it |
| Missed | No conversation began |
| Extra wakes | Conversations that belong to no phrase |
| First message | From when the last sound of the sentence with the wake phrase was really sent to the first message of the conversation, also of the late ones. The server's wait for silence is in it |
| Work left after the last sound | How long the server was still busy once the sound stopped. It is done after one second in a row in which it does next to nothing. "Still busy after 30 s" when that did not come |
| Sound sent late by at most | How far the program that plays the pages fell behind |
| Looked at the server late by at most | How late the same program was with its looks at the server after the last sound |
| Highest `bufferedAmount` of one page | In bytes: the most that the socket of one page had not handed to the system yet. That program can cause it, and so can a server that does not read |

What "Kept up with the sound" says:

| Answer | When |
|---|---|
| Yes | At most 1 second of work was left, and every phrase was heard in time |
| No | More work was left, or a phrase was late |
| Not known, with the number missed | A phrase was missed. The server may have dropped the sound, or the small speech model did not understand it |
| Not usable | The program that plays the pages was more than 100 ms late, with the sound or with a look at the server after it. The row then says nothing about the server |

The limits of 1 second, 3 seconds and 100 ms were chosen for this table.

### What is real and what is not

| Real | Not real |
|---|---|
| The release build, its speech models, and who spoke is looked up | The runner's processor. It may be much faster than that of a small server |
| The connection, the messages and the format of the sound | The pages: a program plays them, without a browser |
| The limit on cores and memory | The voice: the server's own, the same for everybody, in a quiet room |
| The spoken answer, which the server makes itself | The language model: a stand-in that answers at once |
| The reports of how much of the answer was heard, at the moments of a real page | The speaker: nothing is played, and its delay is given as zero |

- The program that plays the pages runs on the same machine. With 4 cores
  it shares them with the server. The output says how much it used.
- The small speech model misses a phrase now and then, also with time to
  spare. Compare a row with the one of 1 page.
- The output has the runner's processor and its result in
  `openssl speed -seconds 5 rsa2048`, which uses one core. Run the same on
  a small server to compare the two. It says little about how fast a
  speech model runs.

### What was found

With 4 cores and 4 GB:

| Pages | Sound | Kept up with the sound | Processor, mean | Processor, highest second | Memory, highest | Phrases heard in time | Late | Missed | Extra wakes | First message, median | First message, slowest | Work left after the last sound |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | Silence | Yes | 0% | 0% | 400 MB | - | - | - | 0 | - | - | 0.00 s |
| 1 | Talk | Yes | 1% | 18% | 443 MB | 6 of 6 | 0 | 0 | 0 | 0.95 s | 0.96 s | 0.00 s |
| 2 | Silence | Yes | 1% | 1% | 410 MB | - | - | - | 0 | - | - | 0.00 s |
| 2 | Talk | Yes | 3% | 17% | 450 MB | 6 of 6 | 0 | 0 | 0 | 0.93 s | 0.98 s | 0.00 s |
| 4 | Silence | Yes | 1% | 1% | 422 MB | - | - | - | 0 | - | - | 0.00 s |
| 4 | Talk | Yes | 5% | 18% | 523 MB | 12 of 12 | 0 | 0 | 0 | 0.93 s | 0.97 s | 0.00 s |
| 8 | Silence | Yes | 2% | 2% | 450 MB | - | - | - | 0 | - | - | 0.00 s |
| 8 | Talk | Yes | 10% | 23% | 583 MB | 24 of 24 | 0 | 0 | 0 | 0.93 s | 1.00 s | 0.00 s |

With 2 cores and 4 GB:

| Pages | Sound | Kept up with the sound | Processor, mean | Processor, highest second | Memory, highest | Phrases heard in time | Late | Missed | Extra wakes | First message, median | First message, slowest | Work left after the last sound |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | Silence | Yes | 1% | 1% | 405 MB | - | - | - | 0 | - | - | 0.00 s |
| 1 | Talk | Yes | 3% | 30% | 475 MB | 6 of 6 | 0 | 0 | 0 | 0.98 s | 0.99 s | 0.00 s |
| 2 | Silence | Yes | 1% | 1% | 409 MB | - | - | - | 0 | - | - | 0.00 s |
| 2 | Talk | Yes | 5% | 31% | 446 MB | 6 of 6 | 0 | 0 | 0 | 0.98 s | 1.00 s | 0.00 s |
| 4 | Silence | Yes | 2% | 2% | 420 MB | - | - | - | 0 | - | - | 0.00 s |
| 4 | Talk | Yes | 11% | 40% | 470 MB | 12 of 12 | 0 | 0 | 0 | 0.97 s | 1.00 s | 0.00 s |
| 8 | Silence | Yes | 4% | 4% | 449 MB | - | - | - | 0 | - | - | 0.00 s |
| 8 | Talk | Yes | 22% | 52% | 577 MB | 24 of 24 | 0 | 0 | 0 | 0.97 s | 1.01 s | 0.00 s |

- The sound was sent at most 11 ms late, the looks at the server were at
  most 2 ms late, and nothing waited in a socket.
- The runner has a Neoverse-N2 with 4 cores. One core made 1300 signatures
  a second in `openssl speed -seconds 5 rsa2048`.
- So on this processor a server of 2 cores hears 8 pages with room to
  spare. A slower processor was not measured.

## The figure

The budget is at most 30 frames a second, and 8 ms for each frame on a
tablet of about five years old. See
[the budget](../design/technical/figure/rendering.md#the-budget).

### How it is measured

- The web app has a page for it, `/app/measure-figure.html`. It is a file
  of its own, and nothing of the app runs in it. It draws the
  default figure, the butterfly, at the size of the stage: about 30
  seconds at rest and about 30 seconds speaking.
- It needs no sign-in: the figure's package comes with the web app, and
  is loaded only on this page.
- Frames drawn a second are the frames that the page drew. A browser does
  not say what the screen showed.
- The work on a frame is how long the page itself is busy with it: the
  pose, the springs and the draw calls. Nothing after that is in it.
- The browser calls the page each time it may draw. The time between
  these calls is given too. The browser may call and still not show the
  frame.
- **No number here shows stutter.** Look at the figure for that.
- When the browser takes the graphics away, or the page goes out of view,
  it says "not measured".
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

| Slowed down | The figure | Frames drawn a second | Page's work a frame, mean | Page's work a frame, 95th percentile | 95th percentile at most 8 ms | Between the browser's calls to draw, 95th percentile | Between the browser's calls to draw, longest |
|---|---|---|---|---|---|---|---|
| Not | At rest | 30.0 | 0.6 ms | 0.8 ms | Yes | 16.7 ms | 33.4 ms |
| Not | Speaking | 30.0 | 0.5 ms | 0.6 ms | Yes | 16.7 ms | 16.8 ms |
| 4 times | At rest | 30.0 | 2.4 ms | 3.2 ms | Yes | 16.8 ms | 33.4 ms |
| 4 times | Speaking | 30.0 | 2.0 ms | 2.6 ms | Yes | 16.8 ms | 50.0 ms |
| 6 times | At rest | 29.9 | 3.5 ms | 4.8 ms | Yes | 16.8 ms | 33.4 ms |
| 6 times | Speaking | 29.9 | 3.3 ms | 4.2 ms | Yes | 16.8 ms | 50.0 ms |

The runner has an AMD EPYC 9V74, and SwiftShader drew the figure. At rest it
draws 30 frames a second, where the design says 15:
[issue 1008](https://github.com/ianwijma/virtual-assistant/issues/1008).

On a real tablet, in slice 14:

| Tablet and browser | The figure | Frames drawn a second | Page's work a frame, 95th percentile | Stutter seen by eye |
|---|---|---|---|---|
| to be filled in from the tablet | At rest and speaking | | | |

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
2. Open the household's address, with `https://` before it and
   `/app/measure-figure.html` behind it.
3. Leave it in view and do not touch it, for a little over a minute. A
   page that went out of view says so: load it again.
4. Meanwhile, look whether the figure stutters. No number shows that.
5. Read off the two large numbers, for "At rest" and "Speaking": the
   frames drawn a second and the milliseconds of work a frame. A
   screenshot holds it all, with the screen and the browser.

Good is close to 30 frames drawn a second while speaking, at most 8 ms of
work a frame, and no stutter to be seen.

## Not checked

- The processor of a real small server, such as a Raspberry Pi.
- Real voices, noise and echo in a real room.
- Two rooms that say the wake phrase at the same moment.
- The work of the graphics card, what the screen showed, and the power
  that the figure uses.

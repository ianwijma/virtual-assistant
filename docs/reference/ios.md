# iPhone and iPad

Research into Heem on an iPhone and an iPad, in two ways: as the web app,
which was chosen (decision 2629), and as an iOS app, which is set aside. The
order of the work is in [the plan](../web-app-iphone-plan.md).

Researched on 28 and 29 December 2026. "Verified" means read in this
repository, tried, or read in documentation of Apple, WebKit or GitHub.
"Reported" means read in issues, forums or blogs. "Assumed" is general
knowledge that was not checked. Nothing was built or tried on an iPhone.

## The web app on an iPhone

| What | On iOS 26 | |
|---|---|---|
| Push to a closed page | Only for a web app on the Home Screen. No Apple account for developers is needed. It asks for leave after a touch | Verified |
| What a push may do | It must show a notification. A page that does not loses its push | Verified |
| Microphone | Works, but a web app on the Home Screen asks again at every start. Settings has no switch to allow it for good. Open at WebKit without an answer (bug 327237) | Reported |
| Moving between pages in the app | Made iOS ask for the microphone again before iOS 14.5 (bug 215884). One person reports it again in 2026 | Reported, to try |
| A touch on a notification | May bring the app to the front without telling the page what was touched. Open at WebKit, up to iOS 27.2 (bug 268797) | Reported, to try |
| Storage | Apart from Safari's, and not cleared after 7 days as Safari's is | Reported |
| Screen that stays on | From iOS 18.4 on the Home Screen | Reported |
| Adding to the Home Screen | By hand, from the share menu, with "Open as Web App" left on. A page cannot offer it with a button | Reported |
| Widget, shortcuts on the icon, share sheet | Not for a web app | Reported; the widget is assumed |
| Work in the background | No background sync | Reported |
| Own certificate | Needs the profile and a switch in the settings under Certificate Trust Settings. Safari has no way past the warning without it | Reported |
| Service worker and push with an own certificate | No source was found. It should work once the certificate is trusted | Assumed, to try first |

## The iOS app, set aside

The rest of this file is about an iOS app: hardware, software, accounts and
code. The owner would like to do it without a Mac. The plan made from it is
in [pull request 899](https://github.com/ianwijma/virtual-assistant/pull/899),
which was closed and not merged. "The design" below is the design in that
pull request.

## In short

- **It can be done without owning a Mac.** The app still has to be built on
  macOS, but GitHub lends one for each build. That is free and unlimited for
  a public repository, which this is (verified).
- **A real iPhone is needed.** A free Apple account is enough to start. Push,
  TestFlight and the App Store need the paid Apple Developer Program.
- **The screens and the core carry over.** The work is the native part: about
  4,300 lines of Kotlin have to get a counterpart in Swift.
- **Three things cannot work as on Android:** the wake word with the app
  closed, an alarm that was set elsewhere while the app is closed, and kiosk
  mode that the app switches on by itself.

## Hardware

| What | Needed? | Note |
|---|---|---|
| iPhone 11 or later | Yes | The oldest that runs iOS 26 and 27 (reported) |
| USB cable to the Linux computer | Yes | For logs and for inspecting the page |
| iPad | Only for the household tablet | |
| Mac | No | A rented one helps with a hard bug. Scaleway: about €0.22 an hour for an M4, at least 24 hours (reported) |

## Accounts and software

| What | Cost | Note |
|---|---|---|
| Apple Developer Program | $99 a year | Needed for push, TestFlight and the App Store. Enrolling works from an iPhone |
| GitHub runner `xcode-27` | Free | 3 cores, 7 GB. At most 5 macOS jobs at once, 6 hours for each (verified) |
| Certificate, profiles and App Store Connect API key | With the paid account | The certificate and profiles sign, the key lets CI upload. Kept in a protected GitHub environment, as the repository is public |
| `pymobiledevice3` or `libimobiledevice` | Free | Logs and page inspection from Linux. Support for the newest iOS was not confirmed |
| Push relay | Hosting | A small service of the project (decision 762). It is infrastructure, so it goes through the homelab project |

- **Apple asks for the iOS 27 SDK from April 2027** for uploads (verified).
  Tauri 2.13 with tao 0.38, which the app uses, is newer than the versions
  reported to start on it. `Info.plist` needs a scene manifest.
- **Tools that build on Linux exist** (`xtool`, `xcross`), but their own
  documentation points out that Apple's licence allows its SDK only on Apple
  hardware. They do not mention Tauri. Not advised.
- **A free Apple account** installs an app for 7 days at a time, on at most 3
  devices with 3 apps each (verified), and without push (reported). GitHub
  then builds an unsigned app, and a tool on Linux signs and installs it.
  Impactor and iloader run on Linux (reported, up to iOS 26). The tool is
  chosen in the trial. The iPhone has to be in Developer Mode for it. Its
  switch shows in the settings only after a computer paired with the iPhone
  (verified for a Mac, assumed for Linux).

## What was tried

`cargo check` for `aarch64-apple-ios`, on Linux:

| Crate | Result |
|---|---|
| `heem-protocol`, `heem-core`, `heem-echo`, `heem-bridge` | Compile unchanged |
| `heem-bridge` with `native-network` or `android-voice` | Stops at `ring`, which needs Apple's C compiler. Not a fault in our code; the rest is unknown until a macOS build |

## Code

Read in the code (verified, lines counted on 29 December 2026). The size of
each piece of work is a judgement.

| Part | Android now | On iOS | Work |
|---|---|---|---|
| Project | `gen/android` | `gen/apple`, made by `tauri ios init` on a macOS runner | Small |
| Workflow | `android.yml` | `ios.yml`: build, sign, TestFlight | Small |
| Rust conditions | `target_os = "android"` | `phone_voice` is built for every phone but uses modules that are Android only; the opener plugin is not a dependency on iOS; `discovery` is left out | Small |
| Bindings | UniFFI to Kotlin | UniFFI to Swift, from the same Rust. `android-voice` gets a neutral name | Small |
| Page | `isPhone()` looks for Android | Must know iOS. An iPad says it is a Macintosh, so `deviceForm()` takes it for a desktop | Small |
| Finding the server | `NsdManager` | Apple's Bonjour browser, with the service named in `Info.plist` | Small |
| Restart after a reset | `RestartActivity` | iOS does not let an app restart itself: start anew inside the process | Medium |
| Voice | `VoiceService`, 1,240 lines | `AVAudioEngine` and an audio session, with calls and headsets that interrupt | Large |
| Notifications | `VoiceNotifications`, 623 lines | Apple's push, an extension that fills in the text, and storage shared with it | Large |
| Alarms | 1,330 lines | AlarmKit, from iOS 26, with a permission of its own. Apple draws the ringing screen, and a small widget extension shows a timer that counts down | Large |
| Server | None | Keeps the push address of each iPhone and which alarms it confirmed, and talks to the relay | Medium |
| Kiosk | `Kiosk.kt` | Guided Access, which a person starts by hand | Small |
| Room light | Light sensor | The camera (decision 731) | Medium |

## What differs from Android

- **The wake word.** iOS lets an app keep recording when it is locked, if the
  recording began with the app on the screen. It cannot begin in the
  background (reported). So it ends with a phone call or when the app is
  swiped away, until the app is opened. An orange dot shows all the time,
  and Apple's review may refuse it. The design does not use this: an iPhone
  hears the wake word only while the app is open.
- **Another assistant in the place of Siri** is possible only in Japan: on
  the side button, without a wake word, with an entitlement of Apple
  (verified). No such choice was found for the EU. A widget that opens the app
  works everywhere, and the app may then use the microphone, as it is on the
  screen (assumed).
- **An alarm the iPhone knows rings well.** AlarmKit goes through silent mode
  and Focus (verified), and rings with the app closed.
- **An alarm set elsewhere may not reach a closed iPhone.** Apple does not
  promise that a silent push arrives, and advises at most two or three an
  hour (verified). One that is held back is lost when the app is swiped away
  (verified), and an app that was swiped away does not get a new one
  (assumed).
  Whether the notification extension may set an alarm is disputed: a forum
  answer says no, one blog says it worked (reported). An ordinary
  notification, 10 seconds after the moment as on every phone, is more
  likely to arrive, but is not promised either. It goes only for an alarm
  that the iPhone has not confirmed.
- **Notifications away from home.** A silent wake-up runs the app in the
  background. The extension that fills in a text runs only for a push with
  an alert, and has about 30 seconds (verified). Either way the text cannot
  be fetched from home without Tailscale, so the push carries it encrypted.
  Apple allows 4 KB for a push in all. An extension may hold
  back an alert only with a permission Apple gives on request (verified), so
  the design lets nothing but the push alert.
- **Encryption.** Apple asks questions on it for each build before it can be
  tested in TestFlight, or for a fixed answer in `Info.plist` (verified).
- **The home network.** Extensions share the app's permission for it, and
  finding the server with Bonjour by its named service needs no special
  permission from Apple (verified).

## App Store

- **The licence permission is decided but not in the repository.** Decision
  763 adds a permission under section 7 of the GPLv3. `LICENSE` does not hold
  it yet. It has to be there before the first outside contribution.
- **The reviewer has no home server.** Apple asks for a working account or a
  demo mode (verified), so a public demo server is needed.
- **Third-party AI** needs a clear notice and the person's permission
  (verified).
- **A privacy policy** has to be linked in the app and in App Store Connect,
  and Apple's form on what data the app collects has to be filled in
  (verified).
- **"Sign in with Google"** is allowed only beside a way to sign in that takes
  no more than a name and an email address, lets a person keep that address
  private, and does not follow them for advertising (verified). It is not
  certain that the mailed code counts as one. Leaving the Google button out of
  the App Store build avoids the question.
- **Deleting an account in the app** is asked of an app in which people can
  make one (verified). An invited person signs in to a household here, so
  whether this counts is not certain.
- **TestFlight for the household** needs no App Store review for members of
  the team. Each build works for 90 days (assumed).

## Sources

For the web app:

- [WebKit: web push on iOS](https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/)
  and [declarative web push](https://webkit.org/blog/16535/meet-declarative-web-push/)
- [What a web app can do on iOS](https://firt.dev/notes/pwa-ios/)
- WebKit bugs [327237](https://bugs.webkit.org/show_bug.cgi?id=327237) and
  [215884](https://bugs.webkit.org/show_bug.cgi?id=215884), on the
  microphone, and [268797](https://bugs.webkit.org/show_bug.cgi?id=268797), on
  a touch on a notification
- [Apple: open a website as an app](https://support.apple.com/en-az/guide/iphone/iphea86e5236/26/ios/26)
- [Trusting an own certificate](https://homelabrouter.com/trust-internal-ca-certificate-devices/)
  and [no way past the warning](https://doc-kurento.readthedocs.io/en/latest/knowledge/selfsigned_certs.html)

For the iOS app:

- [Apple: the side button in Japan](https://developer.apple.com/documentation/appintents/launching-your-voice-based-conversational-app-from-the-side-button-of-iphone)
- [Sideloading tools compared](https://libshortcut.com/blog/install-ipa-iphone-without-jailbreak/)
  and [free and paid accounts](https://expo.dev/blog/apple-developer-program-explained-free-vs-paid)
- [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
  and [limits](https://docs.github.com/en/actions/reference/limits)
- [Apple: memberships](https://developer.apple.com/support/compare-memberships/)
  and [review guidelines](https://developer.apple.com/app-store/review/guidelines/)
- [Apple: AlarmKit](https://developer.apple.com/documentation/alarmkit/scheduling-an-alarm-with-alarmkit),
  [background push](https://developer.apple.com/documentation/usernotifications/pushing-background-updates-to-your-app),
  [notification extension](https://developer.apple.com/documentation/usernotifications/modifying-content-in-newly-delivered-notifications),
  [local network](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)
- [AlarmKit in an extension: no](https://developer.apple.com/forums/thread/863185)
  and [yes](https://blog.jacobstechtavern.com/p/apps-system-design)
- [Recording in the background](https://github.com/thomaseude/t3code-voice/issues/6)
- [Apple: holding back an alert](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.usernotifications.filtering)
  and [encryption questions for a test build](https://developer.apple.com/help/app-store-connect/test-a-beta-version/provide-export-compliance-information-for-beta-builds/)
- [Apple: Developer Mode](https://developer.apple.com/documentation/xcode/enabling-developer-mode-on-a-device)
- [Apple: iOS 27 SDK from April 2027](https://developer.apple.com/app-store/submitting/)
  and [Tauri on it](https://github.com/CrispStrobe/crispaudio/pull/38)
- [Signing Tauri from CI](https://github.com/yoke-is/yoke/pull/2136)
- [Which iPhones run iOS 27](https://www.macworld.com/article/1811287/which-version-of-ios-can-my-iphone-run.html)
- [Rented Macs](https://nomac.app/blog/cloud-mac-services-compared-2026)
- [xcross](https://github.com/arxdeus/xcross)
- [Inspecting from Linux](https://github.com/raisulkhairi/ios-inspect-linux)

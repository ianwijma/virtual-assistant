// Development only: the cards while the screen is shared and their settings, for
// pictures. Open /src/notifications/preview/hidden.html?picture=cards (or
// settings) on the client's dev server.
import { HeemIconProvider } from "@heem/assets/icons";
import { NotificationStack, SettingsGroup } from "@heem/ui";
import type { ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "../../styles.css";
import type { CardDetail } from "../../../../../packages/app-frame/src/notifications/cardDetail";
import {
  sampleQuestion,
  sampleReminder,
} from "../../../../../packages/app-frame/src/notifications/feed.fake";
import { cardEntry } from "../../../../../packages/app-frame/src/notifications/NotificationCards";
import { ringingEntry } from "../../../../../packages/app-frame/src/notifications/ringingTimers";
import {
  CardTextSettings,
  NewSignInBanner,
} from "../../../../../packages/app-frame/src/settings/CardTextSettings";
import {
  type CardTextStatus,
  fakeCardTextApi,
} from "../../../../../packages/app-frame/src/settings/cardText";

const desktop = "linear-gradient(135deg, #5b7fa6, #9a86b8)";

function Part({
  name,
  note,
  children,
}: {
  name: string;
  note: string;
  children: ReactNode;
}) {
  return (
    <section>
      <h2 className="type-heading m-[0]">{name}</h2>
      <p className="type-label mt-[0] mb-3 text-text-2">{note}</p>
      {children}
    </section>
  );
}

function Cards({ detail }: { detail: CardDetail }) {
  const now = Date.now();
  const message = {
    ...sampleReminder,
    kind: "notification" as const,
    source_name: "Signal",
    title: "Sam: the test results are in, call me",
  };
  const ring = {
    timerId: "pills",
    kind: "timer",
    label: "Take the medicine",
    dueAt: now,
  } as const;
  return (
    <div style={{ width: 340, height: 264, padding: 24, background: desktop }}>
      {detail === "nothing" ? null : (
        <NotificationStack
          fallback="solid"
          notifications={[
            ringingEntry(ring, () => {}, detail),
            cardEntry(message, now, detail),
            cardEntry(sampleQuestion, now, detail),
          ]}
        />
      )}
    </div>
  );
}

function CardsPicture() {
  return (
    <>
      <Part name="Before" note="Everybody in the call reads along">
        <Cards detail="everything" />
      </Part>
      <Part name="After" note="Who and which app, from the start">
        <Cards detail="who" />
      </Part>
      <Part name="After" note="Chosen: Only “New notification”">
        <Cards detail="new_notification" />
      </Part>
      <Part name="After" note="Chosen: Nothing until sharing stops">
        <Cards detail="nothing" />
      </Part>
    </>
  );
}

function Settings(status: Partial<CardTextStatus>) {
  return (
    <div style={{ width: 460 }}>
      <SettingsGroup heading="Notifications">
        <CardTextSettings api={fakeCardTextApi(status)} />
      </SettingsGroup>
    </div>
  );
}

function SettingsPicture() {
  return (
    <>
      <Part name="GNOME and KDE" note="With Wayland">
        <Settings noticing="always" />
      </Part>
      <Part name="X11" note="The switch is on">
        <Settings noticing="rarely" treatedAsShared />
      </Part>
      <Part name="GNOME, until the next sign-in" note="On top of the settings">
        <div style={{ width: 460 }}>
          <NewSignInBanner
            api={fakeCardTextApi({ needsNewSignIn: true })}
            active
          />
        </div>
      </Part>
    </>
  );
}

const picture = new URLSearchParams(location.search).get("picture");

createRoot(document.getElementById("root") as HTMLElement).render(
  <HeemIconProvider>
    <main
      className="flex gap-6 bg-bg p-6 text-text"
      style={{ width: "max-content" }}
    >
      {picture === "settings" ? <SettingsPicture /> : <CardsPicture />}
    </main>
  </HeemIconProvider>,
);

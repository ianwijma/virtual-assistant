import type {
  Bridge,
  ClipboardDevicePreview,
  ClipboardDeviceSaved,
  ClipboardItemSummary,
  ClipboardSendTarget,
  ClipboardSendTargets,
  Messages,
} from "@heem/bridge";
import {
  ActionPanel,
  Banner,
  type BannerKind,
  ClipboardPreview,
  ClipboardPreviewEmpty,
  ClipboardRow,
  ClipboardRowList,
  type PanelAction,
} from "@heem/ui";
import { useEffect, useRef, useState } from "react";
import {
  actionOfCtrlKey,
  type ClipboardActionId,
  clipboardActionGroups,
  clipboardActions,
  isLink,
  sizeLabel,
} from "./clipboardActions";
import { useClipboardHistory } from "./useClipboardHistory";

export type ClipboardLauncherViewProps = {
  bridge: Bridge;
  /** The words of the launcher's search line. */
  query: string;
  /** The launcher is the screen on show. */
  active: boolean;
  /** An item was put on the system clipboard: the launcher hides. */
  onPasted: () => void;
};

/**
 * The sandbox page of copied html: no scripts, nothing loaded but data pictures,
 * no link destinations, and nothing that can be clicked.
 */
export function previewDocument(cleanedHtml: string): string {
  const page = new DOMParser().parseFromString(cleanedHtml, "text/html");
  for (const element of page.querySelectorAll("*")) {
    for (const name of ["href", "action", "formaction", "srcset", "ping"]) {
      element.removeAttribute(name);
    }
    if (!element.getAttribute("src")?.startsWith("data:"))
      element.removeAttribute("src");
  }
  return `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:"><style>html{pointer-events:none;color-scheme:light;background:#fff;color:#000}</style>${page.body.innerHTML}`;
}

/** "now", "4 m", "3 h", "2 d": the one-line row's time. */
export function agoLabel(copiedAt: number, now: number): string {
  const minutes = Math.max(0, Math.floor((now - copiedAt) / 60_000));
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} m`;
  if (minutes < 60 * 24) return `${Math.floor(minutes / 60)} h`;
  return `${Math.floor(minutes / (60 * 24))} d`;
}

/** "Today, 09:41", "Yesterday, 09:41", "12 Dec, 09:41": the preview's time. */
export function whenLabel(copiedAt: number, now: number): string {
  const time = new Date(copiedAt).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
  const startOfDay = (stamp: number) => new Date(stamp).setHours(0, 0, 0, 0);
  const days = Math.round(
    (startOfDay(now) - startOfDay(copiedAt)) / 86_400_000,
  );
  if (days <= 0) return `Today, ${time}`;
  if (days === 1) return `Yesterday, ${time}`;
  const day = new Date(copiedAt).toLocaleDateString([], {
    day: "numeric",
    month: "short",
  });
  return `${day}, ${time}`;
}

function firstLine(text: string): string {
  const line = text.split("\n").find((one) => one.trim() !== "") ?? "";
  return line.trim().slice(0, 120);
}

/** How long a notice stays, in milliseconds. */
const noticeMs = 4_000;

type Notice = { kind: BannerKind; words: string };

/** Which panel is open: the actions of the item, or the devices to send it to. */
type PanelName = "none" | "actions" | "targets";

function focusLine() {
  document
    .querySelector<HTMLInputElement>("[data-launcher-head] input")
    ?.focus();
}

function rowKind(item: ClipboardItemSummary) {
  if (item.from_password_manager) return "hidden" as const;
  if (item.content_kind === "image") return "image" as const;
  return isLink(item.plain_text) ? ("link" as const) : ("text" as const);
}

/** How big it is: the bytes of a picture or file, the letters of a text. A hidden text gives none. */
function sizeFact(item: ClipboardItemSummary): string | undefined {
  if (item.from_password_manager) return undefined;
  if (item.content !== undefined) return sizeLabel(item.content.size_bytes);
  const letters = item.plain_text.length;
  return `${letters} ${letters === 1 ? "character" : "characters"}`;
}

function previewLabel(item: ClipboardItemSummary): string {
  if (item.from_password_manager) return "Hidden text";
  if (item.content_kind === "html") return "Plain text";
  if (item.content_kind === "image") return "Image";
  if (item.content_kind === "file") return "File";
  return "Text";
}

/**
 * The launcher's clipboard view: the copy history, newest first, filtered by
 * the search line. Enter puts the highlighted item on the system clipboard and
 * hides the launcher. Ctrl K opens the item's actions, and each action has its
 * Ctrl key. The keys are caught on the document while the view is mounted, when
 * they come from the launcher's search line.
 */
export function ClipboardLauncherView({
  bridge,
  query,
  active,
  onPasted,
}: ClipboardLauncherViewProps) {
  const listRef = useRef<HTMLDivElement>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const items = useClipboardHistory(bridge, query, active, reloadKey);
  const [highlightedId, setHighlightedId] = useState<string | undefined>();
  const [notice, setNotice] = useState<Notice | undefined>();
  const [panel, setPanel] = useState<PanelName>("none");
  const [targets, setTargets] = useState<ClipboardSendTarget[]>([]);
  const [sendItemId, setSendItemId] = useState<string | undefined>();
  const [preview, setPreview] = useState<
    { id: string; url: string | undefined } | undefined
  >();
  const current =
    items.find((item) => item.clipboard_item_id === highlightedId) ?? items[0];
  const currentId = current?.clipboard_item_id;
  const currentIsImage = current?.content_kind === "image";
  const currentIsHidden = current?.from_password_manager === true;
  // Show lasts while the item is open: another item or a closed view hides it.
  const [shown, setShown] = useState(false);
  useEffect(() => setShown(false), [currentId, active]);

  const reload = () => setReloadKey((key) => key + 1);
  const fail = (words: string) => setNotice({ kind: "error", words });

  /** Ask the device's own side; on its answer of `okType` run `onOk`, else tell. */
  const ask = <T extends keyof Messages>(
    type: T,
    body: Messages[T],
    okType: keyof Messages,
    failWords: string,
    onOk: (answered: unknown) => void,
  ) => {
    bridge
      .request(type, body)
      .then((answer) => {
        if (answer.type === okType) onOk(answer.body);
        else {
          console.warn(`launcher: ${type} failed`, answer.body);
          fail(failWords);
        }
      })
      .catch((error) => {
        console.warn(`launcher: ${type} failed`, error);
        fail(failWords);
      });
  };

  const paste = (item: ClipboardItemSummary, plainTextOnly: boolean) =>
    ask(
      "clipboard.device_paste",
      {
        clipboard_item_id: item.clipboard_item_id,
        plain_text_only: plainTextOnly,
      },
      "clipboard.device_pasted",
      "Could not put it on the clipboard.",
      () => onPasted(),
    );

  // The item is taken when the picker opens: the selection may move while it is open.
  const openTargets = (clipboard_item_id: string) =>
    ask(
      "clipboard.send_targets_read",
      {},
      "clipboard.send_targets",
      "Could not read your devices.",
      (answered) => {
        setTargets((answered as ClipboardSendTargets).send_targets);
        setSendItemId(clipboard_item_id);
        setPanel("targets");
      },
    );

  const run = (
    id: ClipboardActionId | "copy-plain",
    item: ClipboardItemSummary,
  ) => {
    const clipboard_item_id = item.clipboard_item_id;
    switch (id) {
      case "copy":
        paste(item, false);
        break;
      case "copy-plain":
        paste(item, true);
        break;
      case "open":
        ask(
          "clipboard.device_open",
          { clipboard_item_id },
          "clipboard.device_action_done",
          "Could not open it.",
          () => onPasted(),
        );
        break;
      case "save":
        ask(
          "clipboard.device_save",
          { clipboard_item_id },
          "clipboard.device_saved",
          "Could not save it.",
          (answered) =>
            setNotice({
              kind: "neutral",
              words: `Saved to ${(answered as ClipboardDeviceSaved).saved_path}`,
            }),
        );
        break;
      case "pin":
        ask(
          "clipboard.device_pin",
          { clipboard_item_id, pinned: !item.pinned },
          "clipboard.device_action_done",
          "Could not pin it.",
          reload,
        );
        break;
      case "delete":
        ask(
          "clipboard.device_delete",
          { clipboard_item_id },
          "clipboard.device_action_done",
          "Could not delete it.",
          reload,
        );
        break;
      case "send":
        openTargets(clipboard_item_id);
        break;
    }
  };

  const sendTo = (target: ClipboardSendTarget) => {
    if (!sendItemId) return;
    ask(
      "clipboard.device_send",
      {
        clipboard_item_id: sendItemId,
        to_device_id: target.device_id,
      },
      "clipboard.device_action_done",
      "Could not send it.",
      () =>
        setNotice({
          kind: "neutral",
          words: `Sent to ${target.device_name}.`,
        }),
    );
  };

  const closePanel = () => {
    setPanel("none");
    focusLine();
  };

  // A notice goes after a few seconds.
  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(undefined), noticeMs);
    return () => window.clearTimeout(timer);
  }, [notice]);

  // The names of the person's other devices, for the preview's "Copied on" and
  // the arrival notice. Read when the view is on show and when an item arrives.
  const [deviceNames, setDeviceNames] = useState<Map<string, string>>(
    () => new Map(),
  );
  const readDeviceNames = (): Promise<Map<string, string>> =>
    bridge
      .request("clipboard.send_targets_read", {})
      .then((answer) => {
        const names = new Map<string, string>();
        if (answer.type === "clipboard.send_targets")
          for (const target of (answer.body as ClipboardSendTargets)
            .send_targets)
            names.set(target.device_id, target.device_name);
        setDeviceNames(names);
        return names;
      })
      .catch((error) => {
        console.warn("launcher: could not read your devices", error);
        return new Map<string, string>();
      });
  useEffect(() => {
    if (active) void readDeviceNames();
  }, [active]);

  // An item another device sent here: a short notice naming the sender, and the
  // list is read again so the item is in it.
  useEffect(
    () =>
      bridge.on("clipboard.device_arrived", (arrived) => {
        reload();
        void readDeviceNames().then((names) =>
          setNotice({
            kind: "neutral",
            words: `${names.get(arrived.from_device_id) ?? "Another device"} sent you an item.`,
          }),
        );
      }),
    [bridge],
  );

  // The highlighted row stays in view while the arrow keys move it.
  useEffect(() => {
    if (currentId === undefined) return;
    listRef.current
      ?.querySelector("[aria-current]")
      ?.scrollIntoView({ block: "nearest" });
  }, [currentId, items]);

  // The picture of the highlighted image, read from the device (it fetches the
  // bytes when it does not hold them).
  useEffect(() => {
    if (!active || currentId === undefined || !currentIsImage) {
      setPreview(undefined);
      return;
    }
    let stopped = false;
    bridge
      .request("clipboard.device_preview_read", {
        clipboard_item_id: currentId,
      })
      .then((answer) => {
        if (stopped) return;
        if (answer.type === "clipboard.device_preview")
          setPreview({
            id: currentId,
            url: (answer.body as ClipboardDevicePreview).image_data_url,
          });
        else setPreview({ id: currentId, url: undefined });
      })
      .catch((error) => {
        console.warn("launcher: could not read the picture", error);
        if (!stopped) setPreview({ id: currentId, url: undefined });
      });
    return () => {
      stopped = true;
    };
  }, [bridge, active, currentId, currentIsImage]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const line = event.target;
      if (!(line instanceof HTMLInputElement) || panel !== "none") return;
      if (event.ctrlKey) {
        if (event.altKey || !current) return;
        const key = event.key.toLowerCase();
        if (key === "k") {
          event.preventDefault();
          setPanel("actions");
          return;
        }
        // Ctrl C with words selected, and Ctrl Backspace in words, stay the field's own.
        if (
          key === "c" &&
          !event.shiftKey &&
          line.selectionStart !== line.selectionEnd
        )
          return;
        if (key === "backspace" && line.value !== "") return;
        const id = actionOfCtrlKey(event);
        if (id === undefined) return;
        const action = clipboardActions(current).find((one) => one.id === id);
        event.preventDefault();
        if (action?.disabled) return;
        run(id, current);
        return;
      }
      const at = items.findIndex(
        (item) => item.clipboard_item_id === current?.clipboard_item_id,
      );
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        const next = Math.min(
          items.length - 1,
          Math.max(0, at + (event.key === "ArrowDown" ? 1 : -1)),
        );
        setHighlightedId(items[next]?.clipboard_item_id);
      } else if (event.key === "Enter") {
        event.preventDefault();
        if (current) paste(current, false);
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  });

  const targetActions: PanelAction[] =
    targets.length > 0
      ? targets.map((target) => ({
          id: target.device_id,
          label: target.device_name,
        }))
      : [
          {
            id: "none",
            label: "No other device",
            statusContent: "No other device is signed in.",
          },
        ];

  const now = Date.now();
  return (
    <div className="flex min-h-[0] flex-1 flex-col">
      {notice ? <Banner kind={notice.kind}>{notice.words}</Banner> : null}
      {/* The list at the left, the preview of the highlighted item at the right. */}
      <div className="flex min-h-[0] flex-1">
        <div
          ref={listRef}
          className={
            current
              ? "min-h-[0] w-1/2 flex-none overflow-y-auto border-line border-r border-solid p-2"
              : "min-h-[0] flex-1 overflow-y-auto p-2"
          }
        >
          {items.length === 0 ? (
            <ClipboardPreviewEmpty className="h-full">
              {query.trim() === ""
                ? "Nothing was copied yet."
                : `Nothing matches “${query.trim()}”.`}
            </ClipboardPreviewEmpty>
          ) : (
            <ClipboardRowList inset>
              {items.map((item) => (
                <ClipboardRow
                  key={item.clipboard_item_id}
                  inline
                  kind={rowKind(item)}
                  title={firstLine(item.plain_text)}
                  when={agoLabel(item.copied_at, now)}
                  pinned={item.pinned}
                  imageSrc={
                    preview?.id === item.clipboard_item_id
                      ? preview.url
                      : undefined
                  }
                  selected={
                    item.clipboard_item_id === current?.clipboard_item_id
                  }
                  onChoose={() => paste(item, false)}
                />
              ))}
            </ClipboardRowList>
          )}
        </div>
        {current ? (
          <div className="min-h-[0] min-w-[0] flex-1 overflow-y-auto">
            {current.cleaned_html !== undefined && !currentIsHidden ? (
              <iframe
                title="Copied HTML"
                sandbox=""
                srcDoc={previewDocument(current.cleaned_html)}
                className="mx-3 mt-3 h-[112px] w-[calc(100%-1.5rem)] rounded-md border border-line border-solid"
              />
            ) : null}
            <ClipboardPreview
              entryId={current.clipboard_item_id}
              kind={rowKind(current)}
              imageSrc={
                preview?.id === current.clipboard_item_id
                  ? preview.url
                  : undefined
              }
              label={previewLabel(current)}
              text={currentIsImage ? undefined : current.plain_text}
              pinned={current.pinned}
              facts={[
                {
                  term: "Copied on",
                  detail:
                    deviceNames.get(current.source_device_id) ?? "This device",
                },
                {
                  term: "When",
                  detail: whenLabel(current.copied_at, now),
                },
                ...(current.source_app_name !== undefined
                  ? [{ term: "From", detail: current.source_app_name }]
                  : []),
                ...(sizeFact(current) !== undefined
                  ? [{ term: "Size", detail: sizeFact(current) }]
                  : []),
              ]}
              shown={shown}
              onShownChange={setShown}
              note={
                current.local_only
                  ? "Kept on this computer only. It is not synced."
                  : isLink(current.plain_text)
                    ? "Ctrl O opens it in the browser."
                    : undefined
              }
            />
          </div>
        ) : null}
      </div>
      {panel === "actions" && current ? (
        <ActionPanel
          groups={clipboardActionGroups(current)}
          fallback="no-blur"
          focusOnOpen
          data-action-panel=""
          onChoose={(id) => run(id as ClipboardActionId, current)}
          onClose={closePanel}
          className="absolute right-3 bottom-[56px] z-10"
        />
      ) : null}
      {panel === "targets" ? (
        <ActionPanel
          groups={[{ actions: targetActions }]}
          label="Send to a device"
          fallback="no-blur"
          focusOnOpen
          data-action-panel=""
          onChoose={(id) => {
            const target = targets.find((one) => one.device_id === id);
            if (target) sendTo(target);
          }}
          onClose={closePanel}
          className="absolute right-3 bottom-[56px] z-10"
        />
      ) : null}
    </div>
  );
}

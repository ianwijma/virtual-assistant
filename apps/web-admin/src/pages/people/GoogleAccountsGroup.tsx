import type { Bridge, Envelope, GoogleAccounts } from "@heem/bridge";
import { GoogleCodeBox, OPEN_GOOGLE, useGoogleCode } from "@heem/screens";
import { Banner, Button, Row, SettingsGroup, SettingsLine } from "@heem/ui";
import { useEffect, useState } from "react";
import { refusalLine } from "../member/memberCalls";

function accountsOf(answer: Envelope): GoogleAccounts {
  if (answer.type === "google_accounts.list") {
    return answer.body as GoogleAccounts;
  }
  throw new Error(refusalLine(answer) ?? "The server gave no answer to this.");
}

/**
 * The Google accounts that sign the signed-in person in, on their own page.
 * Nothing shows while no admin has set Google up and nothing is linked.
 */
export function GoogleAccountsGroup({ bridge }: { bridge: Bridge }) {
  const [linked, setLinked] = useState<GoogleAccounts>();
  const [problem, setProblem] = useState("");
  const [removing, setRemoving] = useState("");
  const link = useGoogleCode(bridge, "link", (body) =>
    setLinked(body as GoogleAccounts),
  );

  useEffect(() => {
    let current = true;
    bridge
      .request("google_accounts.read", {})
      .then(accountsOf)
      .then(
        (found) => current && setLinked(found),
        // The rest of the page does not need this group.
        () => undefined,
      );
    return () => {
      current = false;
    };
  }, [bridge]);

  const unlink = async (google_account_id: string) => {
    setRemoving(google_account_id);
    setProblem("");
    try {
      setLinked(
        accountsOf(
          await bridge.request("google_accounts.unlink", { google_account_id }),
        ),
      );
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
    } finally {
      setRemoving("");
    }
  };

  const accounts = linked?.accounts ?? [];
  if (!linked?.is_set_up && accounts.length === 0) return null;
  const { code } = link;
  return (
    <SettingsGroup
      heading="Google accounts"
      sentence="Link a Google account to sign in to Heem with it. One with the Gmail address you use here works already."
    >
      {accounts.map((account) => (
        <Row
          key={account.google_account_id}
          title={account.account_email}
          description={`Linked on ${new Date(account.linked_at).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" })}`}
          end={
            <Button
              size="small"
              waiting={removing === account.google_account_id}
              aria-label={`Remove ${account.account_email}`}
              onClick={() => void unlink(account.google_account_id)}
            >
              Remove
            </Button>
          }
        />
      ))}
      {linked?.is_set_up ? (
        <SettingsLine>
          {code ? (
            <>
              <span className="type-body">
                Type this code on Google's page, here or on another device. Then
                come back.
              </span>
              <GoogleCodeBox code={code} />
              <div className="flex flex-wrap gap-2">
                <Button
                  kind="primary"
                  onClick={() =>
                    window.open(code.verification_url, "_blank", "noopener")
                  }
                >
                  {OPEN_GOOGLE}
                </Button>
                <Button onClick={link.stop}>Cancel</Button>
              </div>
            </>
          ) : (
            <Button
              className="self-start"
              waiting={link.isStarting}
              onClick={() => void link.start()}
            >
              Link a Google account
            </Button>
          )}
        </SettingsLine>
      ) : null}
      {problem || link.problem ? (
        <SettingsLine>
          <Banner kind="error">{problem || link.problem}</Banner>
        </SettingsLine>
      ) : null}
    </SettingsGroup>
  );
}

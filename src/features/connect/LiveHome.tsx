import "./connect.css";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import type { ServiceSummary } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { Notice } from "../../components/Notice.tsx";
import { type HomeState, useHome } from "../../hooks/useHome.ts";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech, withNames } from "../../i18n/texts.ts";
import { Frame } from "../../screens/Frame.tsx";
import { Home } from "../../screens/Home.tsx";

interface LiveHomeProps {
  focusMain: () => void;
  service: ServiceSummary;
  tools: ReactNode;
  notices: ReactNode;
}

/** The map says when somebody last looked. Between two pictures that moment moves away. */
function aged(snapshot: HomeSnapshot, ageMs: number): HomeSnapshot {
  const { monitor } = snapshot;
  if (monitor.lastCheckedAt === null) return snapshot;
  return { ...snapshot, monitor: { ...monitor, lastCheckedAt: new Date(Date.parse(monitor.lastCheckedAt) - ageMs).toISOString() } };
}

type Page = "map" | "waiting" | "failed" | "late";

/** Reads out that nothing is known any more, and what is known again. While the map stands, it speaks for itself. */
function Spoken({ page, headline }: { page: Page; headline: string }) {
  const { t } = useSpeech();
  const before = useRef(page);
  const [words, setWords] = useState("");
  useEffect(() => {
    if (before.current === page) return;
    before.current = page;
    setWords(page === "map" ? headline : t(`connect.home.${page}`));
  }, [page, headline, t]);
  return <output className="for-ears">{words}</output>;
}

// What an old picture still tells: when somebody last looked, and what was wrong then. That something was fine is not said again.

function LastSeen({ snapshot }: { snapshot: HomeSnapshot }) {
  const { t } = useSpeech();
  const { lastCheckedAt } = snapshot.monitor;
  const checkedSec = lastCheckedAt === null ? null : Math.round((Date.parse(snapshot.asOf) - Date.parse(lastCheckedAt)) / 1000);
  return checkedSec !== null && <p className="connect-body">{t("ui.last_checked", { duration: { type: "duration", value: checkedSec } })}</p>;
}

/** Beside the text, where nothing else is and nothing has to be scrolled */
function WasWrong({ snapshot }: { snapshot: HomeSnapshot }) {
  const speech = useSpeech();
  const { say } = withNames(speech, [...snapshot.groups, ...snapshot.nodes]);
  const wrong = snapshot.findings.filter((one) => one.status === "open" && one.severity !== "info");
  return wrong.length > 0 && (
    <div className="connect-aside">
      <Notice tone="unknown" title={speech.t("connect.home.late_known")}><ul className="connect-spots connect-facts">{wrong.map((one) => <li key={one.id}>{say(one.title)}</li>)}</ul></Notice>
    </div>
  );
}

/** The map of the person's own service. Until the first picture is here, and when no new one comes any more, it says that nothing is known. */
export function LiveHome(props: LiveHomeProps) {
  return <LiveView {...props} state={useHome(props.service.id)} />;
}

/** The same without Rust, so that the preview can show every state */
export function LiveView({ service, tools, notices, focusMain, state: { update, error, isLate, ageMs } }: LiveHomeProps & { state: Omit<HomeState, "askAgain"> }) {
  const { t, say } = useSpeech();
  const snapshot = useMemo(() => update && aged(update.snapshot, ageMs), [update, ageMs]);
  const isKnown = snapshot !== null && !isLate;
  // The map and the page that waits are two screens: what had the focus is gone with the one before.
  useRescueFocus(isKnown, focusMain);
  useRescueFocus(!isKnown, focusMain);
  const told = <>{update?.hasUnreadable && <Notice tone="unknown" title={t("connect.home.unreadable")}><p>{t("connect.home.unreadable_body")}</p></Notice>}{notices}</>;
  const without = isLate ? "late" : error ? "failed" : "waiting";
  return (
    <>
      <Spoken page={isKnown ? "map" : without} headline={snapshot ? say(snapshot.headline.message) : ""} />
      {isKnown ? <Home serviceId={service.id} snapshot={snapshot} name={service.name} tools={tools} notices={told} /> : (
        <div className="own-unknown">
          <Frame tone="unknown" headline={t(`connect.home.${without}`)} detail={t(`connect.home.${without}_body`)} tools={tools} aside={snapshot && <WasWrong snapshot={snapshot} />}>
            {snapshot && <LastSeen snapshot={snapshot} />}
            <div className="notices" aria-live="polite">{error && error.code !== "not_found" && <Notice tone="unknown" title={say(error.message)} />}{told}</div>
          </Frame>
        </div>
      )}
    </>
  );
}

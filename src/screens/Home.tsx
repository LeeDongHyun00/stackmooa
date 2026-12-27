// First, so that the parts can win over the frame.
import "./home.css";
import { type KeyboardEvent, type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import type { HomeSnapshot, TimelineEntry } from "../../docs/stage1/contracts/screen.ts";
import { DemoBadge } from "../components/DemoBadge.tsx";
import { Symbol } from "../design/Logo.tsx";
import { AiPreviewDialog } from "../features/ai/AiPreviewDialog.tsx";
import { AskContext, type Asking } from "../features/ai/asking.ts";
import { FlowMap } from "../features/flow/FlowMap.tsx";
import { FlowTable } from "../features/flow/FlowTable.tsx";
import { Band } from "../features/lead/Band.tsx";
import { isSame, keyOfOpened, type Opened } from "../features/sheet/opened.ts";
import { GroupSheet, GuideSheet, MonitorSheet, placeOfEvent, ProblemsSheet, RoadSheet, TodaySheet } from "../features/sheet/OtherSheets.tsx";
import { PlaceSheet } from "../features/sheet/PlaceSheet.tsx";
import { LastChecked } from "../features/today/LastChecked.tsx";
import { Today } from "../features/today/Today.tsx";
import { useSize } from "../hooks/useSize.ts";
import { useStill } from "../hooks/useStill.ts";
import { SpeechContext, useSpeech, withNames } from "../i18n/texts.ts";
import { call } from "../ipc/client.ts";
import { hasOwnFrame } from "../ipc/window.ts";
import { Announcer } from "./Announcer.tsx";
import { type OpenedControl, useOpened } from "./useOpened.ts";

const FIRST = { width: 1280, height: 800 };
const FIRST_STAGE = { width: 1280, height: 528 };

interface HomeProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  /** What the service is called. A demo without a name of its own is the shop. */
  name?: string | undefined;
  /** The right end of the header */
  tools?: ReactNode;
  /** What is about the app and not about the service, such as a new version */
  notices?: ReactNode;
}

function OpenedSheet({ serviceId, snapshot, control: { opened, open, close } }: { serviceId: string; snapshot: HomeSnapshot; control: OpenedControl & { opened: Opened } }) {
  const shared = { serviceId, snapshot, onClose: close };
  switch (opened.kind) {
    case "place": return <PlaceSheet {...shared} id={opened.id} />;
    case "road": return <RoadSheet {...shared} id={opened.id} />;
    case "group": return <GroupSheet {...shared} id={opened.id} onOpen={open} />;
    case "guide": return <GuideSheet {...shared} />;
    case "today": return <TodaySheet {...shared} onOpen={open} />;
    case "monitor": return <MonitorSheet {...shared} onOpen={open} />;
    case "problems": return <ProblemsSheet {...shared} />;
  }
}

/** Once the time while the app was off has been read and closed, it need not be told again. */
function useGapSeen(serviceId: string, { monitor: { offGap } }: HomeSnapshot, opened: Opened | null): void {
  const wasOpen = useRef(false);
  const isOpen = opened?.kind === "monitor";
  const isTold = offGap !== null && offGap.backfill !== "running";
  useEffect(() => {
    // Should it fail, the line simply stays and can be read again.
    if (wasOpen.current && !isOpen && isTold) call("off_gap_seen", { serviceId }).catch(() => undefined);
    wasOpen.current = isOpen;
  }, [serviceId, isOpen, isTold]);
}

/** The screen of a watched service: the answer, the map and today. What is opened stands beside the map. */
export function Home({ serviceId, snapshot, name, tools, notices }: HomeProps) {
  const speech = useSpeech();
  const root = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const size = useSize(root, FIRST);
  // Known here, so that the map is laid out only once when it takes the place of the table.
  const room = useSize(stage, FIRST_STAGE);
  const control = useOpened(root, snapshot);
  const { opened, open, toggle, close } = control;
  const [isTable, setIsTable] = useState(false);
  const [asking, setAsking] = useState<Asking | null>(null);
  const { isStill, isStopped, onStop } = useStill();
  const { groups, nodes, headline, findings } = snapshot;
  const named = useMemo(() => withNames(speech, [...groups, ...nodes]), [speech, groups, nodes]);
  const { link } = headline;
  const isAsking = link?.kind === "finding" && findings.some((one) => one.id === link.id && one.startedAt === link.openedAt && one.question !== null && one.status === "open");
  useGapSeen(serviceId, snapshot, opened);
  const isOpen = (target: Opened): boolean => isSame(opened, target);
  const openEvent = (event: TimelineEntry): void => open(placeOfEvent(snapshot, event.target) ?? { kind: "today" });
  const endAsking = (): void => {
    setAsking(null);
    // The button that opened the text may be gone by now.
    if (document.activeElement === document.body) root.current?.querySelector("main")?.focus();
  };
  const onKey = (event: KeyboardEvent): void => {
    if (event.key !== "Escape" || event.defaultPrevented || !opened || (event.target as Element).closest("dialog")) return;
    close();
  };
  return (
    <SpeechContext value={named}>
      <AskContext value={setAsking}>
        {/* The key closes what is open. Nothing here is pressed. */}
        {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions */}
        <div className="home" ref={root} onKeyDown={onKey}>
          <div className="home-frame" data-asking={isAsking} data-open={opened !== null}>
            <header className="appbar" data-own-frame={hasOwnFrame()} data-tauri-drag-region="deep">
              <span className="home-logo"><Symbol /><span className="for-ears">StackMooa</span></span>
              {(name ?? snapshot.mode === "demo") && <b className="home-service">{name ?? named.t("demo.service")}</b>}
              {snapshot.mode === "demo" && <DemoBadge />}
              <LastChecked snapshot={snapshot} isOpen={isOpen({ kind: "monitor" })} onPress={() => toggle({ kind: "monitor" })} />
              <div className="home-tools">{tools}</div>
            </header>
            <main tabIndex={-1}>
              <Announcer snapshot={snapshot} />
              <Band serviceId={serviceId} snapshot={snapshot} onOpen={toggle} size={size} />
              <div className="notices" aria-live="polite">{notices}</div>
              <div className="stage" ref={stage}>{isTable ? <FlowTable snapshot={snapshot} /> : <FlowMap snapshot={snapshot} opened={opened} onOpen={toggle} isStill={isStill} room={room} homeWidth={size.width} />}</div>
              {opened && <OpenedSheet key={keyOfOpened(opened)} serviceId={serviceId} snapshot={snapshot} control={{ ...control, opened }} />}
            </main>
            <Today snapshot={snapshot} onEvent={openEvent} onAll={() => toggle({ kind: "today" })} isGuide={isOpen({ kind: "guide" })} onGuide={() => toggle({ kind: "guide" })} isTable={isTable} onTable={() => setIsTable(!isTable)} isStopped={isStopped} onStop={onStop} />
          </div>
          {asking && <AiPreviewDialog {...asking} mode={snapshot.mode} onClose={endAsking} />}
        </div>
      </AskContext>
    </SpeechContext>
  );
}

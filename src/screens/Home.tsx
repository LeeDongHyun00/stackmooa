import { type ReactNode, useMemo, useState } from "react";
import type { HomeSnapshot, Tone as HeadlineTone } from "../../docs/stage1/contracts/screen.ts";
import { DemoBadge } from "../components/DemoBadge.tsx";
import { Wordmark } from "../design/Logo.tsx";
import type { Tone } from "../design/Mark.tsx";
import { FlowMap } from "../features/flow/FlowMap.tsx";
import { Lead } from "../features/lead/Lead.tsx";
import { NodeDrawer } from "../features/node/NodeDrawer.tsx";
import { LastChecked } from "../features/today/LastChecked.tsx";
import { Today } from "../features/today/Today.tsx";
import { SpeechContext, useSpeech, withNames } from "../i18n/texts.ts";
import { hasOwnFrame } from "../ipc/window.ts";

const FIELDS: Record<HeadlineTone, Tone> = { calm: "ok", change: "info", warning: "warning", critical: "critical", unknown: "unknown", starting: "unknown" };

interface HomeProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  /** 앱 머리의 오른쪽 */
  tools?: ReactNode;
  /** 새 버전처럼 서비스가 아니라 앱에 관한 말. 문장과 카드 아래에 놓인다. */
  notices?: ReactNode;
}

/** 지켜보는 서비스의 화면. 기능들의 자리와 고른 돌만 정하고, 안쪽은 features의 것이 그린다. */
export function Home({ serviceId, snapshot, tools, notices }: HomeProps) {
  const speech = useSpeech();
  const [picked, setPicked] = useState<string | null>(null);
  const { groups, nodes } = snapshot;
  const named = useMemo(() => withNames(speech, [...groups, ...nodes]), [speech, groups, nodes]);
  // 구성이 바뀌어 사라진 돌은 잊는다. 그러지 않으면 돌아왔을 때 카드가 저절로 열린다.
  if (picked !== null && ![...groups, ...nodes].some((one) => one.id === picked)) setPicked(null);
  return (
    <SpeechContext value={named}>
      <div className="frame" data-tone={FIELDS[snapshot.headline.tone]}>
        <header className="appbar" data-own-frame={hasOwnFrame()} data-tauri-drag-region="deep">
          <div className="home-tools">
            <Wordmark />
            {/* On the left, where no drawer covers it: the mark has to be visible at every moment. */}
            {snapshot.mode === "demo" && <DemoBadge />}
            <LastChecked snapshot={snapshot} />
          </div>
          <div className="home-tools">{tools}</div>
        </header>
        <main className="lead" tabIndex={-1}>
          <Lead serviceId={serviceId} snapshot={snapshot} onPick={setPicked} />
          <div className="notices" aria-live="polite">{notices}</div>
        </main>
        <div className="home-flow"><FlowMap snapshot={snapshot} picked={picked} onPick={setPicked} /></div>
        <div className="home-today"><Today snapshot={snapshot} onPick={setPicked} /></div>
      </div>
      {picked !== null && <NodeDrawer key={picked} serviceId={serviceId} snapshot={snapshot} target={picked} onClose={() => setPicked(null)} />}
    </SpeechContext>
  );
}

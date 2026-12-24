import { useState } from "react";
import type { FindingRef } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { AiPreviewDialog } from "../ai/AiPreviewDialog.tsx";
import { StateMark } from "../state/StateMark.tsx";
import { FindingCard, FoldedCard, type HelpKind, ResolvedCard } from "./FindingCard.tsx";
import { keyOf, refOf, sortFindings } from "./findings.ts";
import { kindOf, meaningOf } from "./headline.ts";
import { Parts } from "./Parts.tsx";
import { Shelf } from "./Shelf.tsx";
import { useOpenCard } from "./useOpenCard.ts";
import "./lead.css";

export interface LeadProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  /** 돌의 카드를 연다. */
  onPick: (target: string) => void;
}

/** 카드들이 스스로 말하는 덧붙임. 카드가 문장을 겸할 때는 되풀이하지 않는다. */
const COUNTS = new Set(["headline.more", "headline.todo"]);

/**
 * 문장의 뜻이 바뀔 때만 덧붙임까지 화면 읽기 프로그램에 알린다. 처음 연 화면, 언어, 숫자만 바뀐 것은 알릴 일이 아니다.
 * 그때는 앞에 알린 글을 비운다. 두면 옛 숫자나 다른 언어의 글이 화면 밖에 남는다.
 */
function Announce({ headline }: { headline: HomeSnapshot["headline"] }) {
  const { say } = useSpeech();
  const text = [headline.message, ...(headline.detail ? [headline.detail] : [])].map(say).join(". ");
  const meaning = meaningOf(headline);
  const [seen, setSeen] = useState({ text, meaning, said: "" });
  if (seen.text !== text || seen.meaning !== meaning) setSeen({ text, meaning, said: seen.meaning === meaning ? "" : text });
  // 글이 같아도 위험도가 바뀌면 다시 알리도록 새로 그린다.
  return <output className="lead-hidden"><span key={seen.meaning}>{seen.said}</span></output>;
}

/** 카드가 문장을 겸하지 않을 때의 한 문장(H-1) */
function Sentence({ headline, note }: { headline: HomeSnapshot["headline"]; note: string | null }) {
  const { say } = useSpeech();
  const kind = kindOf(headline);
  return (
    <div className="lead-sentence" data-calm={headline.tone === "calm"}>
      {kind && <StateMark kind={kind} />}
      <h1 className="headline">{say(headline.message)}</h1>
      {note !== null && <p className="headline-detail">{note}</p>}
    </div>
  );
}

/** 한 문장과 문제 카드. 문장과 개수는 화면이 세지 않고 받은 것을 그린다. */
export function Lead({ serviceId, snapshot, onPick }: LeadProps) {
  const { t, say } = useSpeech();
  const { headline, findings } = snapshot;
  const { lead, open, resolved, away } = sortFindings(snapshot);
  const [help, setHelp] = useState<{ kind: HelpKind; key: string; about: FindingRef } | null>(null);
  const cards = useOpenCard(open, lead, help && help.key);
  // 문장이 카드의 제목과 다르면(다시 확인하는 중, 답한 문제) 문장을 따로 적는다.
  const isInCard = lead !== null && lead.title.key === headline.message.key;
  const isRepeated = headline.detail !== null && (isInCard ? COUNTS.has(headline.detail.key) : headline.detail.key === lead?.title.key);
  const detail = headline.detail && !isRepeated ? say(headline.detail) : null;
  const note = detail ?? (headline.tone === "calm" && findings.length === 0 ? t("ui.nothing_to_do") : null);
  return (
    <div className="lead-stack" {...cards.frame}>
      <Announce headline={headline} />
      {!isInCard && <Sentence headline={headline} note={note} />}
      {open.map((finding) => {
        const key = keyOf(finding);
        const isHeadline = isInCard && finding === lead;
        if (key !== cards.shown) return <FoldedCard key={key} finding={finding} isHeadline={isHeadline} onOpen={() => cards.open(key)} />;
        const ask = (kind: HelpKind): void => setHelp({ kind, key, about: refOf(serviceId, finding) });
        return <FindingCard key={key} serviceId={serviceId} snapshot={snapshot} finding={finding} isHeadline={isHeadline} onCollapse={isHeadline ? null : cards.collapse} onHelp={ask} />;
      })}
      {isInCard && detail !== null && <p className="lead-note">{detail}</p>}
      {resolved.map((finding) => <ResolvedCard key={keyOf(finding)} finding={finding} />)}
      <Shelf serviceId={serviceId} findings={away} />
      {cards.shown === null && <Parts snapshot={snapshot} onPick={onPick} />}
      {help && <AiPreviewDialog kind={help.kind} mode={snapshot.mode} about={help.about} onClose={() => setHelp(null)} />}
    </div>
  );
}

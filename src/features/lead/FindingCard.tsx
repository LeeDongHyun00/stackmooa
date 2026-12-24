import type { Finding, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { StateMark } from "../state/StateMark.tsx";
import { Evidence } from "./Evidence.tsx";
import { canFold, isOfficial, keyOf, refOf } from "./findings.ts";
import { MinuteBars } from "./MinuteBars.tsx";
import { Problem } from "./Problem.tsx";
import { Question } from "./Question.tsx";
import { type Command, useCommand } from "./useCommand.ts";

const DAY_SEC = 86_400;

const toneOf = ({ severity, unconfirmedSince }: Finding) => (unconfirmedSince === null ? severity : "unknown");

export function Chevron({ isUp = false }: { isUp?: boolean }) {
  return <svg className="lead-chevron" viewBox="0 0 16 16" aria-hidden="true"><path d={isUp ? "m4 10 4-4 4 4" : "m4 6 4 4 4-4"} /></svg>;
}

/** 언제부터인가. 하루가 넘으면 시각만으로는 어느 날인지 알 수 없다. */
function Since({ startedAt, asOf }: { startedAt: string; asOf: string }) {
  const { t } = useSpeech();
  const seconds = (Date.parse(asOf) - Date.parse(startedAt)) / 1000;
  return (
    <time className="soft" dateTime={startedAt}>
      {seconds < DAY_SEC ? t("card.since", { time: { type: "time", value: startedAt } }) : t("card.since_long", { duration: { type: "duration", value: seconds } })}
    </time>
  );
}

/** "위험" 옆에 "미리 챙길 일"을 적으면 급한 정도가 둘인 것처럼 읽힌다. */
const isAdvance = ({ nature, severity }: Finding): boolean => nature === "preventive" && severity !== "critical";

interface CardProps {
  finding: Finding;
  /** 카드의 제목이 화면의 한 문장을 겸한다(H-1). */
  isHeadline: boolean;
}

interface FoldedCardProps extends CardProps {
  onOpen: () => void;
}

/** 접힌 카드. 누르면 펼쳐지고, 펼쳐져 있던 것은 접힌다. */
export function FoldedCard({ finding, isHeadline, onOpen }: FoldedCardProps) {
  const { t, say } = useSpeech();
  const Heading = isHeadline ? "h1" : "h2";
  const kind = [t(`severity.${finding.severity}`), ...(isAdvance(finding) ? [t("nature.preventive")] : []), ...(finding.unconfirmedSince === null ? [] : [t("card.unconfirmed")])].join(", ");
  return (
    <div className="lead-folded" data-tone={toneOf(finding)} data-finding={keyOf(finding)}>
      <Heading>
        <button type="button" aria-expanded={false} onClick={onOpen}>
          <StateMark kind={toneOf(finding)} />
          <span><span className="lead-hidden">{kind}. </span>{say(finding.title)}</span>
          {finding.confidence === "suspected" && <span className="lead-suspected">{t("confidence.suspected")}</span>}
          <Chevron />
        </button>
      </Heading>
    </div>
  );
}

/** 카드의 맨 윗줄: 위험도와 때, 카드를 다루는 단추 */
function Top({ finding, asOf, command, onFold, onCollapse }: { finding: Finding; asOf: string; command: Command; onFold: () => void; onCollapse: (() => void) | null }) {
  const { t } = useSpeech();
  return (
    <div className="lead-top">
      <span className="lead-severity"><StateMark kind={toneOf(finding)} />{t(`severity.${finding.severity}`)}</span>
      {finding.confidence === "suspected" && <span className="lead-suspected">{t("confidence.suspected")}</span>}
      {isAdvance(finding) && <span className="soft">{t("nature.preventive")}</span>}
      {/* 미리 챙길 일은 앱이 처음 본 때밖에 모른다. 그때부터 그랬다고 하지 않는다. */}
      {finding.nature !== "preventive" && <Since startedAt={finding.startedAt} asOf={asOf} />}
      <span className="lead-controls">
        {canFold(finding) && <button type="button" className="lead-text-button" aria-disabled={command.isBusy} onClick={onFold}>{t("action.fold")}</button>}
        {onCollapse && <button type="button" className="lead-collapse" aria-label={t("action.collapse")} title={t("action.collapse")} onClick={onCollapse}><Chevron isUp /></button>}
      </span>
    </div>
  );
}

export type HelpKind = "ask" | "copy";

/** 다음에 누를 것. 앱은 해결 방법을 말하지 않고 물어볼 곳만 연다. */
function Help({ finding, onHelp }: { finding: Finding; onHelp: (kind: HelpKind) => void }) {
  const { t, say } = useSpeech();
  const command = useCommand();
  const [doc] = finding.docs;
  // 묻는 카드에서는 답이 먼저다. 의도하지 않았거나 모르겠다고 답해야 도움이 필요하다.
  const isFirst = !finding.question || finding.question.subjects.some((one) => one.answer === "not_intended" || one.answer === "unsure");
  return (
    <>
      <div className="lead-help">
        <button type="button" className={isFirst ? "button main" : "button"} onClick={() => onHelp("ask")}>{t("action.ask_ai")}</button>
        <button type="button" className="button" onClick={() => onHelp("copy")}>{t("action.copy_for_ai")}</button>
        {doc && <button type="button" className="button lead-docs" title={say({ key: doc.labelKey })} aria-disabled={command.isBusy} onClick={() => command.run(() => call("link_open", { url: doc.url }))}>{t("action.open_docs")}</button>}
      </div>
      <Problem error={command.error} />
    </>
  );
}

interface FindingCardProps extends CardProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  /** 줄일 수 없는 카드는 null */
  onCollapse: (() => void) | null;
  onHelp: (kind: HelpKind) => void;
}

/** 펼친 카드. 위험도와 때 → 무엇 → 영향 → 근거나 질문 → 다음에 누를 것 */
export function FindingCard({ serviceId, snapshot, finding, isHeadline, onCollapse, onHelp }: FindingCardProps) {
  const { t, say } = useSpeech();
  const command = useCommand();
  const Heading = isHeadline ? "h1" : "h2";
  const fold = (): void => command.run(() => call("finding_fold", { ...refOf(serviceId, finding), folded: true }));
  return (
    <article className="lead-card" data-tone={toneOf(finding)} data-finding={keyOf(finding)} tabIndex={-1} aria-label={say(finding.title)}>
      <Top finding={finding} asOf={snapshot.asOf} command={command} onFold={fold} onCollapse={onCollapse} />
      <Problem error={command.error} />
      <Heading className={isHeadline ? "headline" : "title"}>{say(finding.title)}</Heading>
      {finding.unconfirmedSince !== null && <p className="lead-note">{t("card.unconfirmed")}</p>}
      <p className="lead-impact">{say(finding.impact)}</p>
      {finding.question ? <Question serviceId={serviceId} finding={finding} /> : (
        <>
          <Evidence finding={finding} />
          <MinuteBars serviceId={serviceId} finding={finding} snapshot={snapshot} />
          {isOfficial(finding) && <p className="lead-note">{t("ui.official_result")}</p>}
        </>
      )}
      <Help finding={finding} onHelp={onHelp} />
    </article>
  );
}

/** 끝난 문제. 정상으로 돌아온 것을 확인하지 못했으면 그렇게 말하지 않는다. */
export function ResolvedCard({ finding: { title, recovery, startedAt, resolvedAt } }: { finding: Finding }) {
  const { t, say, show } = useSpeech();
  const times = [startedAt, ...(resolvedAt === null ? [] : [resolvedAt])].map((value) => show({ type: "time", value }));
  return (
    <div className="lead-resolved" data-tone={recovery ? "ok" : "unknown"}>
      <StateMark kind={recovery ? "ok" : "closed"} />
      <h2>{recovery ? say(recovery) : t("event.finding.closed", { title: { type: "text", value: say(title) } })}</h2>
      <p className="small soft">{times.join(" – ")}</p>
    </div>
  );
}

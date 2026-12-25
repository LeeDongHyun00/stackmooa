import type { Finding, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { Actions } from "../lead/Actions.tsx";
import { problemContent } from "../lead/answer.ts";
import { Meta } from "../lead/Band.tsx";
import { Intended, Question } from "../lead/Question.tsx";

interface ToldProps { serviceId: string; snapshot: HomeSnapshot; finding: Finding }

/** A problem in full: everything that the answer says, and what had no room there. */
export function Told({ serviceId, snapshot, finding }: ToldProps) {
  const speech = useSpeech();
  const problem = problemContent(snapshot, finding, speech);
  const { number, much, harm, title, doubts } = problem;
  return (
    <section className="told" data-tone={finding.severity}>
      <Meta problem={{ ...problem, doubts: [] }} />
      <h3>{title}</h3>
      {number && <div className="its-number" data-tone={finding.severity}><strong>{number.value}</strong><span>{number.label}<br />{number.counts ?? (number.compare && `${number.compare.label} ${number.compare.value}`)}</span></div>}
      {number?.counts && number.compare && <p>{number.compare.label}: {number.compare.value}</p>}
      <p>{much} {harm}</p>
      {much && speech.say(finding.impact) !== harm && <p>{speech.say(finding.impact)}</p>}
      {doubts.map((one) => <p key={one}>{one}</p>)}
      <Question serviceId={serviceId} finding={finding} />
      <Intended serviceId={serviceId} finding={finding} />
      <Actions serviceId={serviceId} snapshot={snapshot} finding={finding} />
    </section>
  );
}

/** Put away, or answered as intended. It can be brought back. */
export function Away({ serviceId, snapshot, findings }: Omit<ToldProps, "finding"> & { findings: Finding[] }) {
  const { t, say } = useSpeech();
  if (findings.length === 0) return null;
  return (
    <details className="away">
      <summary>{t("ui.put_away", { count: { type: "count", value: findings.length } })}</summary>
      {findings.map((one) => (
        <section key={`${one.id} ${one.startedAt}`} className="told"><h3>{say(one.title)}</h3><Intended serviceId={serviceId} finding={one} />{one.status === "open" && <Actions serviceId={serviceId} snapshot={snapshot} finding={one} />}</section>
      ))}
    </details>
  );
}

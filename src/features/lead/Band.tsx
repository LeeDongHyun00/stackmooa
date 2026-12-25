import { useMemo, useRef } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import type { Size } from "../../hooks/useSize.ts";
import { useSpeech } from "../../i18n/texts.ts";
import type { Opened } from "../sheet/opened.ts";
import { Icon } from "../sheet/Icon.tsx";
import { StateMark } from "../state/StateMark.tsx";
import { Actions } from "./Actions.tsx";
import { type AnswerContent, answerOf, type NumberContent, type ProblemContent } from "./answer.ts";
import { HourChart, MinuteBars } from "./Charts.tsx";
import { keyOf } from "./findings.ts";
import { useFit } from "./fit.ts";
import { Question } from "./Question.tsx";
import "./lead.css";

/** Fields at the right end. What is more stands behind the last one. */
const MOST_BESIDE = 3;

export function Meta({ problem: { mark, tone, word, since, doubts } }: { problem: ProblemContent }) {
  return (
    <p className="meta">
      <StateMark mark={mark} tone={tone} /><b>{word}</b><span className="since">{since}</span>
      {doubts.map((one) => <span key={one} className="doubt">{one}</span>)}
    </p>
  );
}

function Proof({ number: { label, value, compare } }: { number: NumberContent }) {
  return <div className="proof"><span className="label">{label}</span><strong>{value}</strong>{compare && <span className="label">{compare.label} <b>{compare.value}</b></span>}</div>;
}

interface BandProps { serviceId: string; snapshot: HomeSnapshot; onOpen: (target: Opened) => void; size: Size }

/** Where a problem stands in full: at its first place, or at the provider when all of it is meant. */
export function placeOfProblem({ nodes, groups }: HomeSnapshot, { finding: { targets } }: ProblemContent): Opened {
  const place = targets.find((id) => nodes.some((one) => one.id === id && one.kind !== "client" && one.presence !== "absent"));
  if (place) return { kind: "place", id: place };
  const group = targets.find((id) => groups.some((one) => one.id === id));
  return group ? { kind: "group", id: group } : { kind: "today" };
}

function First({ problem, answer, serviceId, snapshot, onOpen }: Omit<BandProps, "size"> & { problem: ProblemContent; answer: AnswerContent }) {
  const { finding, much, harm, number } = problem;
  return (
    <section className="answer" data-tone={finding.severity} data-asks={finding.question !== null}>
      <div className="answer-title"><Meta problem={problem} /><h1>{answer.title}</h1></div>
      <div className="answer-what">
        <p className="impact">{much && <span className="much">{much} </span>}<span className="harm">{harm}</span></p>
        {answer.second.map((one) => <p key={one} className="impact">{one}</p>)}
        {answer.works && <p className="works"><StateMark mark="ok" size={15} /><span>{answer.works}</span></p>}
        <Actions serviceId={serviceId} snapshot={snapshot} finding={finding} onMore={() => onOpen(placeOfProblem(snapshot, problem))} />
      </div>
      {finding.question
        ? <Question key={keyOf(finding)} serviceId={serviceId} finding={finding} isShort />
        : <div className="numbers">{number && <Proof number={number} />}<MinuteBars key={keyOf(finding)} serviceId={serviceId} finding={finding} snapshot={snapshot} /></div>}
    </section>
  );
}

function Says({ answer: { tone, mark, title, second, hour, others }, onOpen }: { answer: AnswerContent; onOpen: BandProps["onOpen"] }) {
  const { t } = useSpeech();
  const open = (): void => { if (hour) onOpen({ kind: "place", id: hour.place }); };
  return (
    <section className="answer says" data-tone={tone}>
      <div className="claim">
        <h1>{mark && <StateMark mark={mark} label={mark === "ok" ? t("health.ok") : t(mark === "undecided" ? "card.undecided" : mark === "unknown" ? "health.unknown" : `health.${mark === "exposed" ? "critical" : mark}`)} />}<span>{title}</span></h1>
        {second.map((one) => <p key={one} className="second-line">{one}</p>)}
        {hour && others.length === 0 && <button type="button" className="hour-line" data-focus="hour line" onClick={open}>{hour.line}</button>}
      </div>
      {hour && others.length === 0 && <button type="button" className="hour-proof" data-focus="hour" onClick={open}><HourChart hour={hour} /></button>}
    </section>
  );
}

function Beside({ snapshot, others, onOpen }: { snapshot: HomeSnapshot; others: ProblemContent[]; onOpen: BandProps["onOpen"] }) {
  const { t } = useSpeech();
  const shown = others.length > MOST_BESIDE ? others.slice(0, MOST_BESIDE - 1) : others;
  const rest = others.slice(shown.length);
  return (
    <div className="beside" data-count={shown.length + (rest.length > 0 ? 1 : 0)}>
      {shown.map((one) => (
        <button key={keyOf(one.finding)} type="button" className="beside-field" data-focus={`problem ${keyOf(one.finding)}`} data-tone={one.finding.severity} onClick={() => onOpen(placeOfProblem(snapshot, one))}><Meta problem={{ ...one, doubts: [] }} /><strong>{one.title}</strong><Icon name="right" /></button>
      ))}
      {rest.length > 0 && (
        <button type="button" className="beside-field" data-focus="more problems" data-tone={rest.some((one) => one.finding.severity === "critical") ? "critical" : "warning"} onClick={() => onOpen({ kind: "problems" })}><strong>{t("home.more_problems", { count: { type: "count", value: rest.length } })}</strong><Icon name="right" /></button>
      )}
    </div>
  );
}

/** The answer in one sentence and one colour. With problems, each has a field of its own. */
export function Band({ serviceId, snapshot, onOpen, size }: BandProps) {
  const speech = useSpeech();
  const band = useRef<HTMLDivElement>(null);
  const answer = useMemo(() => answerOf(snapshot, speech), [snapshot, speech]);
  const { lead, others, tone } = answer;
  useFit(band, answer, size);
  return (
    <div ref={band} className="band" data-tone={lead ? lead.finding.severity : tone} data-shared={others.length > 0}>
      {lead ? <First problem={lead} answer={answer} serviceId={serviceId} snapshot={snapshot} onOpen={onOpen} /> : <Says answer={answer} onOpen={onOpen} />}
      {others.length > 0 && <Beside snapshot={snapshot} others={others} onOpen={onOpen} />}
    </div>
  );
}

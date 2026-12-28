import type { ReactNode } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { type SignKind, signShapes } from "../flow/signs.ts";
import type { MarkKind } from "../state/placeState.ts";
import { StateMark } from "../state/StateMark.tsx";

type Tick = "quiet" | "more" | "failed" | "gap" | "deploy" | "none";
const TICKS: [Tick, TextKey][] = [["more", "guide.tick"], ["quiet", "guide.tick_quiet"], ["failed", "guide.tick_failed"], ["gap", "guide.tick_gap"], ["deploy", "guide.tick_deploy"], ["none", "guide.tick_none"]];
const ROADS: [SignKind | "none" | "unsure", TextKey][] = [["ok", "home.guide_answer"], ["failing", "home.guide_failed"], ["slow", "home.guide_slow"], ["lasting", "home.guide_open"], ["none", "guide.no_arrows"], ["unknown", "home.guide_unknown"], ["unsure", "home.guide_maybe"]];
const MARKS: [MarkKind, TextKey][] = [["ok", "guide.ok"], ["critical", "guide.critical"], ["exposed", "guide.exposed"], ["warning", "guide.warning"], ["undecided", "guide.undecided"], ["unknown", "guide.unknown"]];
const AT = [4, 14, 24, 34, 44, 54];

/** Six minutes of a ring, laid flat */
function TickSample({ kind }: { kind: Tick }) {
  const tick = (x: number, i: number): ReactNode => {
    if (kind === "quiet" && i !== 1 && i !== 4) return <path key={x} data-look="dot" d={`M${x} 16h.01`} />;
    if (kind === "gap" && i > 1 && i < 5) return <rect key={x} data-look="gap" x={x - 2} y={8} width={4} height={16} rx={1} />;
    const isLong = kind === "more" && (i === 3 || i === 4);
    const isFailed = kind === "failed" && (i === 2 || i === 3);
    return <g key={x}><path d={`M${x} ${isLong ? 3 : isFailed ? 15 : 9}V24`} />{isFailed && <path data-look="failed" d={`M${x} 3V11`} />}</g>;
  };
  return (
    <svg className="nw-sample" viewBox="0 0 58 30" aria-hidden="true">
      {kind === "none" ? <path data-look="rim" d="M4 16H54" /> : AT.map(tick)}
      {kind === "deploy" && <path data-look="deploy" d="M29 25l3.5 5h-7z" />}
    </svg>
  );
}

const RoadSample = ({ kind }: { kind: (typeof ROADS)[number][0] }) => (
  <svg className="nw-sample" viewBox="-32 -14 64 28" aria-hidden="true">
    {(kind === "none" || kind === "unsure") && <path data-look={kind} d="M-28 -9H28M-28 9H28" />}
    {kind !== "none" && kind !== "unsure" && signShapes(kind, 52).map(({ role, d }) => <path key={d} data-role={role} data-sign={kind} d={d} />)}
  </svg>
);

function List({ title, rows }: { title: string; rows: [key: string, picture: ReactNode, text: string][] }) {
  return <section><h2>{title}</h2><ul>{rows.map(([key, picture, text]) => <li key={key}><span>{picture}</span>{text}</li>)}</ul></section>;
}

/** How to read the picture: the rings, the roads, the marks, and what every place does */
export function GuidePage({ snapshot }: { snapshot: HomeSnapshot }) {
  const { t, nameOf } = useSpeech();
  const places = snapshot.nodes.filter((one) => one.presence !== "absent");
  return (
    <div className="nw-page">
      <h1 tabIndex={-1}>{t("ui.legend")}</h1>
      <p className="nw-lead">{t("guide.lead")}</p>
      <div className="nw-guide">
        <List title={t("guide.rings")} rows={TICKS.map(([kind, words]) => [kind, <TickSample key={kind} kind={kind} />, t(words)])} />
        <List title={t("guide.roads")} rows={ROADS.map(([kind, words]) => [kind, <RoadSample key={kind} kind={kind} />, t(words)])} />
        <List title={t("guide.marks")} rows={MARKS.map(([mark, words]) => [mark, <StateMark key={mark} mark={mark} size={26} />, t(words)])} />
        <section><h2>{t("guide.places")}</h2><dl>{places.map(({ id, kind }) => <div key={id}><dt>{nameOf(id)}</dt><dd>{t(`node_hint.${kind}` as TextKey)}</dd></div>)}</dl></section>
      </div>
    </div>
  );
}

import { Fragment } from "react";
import { useSpeech } from "../../i18n/texts.ts";
import type { Section } from "./content.ts";
import { Time } from "./Time.tsx";
import { TrendGraph } from "./TrendGraph.tsx";
import type { GraphContent, TrendContent } from "./trendContent.ts";

function Graph({ graph: { values, view, label, top, from, to, step } }: { graph: GraphContent }) {
  return (
    <div className="node-plot">
      <TrendGraph values={values} view={view} label={label} />
      <span className="node-scale" aria-hidden="true"><span>{top}</span><span>0</span></span>
      <span className="node-axis" aria-hidden="true"><span>{from}</span><span>{to}</span></span>
      <span className="node-steps">{step}</span>
    </div>
  );
}

function Row({ trend: { metric, name, isEstimated, isUnread, value, period, usual, growth, graph }, isFirst }: { trend: TrendContent; isFirst: boolean }) {
  const { t } = useSpeech();
  // 0뿐인 그림을 넓게 그리면 빈자리만 커진다.
  const isWide = isFirst && graph !== null && graph.view.high !== 0;
  return (
    <li className="node-trend" data-metric={metric} data-wide={isWide}>
      <div className="node-reading">
        <h4>{name}{isEstimated && <span className="soft"> ({t("ui.estimated")})</span>}</h4>
        <p className="node-value" data-unread={isUnread}>{value}</p>
        <p className="small soft">{period.map((note, i) => <Fragment key={i}>{i > 0 && " · "}{typeof note === "string" ? note : <Time stamp={note} />}</Fragment>)}</p>
        {usual && <p className="node-usual small soft">{usual}</p>}
        {growth && <p className="small soft">{growth}</p>}
      </div>
      {graph && <Graph graph={graph} />}
    </li>
  );
}

/** 이곳의 값이 어떻게 움직였는지. 첫째 값을 넓게 그린다. */
export function Trends({ section: { gapNote, rows } }: { section: Extract<Section, { type: "trends" }> }) {
  const { t } = useSpeech();
  return (
    <section className="node-section">
      <h3>{t("node_card.trends")}</h3>
      {gapNote && <p className="node-gap-note small soft">{gapNote}</p>}
      <ul className="node-trends">{rows.map((one, i) => <Row key={one.metric} trend={one} isFirst={i === 0} />)}</ul>
    </section>
  );
}

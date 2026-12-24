import { useSpeech } from "../../i18n/texts.ts";
import { StateMark } from "../state/StateMark.tsx";
import type { ProblemContent } from "./content.ts";
import { Time } from "./Time.tsx";

/** 무슨 영향이 있고 언제부터인지 */
export function AboutProblem({ problem: { impact, since, unconfirmed } }: { problem: ProblemContent }) {
  return (
    <>
      <p className="small">{impact}</p>
      {since && <p className="small soft"><Time stamp={since} /></p>}
      {unconfirmed && <p className="small">{unconfirmed}</p>}
    </>
  );
}

export function Problems({ problems }: { problems: ProblemContent[] }) {
  const { t } = useSpeech();
  if (problems.length === 0) return null;
  return (
    <section className="node-section">
      <h3>{t("node_card.problems")}</h3>
      <ul className="node-problems">
        {problems.map((one) => (
          <li key={one.key} data-tone={one.tone}>
            <StateMark kind={one.tone === "away" ? "closed" : one.tone} />
            <div>
              <p><b>{one.title}</b></p>
              <p className="small soft">{one.kind}</p>
              <AboutProblem problem={one} />
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}

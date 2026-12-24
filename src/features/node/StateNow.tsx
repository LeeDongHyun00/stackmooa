import { Puck } from "../../design/Puck.tsx";
import { StateMark } from "../state/StateMark.tsx";
import type { NowContent } from "./content.ts";
import { AboutProblem } from "./Problems.tsx";

/** 카드의 첫눈. 표시가 없는 곳은 값이 제목이고, 상태의 말은 그 아래에 온다. */
export function StateNow({ now: { kind, mark, word, summary, reason, cause, hint } }: { now: NowContent }) {
  return (
    <div className="node-now" data-tone={mark ?? "none"} data-health={mark ?? "none"}>
      {kind && <Puck kind={kind} />}
      <div>
        {mark && <p className="node-verdict node-title"><StateMark kind={mark} /><b>{word}</b></p>}
        {summary && <p className={mark ? "node-summary" : "node-summary node-title"}>{summary}</p>}
        {!mark && word && <p className="node-verdict small"><b>{word}</b></p>}
        {reason && <p className="small">{reason}</p>}
        {cause && <AboutProblem problem={cause} />}
        {hint && <p className="small soft">{hint}</p>}
      </div>
    </div>
  );
}

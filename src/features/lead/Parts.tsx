import type { HomeSnapshot, TargetState } from "../../../docs/stage1/contracts/screen.ts";
import { type Speech, useSpeech } from "../../i18n/texts.ts";
import { type StateKind, StateMark } from "./StateMark.tsx";

/** 값만 적은 글. 여기에 없는 정보에는 실패가 적혀 있을 수 있어 표시를 붙인다. */
const PLAIN = new Set(["summary.requests", "summary.few", "summary.quiet", "summary.site", "summary.probe_only", "summary.database", "summary.group"]);
const isPlain = ({ health, summary }: TargetState): boolean => health === "ok" || (health === "info" && PLAIN.has(summary.key));

/** 눈에 띄어야 하는 곳의 표시. 정상 표시는 붙이지 않는다. */
function markOf(state: TargetState): StateKind | null {
  if (state.health === "warning" || state.health === "critical") return state.health;
  if (state.verdict === "insufficient" || state.verdict === "learning") return "undecided";
  if (state.verdict === "unavailable" || state.health === "unknown") return "unknown";
  return isPlain(state) ? null : "info";
}

function wordOf(state: TargetState, { t, say }: Speech): string {
  const mark = markOf(state);
  if (mark === "undecided") return t(`verdict.${state.verdict}`);
  if (mark === "unknown") return t("health.unknown");
  if (mark !== null) return t(`health.${state.health}`);
  // 판단할 규칙이 없는 곳은 정상이라고 하지 않는다.
  return state.verdict === "clear" ? t("health.ok") : say({ key: state.reason ? `reason.${state.reason}` : `verdict.${state.verdict}` });
}

interface PartsProps {
  snapshot: HomeSnapshot;
  onPick: (target: string) => void;
}

/** 펼친 카드가 없을 때 기둥을 채우는 목록. 누르면 그 돌의 카드가 열린다. */
export function Parts({ snapshot: { nodes, states }, onPick }: PartsProps) {
  const speech = useSpeech();
  const { t, say, nameOf } = speech;
  const places = new Set(nodes.filter((one) => one.kind !== "client").map((one) => one.id));
  const parts = states.filter((one) => places.has(one.target)).toSorted((a, b) => Number(markOf(b) !== null) - Number(markOf(a) !== null));
  return (
    <ul className="lead-parts" aria-label={t("ui.parts")}>
      {parts.map((state) => {
        const mark = markOf(state);
        return (
          <li key={state.target}>
            <button type="button" onClick={() => onPick(state.target)}>
              {/* 상태를 먼저 읽는다. 표시가 없는 곳은 보이는 글에 상태가 따로 없다. */}
              <span className="lead-hidden">{wordOf(state, speech)}. </span>
              <b>{nameOf(state.target)}</b>
              <span className="small soft">{mark && <StateMark kind={mark} />}{say(state.summary)}</span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}

import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { Puck } from "../../design/Puck.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { placeState } from "../state/placeState.ts";
import { StateMark } from "../state/StateMark.tsx";
import { Chevron } from "./FindingCard.tsx";

interface PartsProps {
  snapshot: HomeSnapshot;
  onPick: (target: string) => void;
}

/** 펼친 카드가 없을 때 기둥을 채우는 목록. 누르면 그 돌의 카드가 열린다. */
export function Parts({ snapshot: { nodes, states }, onPick }: PartsProps) {
  const { t, say, nameOf } = useSpeech();
  const kinds = new Map(nodes.filter((one) => one.kind !== "client").map((one) => [one.id, one.kind]));
  const parts = states.filter((one) => kinds.has(one.target)).map((one) => ({ ...one, kind: kinds.get(one.target)!, ...placeState(kinds.get(one.target), one) }))
    .toSorted((a, b) => Number(b.mark !== null) - Number(a.mark !== null));
  return (
    <ul className="lead-parts" aria-label={t("ui.parts")}>
      {parts.map(({ target, kind, summary, mark, word }) => (
        <li key={target}>
          <button type="button" data-health={mark ?? "ok"} onClick={() => onPick(target)}>
            {/* 상태를 먼저 읽는다. 표시가 없는 곳은 보이는 글에 상태가 따로 없다. */}
            {word && <span className="lead-hidden">{t(word)}. </span>}
            <Puck kind={kind} />
            <span className="lead-part-text"><b>{nameOf(target)}</b><span className="small soft">{say(summary)}</span></span>
            {mark ? <StateMark kind={mark} /> : <Chevron />}
          </button>
        </li>
      ))}
    </ul>
  );
}

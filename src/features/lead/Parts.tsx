import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { placeState } from "../state/placeState.ts";
import { StateMark } from "../state/StateMark.tsx";

interface PartsProps {
  snapshot: HomeSnapshot;
  onPick: (target: string) => void;
}

/** 펼친 카드가 없을 때 기둥을 채우는 목록. 누르면 그 돌의 카드가 열린다. */
export function Parts({ snapshot: { nodes, states }, onPick }: PartsProps) {
  const { t, say, nameOf } = useSpeech();
  const places = new Set(nodes.filter((one) => one.kind !== "client").map((one) => one.id));
  const parts = states.filter((one) => places.has(one.target)).map((one) => ({ ...one, ...placeState(one) }))
    .toSorted((a, b) => Number(b.mark !== null) - Number(a.mark !== null));
  return (
    <ul className="lead-parts" aria-label={t("ui.parts")}>
      {parts.map(({ target, summary, mark, word }) => (
        <li key={target}>
          <button type="button" onClick={() => onPick(target)}>
            {/* 상태를 먼저 읽는다. 표시가 없는 곳은 보이는 글에 상태가 따로 없다. */}
            <span className="lead-hidden">{t(word)}. </span>
            <b>{nameOf(target)}</b>
            <span className="small soft">{mark && <StateMark kind={mark} />}{say(summary)}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

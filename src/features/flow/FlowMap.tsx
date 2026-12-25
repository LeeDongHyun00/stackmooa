import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";

export interface FlowMapProps {
  snapshot: HomeSnapshot;
  /** 카드가 열려 있는 돌 */
  picked: string | null;
  onPick: (target: string) => void;
}

/** 흐름도의 자리(H-2). 지금은 돌의 이름만 늘어놓는다. 서비스에 없는 돌(absent)은 그리지 않는다. */
export function FlowMap({ snapshot, picked, onPick }: FlowMapProps) {
  const { nameOf } = useSpeech();
  const shown = snapshot.nodes.filter(({ presence }) => presence !== "absent");
  return (
    <div className="row">
      {shown.map(({ id }) => <button key={id} type="button" className="button" aria-pressed={id === picked} onClick={() => onPick(id)}>{nameOf(id)}</button>)}
    </div>
  );
}

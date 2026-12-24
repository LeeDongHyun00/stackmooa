import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { Drawer } from "../../components/Drawer.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { placeState } from "../state/placeState.ts";
import { StateMark } from "../state/StateMark.tsx";

export interface NodeDrawerProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  target: string;
  onClose: () => void;
}

/** 돌을 누르면 여는 카드(H-3). 무엇을 하는 곳인지와 지금 상태를 말한다. 추세와 목록은 아직 없다. */
export function NodeDrawer({ snapshot: { states, nodes }, target, onClose }: NodeDrawerProps) {
  const { nameOf, say, t } = useSpeech();
  const state = states.find((one) => one.target === target);
  // 상태를 받지 못한 곳은 흐름도의 돌처럼 확인하지 못했다고 말한다.
  const place = state ? placeState(state) : { mark: "unknown", word: "health.unknown" } as const;
  const mark = place.mark ?? (place.word === "health.ok" ? "ok" : null);
  const key = `node_hint.${nodes.find((one) => one.id === target)?.kind}`;
  const hint = say({ key });
  return (
    <Drawer title={nameOf(target)} onClose={onClose}>
      {hint !== key && <p className="soft">{hint}</p>}
      <p className="node-state">{mark && <StateMark kind={mark} />}<span><b>{t(place.word)}</b>{state && <><br />{say(state.summary)}</>}</span></p>
    </Drawer>
  );
}

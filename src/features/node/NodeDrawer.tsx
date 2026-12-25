import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { DemoBadge } from "../../components/DemoBadge.tsx";
import { Drawer } from "../../components/Drawer.tsx";
import { useSpeech } from "../../i18n/texts.ts";

export interface NodeDrawerProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  target: string;
  onClose: () => void;
}

/** 돌을 누르면 여는 카드의 자리(H-3). 지금은 한 문장만 보인다. */
export function NodeDrawer({ snapshot, target, onClose }: NodeDrawerProps) {
  const { nameOf, say } = useSpeech();
  const state = snapshot.states.find((one) => one.target === target);
  return (
    <Drawer title={nameOf(target)} onClose={onClose}>
      {snapshot.mode === "demo" && <p><DemoBadge /></p>}
      {state && <p>{say(state.summary)}</p>}
    </Drawer>
  );
}

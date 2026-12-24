import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { Drawer } from "../../components/Drawer.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { cardContent } from "./content.ts";
import { NodeCard } from "./NodeCard.tsx";
import { useReturnFocus } from "./useReturnFocus.ts";

export interface NodeDrawerProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  target: string;
  onClose: () => void;
}

/** 돌을 누르면 여는 판. 내용은 NodeCard에 있고, 여기는 여닫기와 초점만 맡는다. */
export function NodeDrawer({ serviceId, snapshot, target, onClose }: NodeDrawerProps) {
  const content = cardContent(snapshot, target, useSpeech());
  useReturnFocus(target);
  return (
    <Drawer title={content.name} onClose={onClose}>
      <NodeCard serviceId={serviceId} target={target} asOf={snapshot.asOf} content={content} />
    </Drawer>
  );
}

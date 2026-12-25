import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { StateMark } from "../state/StateMark.tsx";
import { monitorContent } from "./monitorContent.ts";

interface LastCheckedProps { snapshot: HomeSnapshot; isOpen: boolean; onPress: () => void }

/** "Checked 10 seconds ago", and how much cannot be checked (H-4) */
export function LastChecked({ snapshot, isOpen, onPress }: LastCheckedProps) {
  const speech = useSpeech();
  const { when, blind, off, isBlind } = monitorContent(snapshot, speech);
  const extra = blind ?? off;
  return (
    <button type="button" className="home-quiet last-checked" data-focus="monitor" aria-expanded={isOpen} onClick={onPress}>
      <span>{when}</span>{(extra || isBlind) && <b>{isBlind && <StateMark mark="unknown" size={16} />}{extra}</b>}
    </button>
  );
}

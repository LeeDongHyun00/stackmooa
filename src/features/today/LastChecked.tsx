import { useState } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { useCommand } from "../lead/useCommand.ts";
import { StateMark } from "../state/StateMark.tsx";
import { MonitorDrawer } from "./MonitorDrawer.tsx";
import { monitorContent } from "./monitorContent.ts";
import "./last-checked.css";

export interface LastCheckedProps {
  serviceId: string;
  snapshot: HomeSnapshot;
}

/** 앱 머리의 "마지막 확인"(H-4). 다 보고 있으면 조용한 글이고, 못 보는 것이 있을 때만 표시를 단다. 누르면 무엇을 못 보는지 나온다. */
export function LastChecked({ serviceId, snapshot }: LastCheckedProps) {
  const content = monitorContent(snapshot, useSpeech());
  const [isOpen, setIsOpen] = useState(false);
  const { run } = useCommand();
  const { offGap } = snapshot.monitor;
  // 꺼져 있던 시간은 다 채운 뒤에 읽고 닫아야 읽은 것이다. 알리지 못하면 머리에 그대로 남아 다시 볼 수 있다.
  const close = (): void => {
    setIsOpen(false);
    if (offGap && offGap.backfill !== "running") run(() => call("off_gap_seen", { serviceId }));
  };
  const { isBlind, when, blind, off } = content;
  return (
    <>
      <button type="button" className="last-checked" aria-haspopup="dialog" data-blind={isBlind} onClick={() => setIsOpen(true)}>
        {/* 시계는 글을 보일 자리가 없을 때만 나온다. */}
        <StateMark kind={isBlind ? "unknown" : "starting"} />
        <span className="last-checked-when">{when}</span>
        {blind && <b>{blind}</b>}
        {!blind && off && <span className="last-checked-off">{off}</span>}
      </button>
      {isOpen && <MonitorDrawer content={content} onClose={close} />}
    </>
  );
}

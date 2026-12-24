import { useCallback, useRef, useState } from "react";
import type { Message } from "../../docs/stage1/contracts/common.ts";
import type { AppStart, Settings, SettingsChange } from "../../docs/stage1/contracts/ipc.ts";
import { call, toAppError } from "../ipc/client.ts";

/** 어느 칸을 바꾸다 실패했는지와 그 까닭 */
export interface SettingsProblem {
  field: keyof Settings;
  message: Message;
}

export interface SettingsControl {
  settings: Settings;
  problem: SettingsProblem | null;
  change: <Field extends keyof Settings>(field: Field, value: Settings[Field]) => void;
  forgetProblem: () => void;
  /** 앱 밖에서 바뀐 것(자동 실행)을 다시 읽는다. 바꾸는 중이면 그 답이 더 새것이므로 읽지 않는다. */
  refresh: () => void;
}

/**
 * 누른 것을 바로 보이고, 저장하지 못하면 Rust가 마지막으로 답한 값으로 되돌린다.
 * first는 앱을 켤 때 읽은 값이다. 바꾸기 전까지 이것을 보인다.
 */
export function useSettings(first: Settings): SettingsControl {
  const [changed, setChanged] = useState<Settings | null>(null);
  const [problem, setProblem] = useState<SettingsProblem | null>(null);
  const saved = useRef<Settings | null>(null);
  const waiting = useRef(0);
  /** 바꾼 횟수. 다시 읽는 사이에 바꿨는지 안다. */
  const changes = useRef(0);
  const queue = useRef(Promise.resolve());

  const change = useCallback<SettingsControl["change"]>((field, value) => {
    setChanged((now) => ({ ...(now ?? first), [field]: value }));
    setProblem(null);
    waiting.current += 1;
    changes.current += 1;
    const save = async (): Promise<void> => {
      try {
        const one: SettingsChange = { [field]: value };
        saved.current = await call("settings_set", { change: one });
      } catch (error) {
        setProblem({ field, message: toAppError(error).message });
      }
      waiting.current -= 1;
      // 뒤에 누른 것이 남아 있으면 그 답이 올 때까지 화면을 되돌리지 않는다.
      if (waiting.current === 0) setChanged(saved.current);
    };
    // 차례로 보낸다. 겹쳐 보내면 먼저 누른 것의 답이 나중에 올 수 있다.
    queue.current = queue.current.then(save);
  }, [first]);

  const refresh = useCallback(() => {
    if (waiting.current > 0) return;
    const before = changes.current;
    const show = ({ settings }: AppStart): void => {
      if (changes.current !== before) return;
      saved.current = settings;
      setChanged(settings);
    };
    // 사용자가 시킨 일이 아니라서 읽지 못하면 보이던 값을 둔다.
    call("app_start", {}).then(show, () => undefined);
  }, []);

  const forgetProblem = useCallback(() => setProblem(null), []);
  return { settings: changed ?? first, problem, change, forgetProblem, refresh };
}

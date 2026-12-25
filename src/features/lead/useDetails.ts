import { useEffect, useRef, useState } from "react";
import type { TargetDetail } from "../../../docs/stage1/contracts/screen.ts";
import { call } from "../../ipc/client.ts";

/** Asks for the values of some places, again with every new snapshot. The last answers stay until new ones are here; only one that comes out of turn is dropped. */
export function useDetails(serviceId: string, targets: string[], asOf: string): TargetDetail[] {
  const [details, setDetails] = useState<TargetDetail[]>([]);
  const asked = useRef(0);
  const shown = useRef(0);
  const wanted = JSON.stringify(targets);
  useEffect(() => {
    const places = JSON.parse(wanted) as string[];
    if (places.length === 0) return;
    const turn = ++asked.current;
    // The chart only illustrates the numbers beside it. A place that cannot be read is left out.
    const ask = (target: string): Promise<TargetDetail | null> => call("target_detail", { serviceId, target }).catch(() => null);
    void Promise.all(places.map(ask)).then((replies) => {
      if (turn < shown.current) return;
      shown.current = turn;
      setDetails(replies.filter((one) => one !== null));
    });
  }, [serviceId, wanted, asOf]);
  return details;
}

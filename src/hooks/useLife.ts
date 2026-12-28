import { useEffect, useState } from "react";
import type { SignsOfLife } from "../../docs/stage1/contracts/life.ts";
import { call } from "../ipc/client.ts";

/** What people did today on the own service, asked again with every new picture. Null while nobody can say: then nothing is said about it. */
export function useLife(serviceId: string | null, asOf: string): SignsOfLife | null {
  const [told, setTold] = useState<{ serviceId: string; life: SignsOfLife | null } | null>(null);
  useEffect(() => {
    if (serviceId === null) return undefined;
    let isOn = true;
    const keep = (life: SignsOfLife | null): void => { if (isOn) setTold({ serviceId, life }); };
    call("life_today", { serviceId }).then(keep, () => keep(null));
    return () => { isOn = false; };
  }, [serviceId, asOf]);
  return told !== null && told.serviceId === serviceId ? told.life : null;
}

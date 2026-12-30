import { useRef, type PointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { isWindows } from "@/lib/platform";

export interface Grip {
  right: -1 | 0 | 1;
  down: -1 | 0 | 1;
  area: string;
}

export const GRIPS: Grip[] = [
  { right: 0, down: -1, area: "inset-x-4 top-0 h-1.5 cursor-ns-resize" },
  { right: 0, down: 1, area: "inset-x-4 bottom-0 h-1.5 cursor-ns-resize" },
  { right: -1, down: 0, area: "inset-y-4 left-0 w-1.5 cursor-ew-resize" },
  { right: 1, down: 0, area: "inset-y-4 right-0 w-1 cursor-ew-resize" },
  { right: -1, down: -1, area: "left-0 top-0 size-4 cursor-nwse-resize" },
  { right: 1, down: -1, area: "right-0 top-0 size-4 cursor-nesw-resize" },
  { right: -1, down: 1, area: "bottom-0 left-0 size-4 cursor-nesw-resize" },
  { right: 1, down: 1, area: "bottom-0 right-0 size-4 cursor-nwse-resize" },
];

export function resizing() {
  let pulling = false;
  let following = false;

  const follow = async () => {
    if (!pulling || following) return;
    following = true;
    await invoke("follow_panel_resize").catch(() => undefined);
    following = false;
  };

  return {
    start: async ({ right, down }: Grip) => {
      pulling = true;
      await invoke("start_panel_resize", { right, down }).catch(() => undefined);
    },
    follow,
    end: async () => {
      if (!pulling) return;
      pulling = false;
      await invoke("end_panel_resize").catch(() => undefined);
    },
  };
}

export function PanelGrips() {
  const resize = useRef(resizing()).current;
  if (isWindows) return null;

  const hold = (event: PointerEvent<HTMLDivElement>, grip: Grip) => {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    void resize.start(grip);
  };

  return (
    <div aria-hidden="true">
      {GRIPS.map((grip) => (
        <div
          key={`${grip.right}:${grip.down}`}
          className={`fixed z-[60] touch-none ${grip.area}`}
          onPointerDown={(event) => hold(event, grip)}
          onPointerMove={() => void resize.follow()}
          onLostPointerCapture={() => void resize.end()}
        />
      ))}
    </div>
  );
}

import type { ReactNode } from "react";
import type { MainAction } from "../hooks/use-main-action";
import type { Modpack } from "../lib/modpack";
import { ActionBar } from "./ActionBar";

interface ModpackPageProps {
  modpack: Modpack;
  action: MainAction;
  notice: ReactNode;
}

export function ModpackPage({ modpack, action, notice }: ModpackPageProps) {
  return (
    <main className="relative flex min-w-0 flex-1 flex-col overflow-hidden text-sm">
      <img
        src={modpack.picture}
        alt=""
        draggable={false}
        className="absolute inset-0 size-full object-cover"
      />
      <div className="picture-shade absolute inset-0" />

      <nav className="relative flex h-14 shrink-0 items-center px-6">
        <span className="border-primary flex h-14 items-center border-y-2 border-t-transparent px-0.5 font-medium">
          Play
        </span>
      </nav>

      <div className="relative flex min-h-0 flex-1 items-end justify-between gap-6 px-6 pb-5">
        <img
          src={modpack.wordmark}
          alt={`Minecraft ${modpack.name}`}
          draggable={false}
          className="w-[27vw] max-w-75 min-w-0"
        />
        {notice}
      </div>

      <ActionBar action={action} />
    </main>
  );
}

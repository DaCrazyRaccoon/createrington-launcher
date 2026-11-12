import { useLogShare } from "@/hooks/use-log-share";
import type { MainAction } from "@/hooks/use-main-action";
import type { Page } from "@/hooks/use-navigation";
import { useSaves } from "@/pages/modpack/saves/hooks/use-saves";
import { useSchematics } from "@/pages/modpack/schematics/hooks/use-schematics";
import { useSchematicsShown } from "@/pages/modpack/schematics/hooks/use-schematics-shown";
import { useScreenshots } from "@/pages/modpack/screenshots/hooks/use-screenshots";
import { useServers } from "@/pages/servers/hooks/use-servers";

interface GamePagesInput {
  instance: string;
  page: Page;
  action: MainAction;
}

export function useGamePages({ instance, page, action }: GamePagesInput) {
  const servers = useServers(
    page === "servers",
    action.playing,
    action.removals,
  );
  const screenshots = useScreenshots(
    instance,
    page === "screenshots",
    action.playing,
  );
  const saves = useSaves(instance, page === "saves", action.playing);
  const schematics = useSchematics(
    instance,
    page === "schematics",
    action.playing,
  );
  const schematicsShown = useSchematicsShown(instance, action.playing);
  const logShare = useLogShare(instance, action.playing);
  return { servers, screenshots, saves, schematics, schematicsShown, logShare };
}

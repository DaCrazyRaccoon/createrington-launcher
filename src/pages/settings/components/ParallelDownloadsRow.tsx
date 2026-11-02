import type { ParallelDownloads } from "@/pages/settings/hooks/use-parallel-downloads";
import { SettingRow } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

const NAME = "Parallel downloads";
const HINT = "How many files download at once";

interface ParallelDownloadsRowProps {
  downloads: ParallelDownloads;
}

export function ParallelDownloadsRow({ downloads }: ParallelDownloadsRowProps) {
  return (
    <SettingRow name={NAME} hint={HINT}>
      {downloads.setting && (
        <ValueSlider
          label={NAME}
          value={downloads.setting.count}
          min={downloads.setting.min}
          max={downloads.setting.max}
          step={1}
          show={String}
          onMove={downloads.move}
          onChoose={downloads.choose}
        />
      )}
    </SettingRow>
  );
}

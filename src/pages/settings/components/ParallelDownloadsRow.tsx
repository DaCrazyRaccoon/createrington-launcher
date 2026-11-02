import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { SettingRow } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

const NAME = "Parallel downloads";
const HINT = "How many files download at once";

interface ParallelDownloadsRowProps {
  form: SettingsForm;
}

export function ParallelDownloadsRow({
  form: { stored, draft },
}: ParallelDownloadsRowProps) {
  const choose = (count: number) => draft.change({ parallelDownloads: count });

  return (
    <SettingRow name={NAME} hint={HINT}>
      {stored && draft.values && (
        <ValueSlider
          label={NAME}
          value={draft.values.parallelDownloads}
          min={stored.parallelDownloads.min}
          max={stored.parallelDownloads.max}
          step={1}
          show={String}
          disabled={draft.saving}
          onMove={choose}
          onChoose={choose}
        />
      )}
    </SettingRow>
  );
}

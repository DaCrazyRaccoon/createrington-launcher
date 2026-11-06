import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { SETTINGS } from "@/lib/settingsSearch";
import { SettingRow } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

const SETTING = SETTINGS.storage.parallelDownloads;

interface ParallelDownloadsRowProps {
  form: SettingsForm;
}

export function ParallelDownloadsRow({
  form: { stored, draft },
}: ParallelDownloadsRowProps) {
  const choose = (count: number) => draft.change({ parallelDownloads: count });

  return (
    <SettingRow setting={SETTING}>
      {stored && draft.values && (
        <ValueSlider
          label={SETTING.name}
          value={draft.values.parallelDownloads}
          min={stored.parallelDownloads.min}
          max={stored.parallelDownloads.max}
          step={1}
          show={String}
          onMove={choose}
          onChoose={choose}
        />
      )}
    </SettingRow>
  );
}

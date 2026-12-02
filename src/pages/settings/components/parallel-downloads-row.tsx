import { i18n } from "@lingui/core";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { SETTINGS } from "@/lib/settings-search";
import { SettingRow } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

const SETTING = SETTINGS.storage.parallelDownloads;

export function ParallelDownloadsRow() {
  const { stored, draft } = useSettings().form;
  const choose = (count: number) => draft.change({ parallelDownloads: count });

  return (
    <SettingRow setting={SETTING}>
      {stored && draft.values && (
        <ValueSlider
          label={i18n._(SETTING.name)}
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

import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import { SITE_LABELS } from "@/lib/contents";
import type { ContentSite, ReleaseLevel } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { Choices } from "@/pages/settings/components/Choices";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { Hint } from "@/components/ui/hint";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

type SiteField = "curseforgeShown" | "modrinthShown";

const ROWS = SETTINGS.content;

const RELEASES: { value: ReleaseLevel; label: string }[] = [
  { value: "release", label: "Releases only" },
  { value: "beta", label: "Releases and betas" },
  { value: "alpha", label: "Everything" },
];

const SITES: { value: ContentSite; label: string }[] = [
  { value: "curseforge", label: SITE_LABELS.curseforge },
  { value: "modrinth", label: SITE_LABELS.modrinth },
];

const SITE_SOURCES: { field: SiteField; setting: ContentSite }[] = [
  { field: "curseforgeShown", setting: "curseforge" },
  { field: "modrinthShown", setting: "modrinth" },
];

const LAST_SITE_HINT = "Keep CurseForge or Modrinth shown";

interface ContentRowsProps {
  form: SettingsForm;
}

export function ContentRows({ form: { stored, draft } }: ContentRowsProps) {
  const values = draft.values;
  if (!stored || !values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);
  const shownSites = SITE_SOURCES.filter(({ field }) => values[field]).length;

  return (
    <>
      <SettingsSection title="Updates">
        <SettingRow setting={ROWS.releases}>
          <Select
            value={values.updateReleases}
            onValueChange={(next) =>
              change({ updateReleases: next as ReleaseLevel })
            }
          >
            <SelectTrigger
              size="sm"
              aria-label={ROWS.releases.name}
              className="w-44"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {RELEASES.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SettingRow>
        <SettingRow setting={ROWS.onStart}>
          <Switch
            checked={values.contentUpdatesOnStart}
            aria-label={ROWS.onStart.name}
            onCheckedChange={(on) => change({ contentUpdatesOnStart: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Adding content">
        <SettingRow setting={ROWS.site}>
          <Choices
            name={ROWS.site.name}
            value={values.defaultSite}
            options={SITES}
            onChoose={(defaultSite) => change({ defaultSite })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Sources">
        <SettingRow setting={ROWS.createrington}>
          <Switch
            checked={values.createringtonPacksShown}
            aria-label={ROWS.createrington.name}
            onCheckedChange={(on) => change({ createringtonPacksShown: on })}
          />
        </SettingRow>
        {SITE_SOURCES.map(({ field, setting }) => {
          const last = values[field] && shownSites === 1;
          return (
            <SettingRow key={field} setting={ROWS[setting]}>
              <Hint text={LAST_SITE_HINT} side="top" when={() => last}>
                <span className="inline-flex">
                  <Switch
                    checked={values[field]}
                    aria-label={ROWS[setting].name}
                    aria-disabled={last || undefined}
                    className="aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
                    onCheckedChange={(on) => {
                      if (!last) change({ [field]: on });
                    }}
                  />
                </span>
              </Hint>
            </SettingRow>
          );
        })}
      </SettingsSection>
    </>
  );
}

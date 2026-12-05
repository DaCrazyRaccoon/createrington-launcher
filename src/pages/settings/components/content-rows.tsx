import {
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { SITE_LABELS } from "@/lib/contents";
import type { ContentSite, ReleaseLevel } from "@/lib/settings";
import { SETTINGS } from "@/lib/settings-search";
import { Choices } from "@/pages/settings/components/choices";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import type { SettingsValues } from "@/lib/settings-form";
import { Select } from "@/components/ui/select";
import { Blocked } from "@/components/ui/blocked";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

type SiteField = "curseforgeShown" | "modrinthShown";

const ROWS = SETTINGS.content;

const RELEASES: { value: ReleaseLevel; label: MessageDescriptor }[] = [
  { value: "release", label: msg`Releases only` },
  { value: "beta", label: msg`Releases and betas` },
  { value: "alpha", label: msg`Releases, betas and alphas` },
];

const SITES: { value: ContentSite; label: string }[] = [
  { value: "curseforge", label: SITE_LABELS.curseforge },
  { value: "modrinth", label: SITE_LABELS.modrinth },
];

const SITE_SOURCES: { field: SiteField; setting: ContentSite }[] = [
  { field: "curseforgeShown", setting: "curseforge" },
  { field: "modrinthShown", setting: "modrinth" },
];

export function ContentRows() {
  const { stored, draft } = useSettings().form;
  const values = draft.values;
  if (!stored || !values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);
  const shownSites = SITE_SOURCES.filter(({ field }) => values[field]).length;

  return (
    <>
      <SettingsSection title={t`Updates`}>
        <SettingRow setting={ROWS.releases}>
          <Select
            value={values.updateReleases}
            onValueChange={(next) => change({ updateReleases: next })}
          >
            <SelectTrigger
              size="sm"
              aria-label={i18n._(ROWS.releases.name)}
              className="w-60"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {RELEASES.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {i18n._(label)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SettingRow>
        <SettingRow setting={ROWS.onStart}>
          <Switch
            checked={values.contentUpdatesOnStart}
            aria-label={i18n._(ROWS.onStart.name)}
            onCheckedChange={(on) => change({ contentUpdatesOnStart: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title={t`Sources`}>
        <SettingRow setting={ROWS.site}>
          <Choices
            name={i18n._(ROWS.site.name)}
            value={values.defaultSite}
            options={SITES}
            onChoose={(defaultSite) => change({ defaultSite })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.createrington}>
          <Switch
            checked={values.createringtonPacksShown}
            aria-label={i18n._(ROWS.createrington.name)}
            onCheckedChange={(on) => change({ createringtonPacksShown: on })}
          />
        </SettingRow>
        {SITE_SOURCES.map(({ field, setting }) => {
          const last = values[field] && shownSites === 1;
          return (
            <SettingRow key={field} setting={ROWS[setting]}>
              <Blocked
                reason={last ? t`At least one site must be shown` : null}
                wrapped
              >
                <Switch
                  checked={values[field]}
                  aria-label={i18n._(ROWS[setting].name)}
                  onCheckedChange={(on) => change({ [field]: on })}
                />
              </Blocked>
            </SettingRow>
          );
        })}
      </SettingsSection>
    </>
  );
}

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
import { Choices } from "@/pages/settings/components/Choices";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { Hint } from "@/components/ui/hint";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

type SiteField = "curseforgeShown" | "modrinthShown";

const RELEASES: { value: ReleaseLevel; label: string }[] = [
  { value: "release", label: "Releases only" },
  { value: "beta", label: "Releases and betas" },
  { value: "alpha", label: "Everything" },
];

const SITES: { value: ContentSite; label: string }[] = [
  { value: "curseforge", label: SITE_LABELS.curseforge },
  { value: "modrinth", label: SITE_LABELS.modrinth },
];

const SITE_SOURCES: { field: SiteField; name: string; hint: string }[] = [
  {
    field: "curseforgeShown",
    name: SITE_LABELS.curseforge,
    hint: "Mods, resource packs, shaders and modpacks from CurseForge",
  },
  {
    field: "modrinthShown",
    name: SITE_LABELS.modrinth,
    hint: "Mods, resource packs, shaders and modpacks from Modrinth",
  },
];

const RELEASES_NAME = "Updates offered";
const ON_START_NAME = "Check when the launcher opens";
const SITE_NAME = "Default site";
const PACKS_NAME = "Createrington";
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
        <SettingRow
          name={RELEASES_NAME}
          hint="Which files count as a newer version of a mod, resource pack or shader"
        >
          <Select
            value={values.updateReleases}
            onValueChange={(next) =>
              change({ updateReleases: next as ReleaseLevel })
            }
          >
            <SelectTrigger
              size="sm"
              aria-label={RELEASES_NAME}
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
        <SettingRow
          name={ON_START_NAME}
          hint="Look for updates of the open modpack's content right away, not once its Contents page opens"
        >
          <Switch
            checked={values.contentUpdatesOnStart}
            aria-label={ON_START_NAME}
            onCheckedChange={(on) => change({ contentUpdatesOnStart: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Adding content">
        <SettingRow
          name={SITE_NAME}
          hint="The site Add content and Add instance open on"
        >
          <Choices
            name={SITE_NAME}
            value={values.defaultSite}
            options={SITES}
            onChoose={(defaultSite) => change({ defaultSite })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Sources">
        <SettingRow
          name={PACKS_NAME}
          hint="The Createrington tab when adding an instance"
        >
          <Switch
            checked={values.createringtonPacksShown}
            aria-label={PACKS_NAME}
            onCheckedChange={(on) => change({ createringtonPacksShown: on })}
          />
        </SettingRow>
        {SITE_SOURCES.map(({ field, name, hint }) => {
          const last = values[field] && shownSites === 1;
          return (
            <SettingRow key={field} name={name} hint={hint}>
              <Hint text={LAST_SITE_HINT} side="top" when={() => last}>
                <span className="inline-flex">
                  <Switch
                    checked={values[field]}
                    aria-label={name}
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

import { useState } from "react";
import type { LucideIcon } from "lucide-react";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import {
  searchesSettings,
  searchSettings,
  type Setting,
  type SettingsSection,
} from "@/lib/settings-search";
import { ScrollFade } from "@/pages/settings/components/scroll-fade";
import { useScrollEdges } from "@/pages/settings/hooks/use-scroll-edges";
import { Caption } from "@/components/ui/caption";
import { Muted } from "@/components/ui/muted";
import { NavItem } from "@/components/ui/nav-item";
import { SearchField } from "@/components/ui/search-field";
import { SideTab, SideTabsList } from "@/components/ui/tabs";

export interface NavSection {
  id: SettingsSection;
  label: string;
  icon: LucideIcon;
  group?: string;
}

interface NavGroup {
  title?: string;
  sections: NavSection[];
}

interface SettingsNavProps {
  sections: NavSection[];
  onFind: (section: SettingsSection, setting: Setting) => void;
}

function groupsOf(sections: NavSection[]): NavGroup[] {
  const groups: NavGroup[] = [];
  for (const section of sections) {
    const last = groups[groups.length - 1];
    if (last && last.title === section.group) last.sections.push(section);
    else groups.push({ title: section.group, sections: [section] });
  }
  return groups;
}

export function SettingsNav({ sections, onFind }: SettingsNavProps) {
  const [text, setText] = useState("");
  const [picked, setPicked] = useState<string | null>(null);
  const found = searchSettings(sections, text);
  const groups = groupsOf(sections);
  const [area, edges] = useScrollEdges<HTMLDivElement>();

  function pick(section: NavSection, setting: Setting) {
    setPicked(setting.id);
    onFind(section.id, setting);
  }

  return (
    <>
      <SearchField
        value={text}
        label={t`Search the settings`}
        onChange={setText}
        onSubmit={() => {
          const first = found[0];
          if (first) pick(first.section, first.settings[0]);
        }}
      />
      <div className="relative -mx-2 flex min-h-0 flex-1 flex-col">
        <ScrollFade side="top" colour="from-sidebar" shown={edges.above} />
        <ScrollFade side="bottom" colour="from-sidebar" shown={edges.below} />
        <div ref={area} className="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
          <div>
            {!searchesSettings(text) ? (
              <div className="flex flex-col gap-3">
                {groups.map(({ title, sections: listed }) => (
                  <div key={title ?? ""} className="flex flex-col gap-0.5">
                    {title && (
                      <Caption as="h3" className="flex h-7 items-center px-2.5">
                        {title}
                      </Caption>
                    )}
                    <SideTabsList aria-label={title ?? t`Settings`}>
                      {listed.map(({ id, label, icon: Icon }) => (
                        <SideTab key={id} value={id}>
                          <Icon />
                          {label}
                        </SideTab>
                      ))}
                    </SideTabsList>
                  </div>
                ))}
              </div>
            ) : found.length === 0 ? (
              <p className="px-2.5 py-2">
                <Muted>{t`No results`}</Muted>
              </p>
            ) : (
              <div className="flex flex-col gap-3">
                {found.map(({ section, settings }) => (
                  <div key={section.id} className="flex flex-col gap-0.5">
                    <Caption
                      as="h3"
                      className="flex h-7 items-center gap-2 px-2.5 [&_svg]:size-3.5"
                    >
                      <section.icon />
                      {section.label}
                    </Caption>
                    <ul className="flex flex-col gap-0.5">
                      {settings.map((setting) => (
                        <li key={setting.id}>
                          <NavItem
                            current={picked === setting.id}
                            className="h-auto min-h-9 py-2 leading-snug"
                            onClick={() => pick(section, setting)}
                          >
                            {i18n._(setting.name)}
                          </NavItem>
                        </li>
                      ))}
                    </ul>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </>
  );
}

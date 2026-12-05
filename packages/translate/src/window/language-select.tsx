import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@createrington/ui";
import { languageName } from "../languages";

interface LanguageSelectProps {
  languages: readonly string[];
  language: string;
  onLanguage: (code: string) => void;
}

export function LanguageSelect({
  languages,
  language,
  onLanguage,
}: LanguageSelectProps) {
  return (
    <Select value={language} onValueChange={onLanguage}>
      <SelectTrigger size="sm" aria-label="Language" className="w-44">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {languages.map((code) => (
          <SelectItem key={code} value={code}>
            {languageName(code)}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

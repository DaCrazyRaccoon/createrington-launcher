const APOSTROPHES = /'+/gu;
const READ = /''|'[{}#](?:[^']|'')*'(?!')|'/gu;
const SYNTAX = /[{}#]/u;

const twice = (apostrophes: string) => apostrophes + apostrophes;

/** A message as a translator types it, where an apostrophe is the letter it looks like. `null` for a message that quotes a brace or a number sign: only its own spelling says that, so a box shows it as the file has it. */
export function lettersOf(message: string): string | null {
  let quotes = false;
  const letters = message.replace(READ, (found) => {
    quotes ||= found.length > 2;
    return "'";
  });
  return quotes ? null : letters;
}

/** The message of what a translator typed. An apostrophe right before a brace or a number sign opens a quote in a message when another apostrophe follows it later ("l'{name} d'{place}" loses a value and both apostrophes), and two in a row read as one, so those are written twice. */
export function messageOfLetters(letters: string): string {
  return letters.replace(APOSTROPHES, (run, at: number) => {
    const after = letters[at + run.length] ?? "";
    return run.length > 1 || SYNTAX.test(after) ? twice(run) : run;
  });
}

export interface Field {
  /** What the box shows. */
  shown: string;
  /** The message of what is typed in the box. */
  messageOf: (typed: string) => string;
}

/** The box of a message: its letters and how they are written back, or the message itself when it quotes. */
export function fieldOf(message: string): Field {
  const letters = lettersOf(message);
  return letters === null
    ? { shown: message, messageOf: (typed) => typed }
    : { shown: letters, messageOf: messageOfLetters };
}

# Contributing

The source of the launcher is published so that it can be read, and so that translations and changes can be proposed. This file says how to propose one.

## Translating

The launcher is written in English, and every other language is a file in [`src/locales`](src/locales): `sk.po` for Slovak, `cs.po` for Czech, `de.po` for German, `fr.po` for French. A text nobody has translated yet is shown in English, so a language can grow a few texts at a time.

To help, open the file of your language in a PO editor such as Poedit, or in a text editor, and write the text in your language into the `msgstr` under its English:

```po
msgid "Show in folder"
msgstr ""
```

- Keep every value in braces (`{name}`) and every element (`<0>`, `</0>`) as the English has it. You may move them to where your language wants them.
- A text that counts (`{count, plural, one {# world} other {# worlds}}`) takes the forms your language has, each with the whole text.
- Add no web address the English does not have.
- Leave `en.po` and `progress.json` alone: both are written from the source.

Send the file as a pull request against `dev`. A check may then call `progress.json` or the layout of your file stale. That is not a fault of your translation: both are brought up to date when your change is taken in. For a language that has no file yet, open an issue first.

## Reporting a problem

Open an issue that says what you did, what you expected and what happened instead. Add the diagnostic info of the launcher: Settings, Troubleshooting, Bug report saves it as a file. It holds the version of the launcher, your system, your instances, your settings and the end of the logs. Look through it first: a log can name folders of your computer and your player name.

## Proposing a change

Open an issue before you start on anything larger than a small fix, so that no work goes into a change that would not be taken.

The source cannot be built outside the project yet, because one of the packages it needs is not published. Until it can, a change to the code cannot be tried out by anyone else, and a translation is the contribution that works from start to end.

A pull request goes against `dev`. Name it and its commits as you like: the change is given the format of the project when it is taken in.

Two rules of style hold everywhere, in code and in the text of the window:

- A comment is written only where the code is not obvious, and says why, not what.
- No em dashes. A comma, a colon or parentheses do the same.

## License of a contribution

The launcher is not open source: all rights are reserved, see [LICENSE](LICENSE). That is where it starts, and whether it moves to a more open license will be decided later.

By proposing a change or a translation you agree that it may be used in the launcher under whatever license the project carries, the one of today and any it moves to, a more open one included.

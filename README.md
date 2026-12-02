<img src=".github/banner.webp" alt="Createrington Launcher" width="100%">

<p align="center">
  <a href="https://createrington.com"><img src=".github/link-website.png" alt="createrington.com" height="62"></a>
  &nbsp;
  <a href="https://discord.gg/mtF6MDHj4Z"><img src=".github/link-discord.png" alt="Join the Discord" height="62"></a>
</p>

The desktop launcher of the Createrington Minecraft server. It signs you in with your Microsoft account, installs the server's modpack and starts the game, on Windows and Linux.

> Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

## What it does

- Signs you in with your Microsoft account and keeps the tokens in the vault of your system.
- Installs the server's modpack with the Java and the NeoForge it needs, and updates it when a new release is out.
- Installs other modpacks from CurseForge and Modrinth, each as an instance of its own.
- Adds mods, resource packs and shaders from both sites to an instance.
- Brings your instances over from other launchers.
- Lists the worlds of an instance, backs them up and restores them.
- Shows your screenshots, and your Create schematics in 3D with the materials they need.
- Keeps your skins, with an editor that paints on the model, and puts one on.
- Updates itself.

## Status

The launcher is in testing with the Createrington community, and there is no public download yet.

The source cannot be built outside the project yet, because one of the packages it needs is not published.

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

## License

The source is published to be read, and so that changes and translations can be proposed. It is not open source: all rights are reserved, see [LICENSE](LICENSE). Code taken from other projects is listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

---

<p align="center">
  <a href="https://api.createrington.com"><img src="https://api.createrington.com/banner@2x.png" alt="Createrington Skin API. Any skin, any pose, one request." width="840"></a>
</p>

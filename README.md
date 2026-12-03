<p>
  <img src=".github/banner.webp" alt="Createrington Launcher" width="100%">
</p>

<p align="center">
  <a href="https://createrington.com"><img src="https://img.shields.io/badge/createrington.com-ffb900?style=for-the-badge" alt="createrington.com"></a>
  <a href="https://discord.gg/mtF6MDHj4Z"><img src="https://img.shields.io/badge/Join%20the%20Discord-5865f2?style=for-the-badge&logo=discord&logoColor=white" alt="Join the Discord"></a>
</p>

# Createrington Launcher

The desktop launcher of the Createrington Minecraft server, for Windows and Linux. It signs you in with your Microsoft account, installs the server's modpack and starts the game.

If you are here to play and not to read code, head to [createrington.com](https://createrington.com). The launcher is in testing with the community, and there is no public download yet.

> Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

## Development

The launcher is a [Tauri](https://tauri.app) app: a window written in TypeScript on top of Rust.

| Part   | Path                     | What it is                                                                    |
| ------ | ------------------------ | ----------------------------------------------------------------------------- |
| Window | [`src`](src)             | The interface, in React                                                       |
| Shell  | [`src-tauri`](src-tauri) | The Tauri app: the window, its commands, the installer and the updater        |
| Crates | [`crates`](crates)       | Everything that touches the network, the disk or the game, one crate per area |

The source cannot be built outside the project yet, because one of the packages it needs is not published.

## Contributing

Translations, bug reports and proposed changes are welcome: [CONTRIBUTING.md](CONTRIBUTING.md) says how. A translation needs nothing but a text editor.

## Security

TODO. Until this is written, report a vulnerability by email to [admin@createrington.com](mailto:admin@createrington.com), not in a public issue.

## Support

For help with the launcher or the server, ask on the [Discord server](https://discord.gg/mtF6MDHj4Z).

## License

The source is published to be read, and so that changes and translations can be proposed. It is not open source: all rights are reserved, see [LICENSE](LICENSE).

That is where the launcher starts. Whether it moves to a more open license will be decided later, and until then nothing but the LICENSE file holds.

Code taken from other projects is listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

---

<p align="center">
  <a href="https://api.createrington.com"><img src="https://api.createrington.com/banner@2x.png" alt="Createrington Skin API. Any skin, any pose, one request." width="840"></a>
</p>

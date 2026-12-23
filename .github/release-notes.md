## Download

| System | File | |
|---|---|---|
| Windows 10, 11 | `Flowbit-{version}-setup.exe` | Installer, for your account only (no admin rights) |
| Windows, portable | `Flowbit-{version}-portable.zip` | Unzip anywhere and run `Flowbit.exe` |
| Ubuntu, Debian, Mint, Pop!_OS… | `Flowbit-{version}-linux-amd64.deb` | `sudo apt install ./Flowbit-{version}-linux-amd64.deb` |
| Fedora, openSUSE, RHEL… | `Flowbit-{version}-linux-x86_64.rpm` | `sudo dnf install ./Flowbit-{version}-linux-x86_64.rpm` |
| Other Linux | `Flowbit-{version}-linux-x86_64.AppImage` | Install `mpv`, then `chmod +x Flowbit-*.AppImage` and run it |

Windows may show a SmartScreen warning because the app isn't code-signed: choose **More info → Run anyway**.

Every file was built on GitHub from this repository. To check yours with the [GitHub CLI](https://cli.github.com):

```
gh attestation verify Flowbit-{version}-setup.exe --repo GENERAL868/flowbit
```

[Code signing policy](https://github.com/GENERAL868/flowbit#code-signing-policy) · [Privacy policy](https://github.com/GENERAL868/flowbit/blob/main/PRIVACY.md)

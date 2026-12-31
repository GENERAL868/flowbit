## Download

| Your system | File | How to install it |
|---|---|---|
| **Windows 10 and 11** | **[Installer](https://github.com/GENERAL868/flowbit/releases/download/v{version}/Flowbit-{version}-setup.exe)** | Open it. It needs no admin rights |
| **Windows**, without installing | [Portable version](https://github.com/GENERAL868/flowbit/releases/download/v{version}/Flowbit-{version}-portable.zip) | Unzip it anywhere and run `Flowbit.exe` |
| **Ubuntu, Debian, Mint, Pop!_OS** | [.deb package](https://github.com/GENERAL868/flowbit/releases/download/v{version}/Flowbit-{version}-linux-amd64.deb) | `sudo apt install ./Flowbit-{version}-linux-amd64.deb` |
| **Fedora, RHEL, openSUSE** | [.rpm package](https://github.com/GENERAL868/flowbit/releases/download/v{version}/Flowbit-{version}-linux-x86_64.rpm) | `sudo dnf install ./Flowbit-{version}-linux-x86_64.rpm`, or `sudo zypper install …` on openSUSE |
| **Any other Linux** | [AppImage](https://github.com/GENERAL868/flowbit/releases/download/v{version}/Flowbit-{version}-linux-x86_64.AppImage) | Install `mpv`, then `chmod +x Flowbit-*.AppImage` and run it |

For 64-bit computers. **Windows shows a warning?** Flowbit isn't code-signed yet: choose **More info → Run anyway**.

## What's new

{news}

<details>
<summary><b>بالعربية</b></summary>
<div dir="rtl">

{arabic}

**التنزيل:** اختر ملف نظامك من الجدول أعلاه. إذا ظهر تحذير من ويندوز، فاختر **مزيد من المعلومات ← التشغيل على أي حال**، لأن البرنامج لا يحمل توقيعًا رقميًا بعد.

</div>
</details>

<details>
<summary><b>Is my file the real one?</b></summary>

Every file was built on GitHub from the public code. The quickest way to check yours is [on the website](https://general868.github.io/flowbit/#check): drop the file there, and it's compared without leaving your computer.

Or with the [GitHub CLI](https://cli.github.com), which checks GitHub's signed proof:

```
gh attestation verify Flowbit-{version}-setup.exe --repo GENERAL868/flowbit
```

The SHA-256 checksums are in `Flowbit-{version}-SHA256SUMS.txt` below.

</details>

[All changes since {before}](https://github.com/GENERAL868/flowbit/compare/v{before}...v{version}) · [Roadmap](https://github.com/GENERAL868/flowbit/issues/80) · [Privacy](https://github.com/GENERAL868/flowbit/blob/main/PRIVACY.md) · [Code signing policy](https://github.com/GENERAL868/flowbit#code-signing-policy)

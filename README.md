<h1 align="center"><img src="app/logo.svg" width="34" height="34" alt=""> Super Terminal</h1>

<p align="center">
  <strong>All your coding agents in one window. Answer them from your PC or your phone.</strong><br>
  Codex, Claude Code and Antigravity, side by side on Windows.
</p>

<p align="center">
  <a href="https://github.com/DiedrickD/Super-Terminal/releases/latest">Download 3.8.1</a> ·
  <a href="#use-it-from-an-android-phone">Phone setup</a> ·
  <a href="docs/panduan.md">Full guide (Indonesian)</a> ·
  <a href="README.id.md">Bahasa Indonesia</a>
</p>

<p align="center"><img src="docs/images/super-terminal.webp" alt="Super Terminal on Windows with the remaining quota of four accounts, a list of work, and the evidence an agent attached, next to the Android app showing two tasks that need an answer"></p>

<p align="center"><sub>All screenshots use sample data. The interface is in Indonesian for now, and chat commands also work in English.</sub></p>

## Answer agents from your phone

<table>
  <tr>
    <td width="36%"><img src="docs/images/hp-jawab.webp" alt="An agent asks where to put the Pay button, the user taps an answer, the agent works, and its final answer appears"></td>
    <td>
      <strong>Your PC is at home, you are not.</strong> An agent needs a decision, your phone tells you, and you tap the answer.<br><br>
      <strong>Results are easy to spot.</strong> Your prompt is on the right, and the agent's final answer has its own card.<br><br>
      <strong>Start new work from anywhere.</strong> Pick a folder and an account, type the task, and the agent on your PC starts.<br><br>
      <strong>No shared Wi-Fi needed.</strong> It works over the internet, encrypted from PC to phone.<br><br>
      <a href="#use-it-from-an-android-phone">Connect your phone</a>
    </td>
  </tr>
</table>

## Hand work to another agent from the chat

Type one message in the conversation you are working in.

```text
continue on my Codex account
```

Super Terminal opens Codex, which picks up where the last agent stopped. The goal, the last answer and your uncommitted Git changes come along, so you don't have to explain it all again.

![A Claude Code terminal with a proposed fix for an order filter and a menu for moving to Codex, Antigravity or a work account](docs/images/pindah-agen.png)

<sub>A summary of the work is sent to the provider of the next agent. <a href="docs/panduan.md#data-yang-ikut-dibawa">See what it contains (Indonesian)</a>.</sub>

## See who is waiting for you

<table>
  <tr>
    <td>
      Five terminals, three agents. Which one is done, and which one is stuck?<br><br>
      <strong>One list shows all of them.</strong> When an agent is blocked by a login or a permission, the reason is right there. Fix it, then continue with one click.<br><br>
      <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>J</kbd> takes you to the one that needs an answer.
    </td>
    <td width="48%"><img src="docs/images/terblokir.png" alt="A task blocked by an expired staging session, with a button to continue once that is fixed"></td>
  </tr>
</table>

## Ask for proof, not promises

<table>
  <tr>
    <td width="48%"><img src="docs/images/bukti.png" alt="A report with two passed checks, one check that was not done, and pictures from before and after"></td>
    <td>
      "Done" is not always done. Turn on <strong>Bukti</strong> (proof) before you start, and the agent attaches pictures from before and after, what passed, and what it did not check.<br><br>
      You can turn the report into a PDF. The agent writes it, so review it before you share it.
    </td>
  </tr>
</table>

## Small and fast

Written in Rust, and the program is only 4.9 MB. A key you press shows up in the terminal in **0.5 ms**, measured on version 3.4. [See how it was measured (PDF, Indonesian)](docs/Teknologi-Super-Terminal.pdf).

## Install on Windows

You need Windows x64 and at least one agent CLI: Codex, Claude Code or Antigravity. Windows 11 already includes the WebView2 Runtime it uses.

1. Download **Super-Terminal-3.8.1-windows-x64.zip** from the [latest release](https://github.com/DiedrickD/Super-Terminal/releases/latest) and extract it.
2. Open **Super Terminal Rust.exe**. The program is not code-signed yet, so Windows may warn you. Choose **More info**, then **Run anyway**, or build it yourself below.
3. Click **+** next to **Akun** (accounts) to sign in, choose a project folder, then click an account to start.

> [!WARNING]
> **Only use it on projects you trust.** Agents run with full access and don't ask before each command, so they can change or delete files on your PC.

<details>
<summary>Build from source</summary>

You need Git, Rust stable and Node.js. The script runs the tests before it installs anything.

```powershell
git clone https://github.com/DiedrickD/Super-Terminal.git
Set-Location Super-Terminal
npm.cmd ci
.\scripts\install-rust.ps1 -Run
```

To build the Android app as well, install JDK 17 or newer, Android SDK Platform 35 and Build-Tools 35.0.0. Run `.\scripts\build-android.ps1` before the install script.

</details>

## Use it from an Android phone

### 1. Prepare your PC

You only do this once. Install [Node.js](https://nodejs.org/) 20 or newer and create a free [ngrok](https://ngrok.com/docs/getting-started/) account. Replace `YOUR_TOKEN` with the token from your [ngrok dashboard](https://dashboard.ngrok.com/get-started/your-authtoken).

```powershell
winget install --id 9MVS1J51GMK6 --source msstore
ngrok config add-authtoken YOUR_TOKEN
```

### 2. Connect your phone

1. On your PC, press <kbd>F1</kbd>, open **Akses dan notifikasi HP** (phone access), then click **Hubungkan HP** (connect phone). A QR code and a PIN appear.
2. Scan the QR code with your phone's camera and open the link. If ngrok shows a warning, check the address and choose **Visit Site**.
3. Tap **Unduh aplikasi** (download) and install the app. Then go back to that page and tap **Buka di aplikasi** (open in the app).
4. Enter the PIN from your PC and allow notifications.

That's it. The phone needs Android 8 or newer. It reconnects by itself while your PC is on, online, and running Super Terminal.

### Is the connection safe?

Conversations are encrypted from PC to phone with AES-256-GCM, so ngrok can't read them. Your PC opens no router ports. Connecting a phone takes the QR code on your PC's screen and a PIN, which stops working after five wrong tries. The code has not been audited by a third party.

**Anyone who can open the app can give orders to the agents on your PC.** Turn on **Kunci aplikasi** (app lock) in the app's settings. If you lose the phone, click **Putuskan** (disconnect) on your PC and it loses access right away. [Read the details and limits (Indonesian)](docs/panduan.md#keamanan).

## License

[MIT](LICENSE). Use it, change it and share it, as long as you keep the copyright and license notice. Third-party components keep their own licenses.

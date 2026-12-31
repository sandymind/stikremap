<div align="center">

<img src="assets/icon.png" width="88" alt="">

# StikRemap

**Broken controller button? Move it to another one.**<br>
A free Windows app that fixes, converts, and tests game controllers.

<a href="https://github.com/sandymind/stikremap/releases/latest/download/StikRemap.exe"><img src="https://img.shields.io/badge/Download-Windows-3B82F6?style=for-the-badge" alt="Download for Windows" height="40"></a>

Windows 10/11 (64-bit) · one exe file, no installer · English and Indonesian

[Baca dalam Bahasa Indonesia](README.id.md)

<img src="docs/screenshot.png" width="760" alt="The Test the result tab: the value of every button, the stick positions, and a controller drawing that lights up as you press">

</div>

## What it does

- **Moves a broken button.** For example, if LB is dead, a back button that sends L3 can become LB. Button combinations work too.
- **Converts non-Xbox controllers to Xbox (XInput).** For PS4, PS5, older USB controllers, and Bluetooth controllers that show up as a DualShock 4.
- **Tests controllers.** Every button, stick position, circularity, and vibration.
- **Checks for stick drift**, with advice: set a deadzone, clean it, or replace it.
- **Notifies you** when a controller connects or disconnects.
- **Updates itself** in one click when a new version is out.

## Installing

1. Download [StikRemap.exe](https://github.com/sandymind/stikremap/releases/latest/download/StikRemap.exe), put it in a normal folder such as Documents, and open it. Its settings are saved in the same folder.
2. If the drivers are not installed yet, click **Install drivers** and allow it when Windows asks. No extra downloads needed.
3. Restart the PC once.

StikRemap includes the original installers of two drivers: [ViGEmBus](https://github.com/nefarius/ViGEmBus) creates the virtual Xbox controller (**required**), and [HidHide](https://github.com/nefarius/HidHide) keeps games from seeing the real and the virtual controller at the same time (**recommended**). If you already have them, StikRemap uses what is installed. You can remove them any time from Windows Settings > Apps.

If *"Windows protected your PC"* appears, click **More info → Run anyway**. The exe is not code-signed yet.

The app opens in English. To switch, click **Indonesia** at the top right.

## Does a game or browser see two controllers?

Programs that were already open keep hold of the real controller. Reconnect the controller after StikRemap is active; for Bluetooth controllers there is a **Disconnect this controller's Bluetooth** button. The easiest way is to open StikRemap first, then turn the controller on.

## Limits

- Windows supports only 4 Xbox controllers at once, virtual ones included.
- Game vibration is passed on only to controllers in Xbox mode, not yet to converted ones.
- The real controller is hidden only while StikRemap is active, and comes back when you close the app.

## Building it yourself

You need [Rust](https://rustup.rs/) (MSVC) on Windows.

```powershell
cargo build --release
cargo test
```

`cargo run --example uji` tests button fixing end to end with a virtual controller (needs ViGEmBus).

## Third-party software

[ViGEmBus](https://github.com/nefarius/ViGEmBus) 1.22.0 ([BSD-3-Clause](assets/driver/LICENSE-ViGEmBus.txt)) and [HidHide](https://github.com/nefarius/HidHide) 1.5.230 ([MIT](assets/driver/LICENSE-HidHide.txt)) by Nefarius Software Solutions e.U. are included unmodified. StikRemap is not affiliated with them.

---

Made by **Sandy Mind** · [sandymind.my.id](http://sandymind.my.id/) · Support via [Saweria](https://saweria.co/sandymind)
